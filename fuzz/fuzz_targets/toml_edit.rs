//! The reader, the editor and the string writer of `lunarlight_toml` on
//! any text: a TOML file read as the same text with a value put, inserted
//! at an index, renamed and taken out as only that edit, every value it
//! sets written where the file says it is, any text written as a string
//! that reads back as that text, and any byte of the text read as where a
//! TOML reader refused it.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_toml::{Error, Limits, Toml, Value, quoted};

/// Values that the writer writes in its own way.
const VALUES: [&str; 8] = [
    "plain",
    "",
    "${HOME}",
    "a b",
    "it's \"x\"",
    "x\ny",
    "a,b;c#d",
    "é😀\\",
];

fuzz_target!(|data: &[u8]| {
    let Some((&[which, choice], rest)) = data.split_first_chunk::<2>() else {
        return;
    };
    let Ok(text) = std::str::from_utf8(rest) else {
        return;
    };
    // Small bounds, so the fuzzer reaches them.
    let limits = Limits::new().bytes(4096).lines(64);
    let value = VALUES[usize::from(choice) % VALUES.len()];
    refusal(text, which);
    written(text);
    placed(text, limits);
    toml_file(text, limits, which, value);
});

/// Any text written as a string is one line that reads back as the text.
fn written(text: &str) {
    let string = quoted(text);
    assert!(!string.contains(['\n', '\r']), "a string is one line");
    let limits = Limits::new().bytes(usize::MAX).lines(usize::MAX);
    let file = Toml::read(&format!("k = {string}\n"), limits).expect("a string written is read");
    assert_eq!(
        file.get(&["k"]),
        Some(Value::Text(text.to_owned())),
        "a string written reads back as its text"
    );
    assert_eq!(file.span(&["k"]), Some(4..4 + string.len()));
}

/// Every value a file sets is written where the file says it is, within
/// the text and between characters, and the table it is in names its key:
/// an item of an array is no setting of its own.
fn placed(text: &str, limits: Limits) {
    let Ok(file) = Toml::read(text, limits) else {
        return;
    };
    assert!(file.keys(&[] as &[&str]).is_some(), "a file is a table");
    for (path, _) in file.settings() {
        let span = file.span(&path).expect("a value the file sets is written");
        assert!(text.get(span).is_some(), "where the file's characters are");
        let Some((key, within)) = path.split_last() else {
            continue;
        };
        let keys = file.keys(within).expect("a value is set in a table");
        assert!(keys.contains(key), "a table names the key of its value");
    }
}

/// A TOML reader's refusal at a byte of `text`, as of a key that is
/// missing: it is placed at that byte, and its path ends with that key.
fn refusal(text: &str, which: u8) {
    let at = (usize::from(which) * 31) % (text.len() + 1);
    let refused = Error::refused(text, Some(at..at), "missing field `fuzzed`");
    assert_eq!(refused.at(), Some(at));
    assert_eq!(
        refused
            .path()
            .and_then(<[String]>::last)
            .map(String::as_str),
        Some("fuzzed"),
        "a missing key ends its path"
    );
}

/// A TOML file read as its text, and a value of it, or a new one, put,
/// renamed and taken out, with every setting not within it as it was; its
/// table set to a table, cleared and spliced into the file again, and an
/// item pushed where it is an array.
fn toml_file(text: &str, limits: Limits, which: u8, value: &str) {
    let Ok(file) = Toml::read(text, limits) else {
        return;
    };
    assert_eq!(file.text(), text, "a file is read as the text it is");
    let settings: Vec<(Vec<String>, Option<Value>)> = file.settings().collect();
    let path = settings
        .get(usize::from(which) % settings.len().max(1))
        .map_or_else(|| vec!["new".to_owned()], |(path, _)| path.clone());
    // Every setting but the one at `but`, those within it, and an array it
    // is within, whose value holds it.
    let others = |file: &Toml, but: &[String]| -> Vec<(Vec<String>, Option<Value>)> {
        file.settings()
            .filter(|(other, _)| !other.starts_with(but) && !but.starts_with(other))
            .collect()
    };
    let kept = others(&file, &path);
    let new = Value::Text(value.to_owned());
    let mut put = file.clone();
    if put.put(&path, &new).is_ok() {
        assert_eq!(put.get(&path), Some(new.clone()), "a value put reads back");
        assert_eq!(others(&put, &path), kept, "and nothing else changed");
        assert_eq!(put.original(), text);
    }
    if settings.is_empty() {
        return;
    }
    let mut renamed = file.clone();
    let Some((_, within)) = path.split_last() else {
        return;
    };
    // The table the setting is in, set to a table, cleared, and the
    // setting pushed onto where it is an array.
    let table = Value::Table(vec![
        ("put by the fuzzer".to_owned(), new.clone()),
        (
            "within".to_owned(),
            Value::Table(vec![("k".to_owned(), new.clone())]),
        ),
    ]);
    let mut tabled = file.clone();
    if !within.is_empty() && tabled.set(within, &table).is_ok() {
        assert_eq!(tabled.get(within), Some(table), "a table set reads back");
    }
    let mut cleared = file.clone();
    if cleared.clear(within).is_ok() {
        assert_eq!(
            cleared.get(within),
            Some(Value::Table(Vec::new())),
            "a table cleared holds no key"
        );
    }
    // The file spliced into itself: each table a header opens taken over
    // at a new key, and read back as it was.
    let mut spliced = file.clone();
    let mut target = within.to_vec();
    target.push("spliced by the fuzzer".to_owned());
    if !within.is_empty() && spliced.splice(&target, &file, within).is_ok() {
        // An item of an array of tables goes where nothing is as the one
        // item of an array of its own. What holds it is no table then.
        let around = within.split_last().map_or(within, |(_, around)| around);
        let item = file.keys(around).is_none();
        let was = file.get(within);
        let was = was.map(|table| {
            if item {
                Value::List(vec![table])
            } else {
                table
            }
        });
        // One nested a step deeper may pass the bound it is read within.
        if let Some(taken) = spliced.get(&target) {
            assert_eq!(Some(taken), was, "a table spliced in reads as it did");
        }
    } else {
        assert_eq!(spliced.text(), text, "a refused splice leaves the file");
    }
    let mut pushed = file.clone();
    // An array that holds a float reads as none, before and after.
    let read = matches!(file.get(&path), Some(Value::List(_)));
    if pushed.push(&path, &new).is_ok() {
        let last = match pushed.get(&path) {
            Some(Value::List(mut items)) => items.pop(),
            _ => None,
        };
        if read {
            assert_eq!(last, Some(new.clone()), "an item pushed is the last");
        }
    } else {
        assert_eq!(pushed.text(), text, "a refused push leaves the file");
    }
    let mut inserted = within.to_vec();
    inserted.push("inserted by the fuzzer".to_owned());
    let mut at = file.clone();
    let index = usize::from(which) % 4;
    if at
        .insert_at(within, index, "inserted by the fuzzer", &new)
        .is_ok()
    {
        assert_eq!(
            at.get(&inserted),
            Some(new),
            "a key inserted at an index reads back"
        );
        assert_eq!(
            others(&at, &inserted),
            others(&file, &inserted),
            "and nothing else changed"
        );
    } else {
        assert_eq!(at.text(), text, "a refused insertion leaves the file");
    }
    let mut to = within.to_vec();
    to.push("renamed by the fuzzer".to_owned());
    if renamed.rename(&path, "renamed by the fuzzer").is_ok() {
        assert_eq!(
            renamed.get(&to),
            file.get(&path),
            "a value renamed is under its key"
        );
        assert_eq!(renamed.get(&path), None);
    }
    let mut taken = file;
    taken
        .remove(&path)
        .expect("a value the file sets is taken out");
    assert_eq!(taken.get(&path), None, "a value taken out is gone");
    assert_eq!(
        taken.remove(&path).map_err(|error| error.kind()),
        Err("no_path")
    );
}
