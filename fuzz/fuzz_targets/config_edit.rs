//! The readers and editors of `lunarlight_config` on any text: a `.env`
//! and an INI file read back as the same text, a value set reads back as
//! itself with every other setting as it was, a value taken out is gone,
//! a region put is found holding its body and taken out again, a file
//! marked is the caller's until a byte of it changes, a TOML file read
//! as the same text with a value put, inserted at an index, renamed and
//! taken out as only that edit, a PHP file read as the same text with a
//! value put, inserted at an index, renamed and taken out, and any byte of
//! the text read as where a TOML reader refused it.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_config::ini::Value;
use lunarlight_config::{
    Dotenv, Error, Ini, Limits, Marker, Php, Regions, Standing, Toml, php, toml,
};

/// Values that each writer writes in its own way, or not at all.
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
    dotenv(text, limits, which, value);
    ini(text, limits, which, value);
    let regions = Regions::new("# >>> fuzz: ", "# <<< fuzz: ")
        .expect("the marks are apart")
        .limits(limits);
    if let Ok(put) = regions.put(text, "owner", value) {
        let held = regions
            .within(&put, "owner")
            .expect("a region put is found");
        assert_eq!(
            held.trim_end_matches(['\r', '\n']),
            value.trim_end_matches(['\r', '\n'])
        );
        let taken = regions.without(&put, "owner").expect("and taken out");
        assert_eq!(regions.within(&taken, "owner"), None);
    }
    let marker = Marker::new("# fuzz wrote this; sha256 ").expect("the prefix is one line");
    let marked = marker.mark(text);
    assert_eq!(marker.check(&marked), Standing::Ours(text));
    let changed = format!("{marked}.");
    assert_eq!(marker.check(&changed), Standing::Changed);
    refusal(text, which);
    toml_file(text, limits, which, value);
    php_file(text, limits, which, value);
});

/// The paths of `value` and of every value within it that a key names.
fn paths(value: &php::Value, within: &[String], into: &mut Vec<Vec<String>>) {
    let php::Value::Array(entries) = value else {
        return;
    };
    for (key, held) in entries {
        let Some(key) = key else {
            continue;
        };
        let mut path = within.to_vec();
        path.push(key.clone());
        paths(held, &path, into);
        into.push(path);
    }
}

/// A PHP file read as its text, and a value of it, or a new one, put,
/// inserted at an index, renamed and taken out, each read back.
fn php_file(text: &str, limits: Limits, which: u8, value: &str) {
    let Ok(file) = Php::read(text, limits) else {
        return;
    };
    assert_eq!(file.text(), text, "a file is read as the text it is");
    let mut found = Vec::new();
    if let Some(root) = file.get(&[] as &[&str]) {
        paths(&root, &[], &mut found);
    }
    let path = found
        .get(usize::from(which) % found.len().max(1))
        .cloned()
        .unwrap_or_else(|| vec!["new".to_owned()]);
    let new = php::Value::Text(value.to_owned());
    let mut put = file.clone();
    if put.put(&path, &new).is_ok() {
        assert_eq!(put.get(&path), Some(new.clone()), "a value put reads back");
        assert_eq!(put.original(), text);
    } else {
        assert_eq!(put.text(), text, "a refused edit leaves the file");
    }
    let Some((_, within)) = path.split_last() else {
        return;
    };
    let mut inserted = within.to_vec();
    inserted.push("inserted by the fuzzer".to_owned());
    let mut at = file.clone();
    if at
        .insert_at(
            within,
            usize::from(which) % 4,
            "inserted by the fuzzer",
            &new,
        )
        .is_ok()
    {
        assert_eq!(at.get(&inserted), Some(new), "a key inserted reads back");
    } else {
        assert_eq!(at.text(), text, "a refused insertion leaves the file");
    }
    let mut to = within.to_vec();
    to.push("renamed by the fuzzer".to_owned());
    let mut renamed = file.clone();
    if renamed.rename(&path, "renamed by the fuzzer").is_ok() {
        assert_eq!(
            renamed.get(&to),
            file.get(&path),
            "a value renamed is under its key"
        );
    }
    let mut taken = file;
    if taken.remove(&path).is_ok() {
        assert_ne!(taken.text(), text, "a value taken out is gone");
    } else {
        assert_eq!(taken.text(), text, "a refused removal leaves the file");
    }
}

/// A TOML reader's refusal at a byte of `text`, as of a key that is
/// missing: it is placed at that byte, and its path ends with that key.
fn refusal(text: &str, which: u8) {
    let at = (usize::from(which) * 31) % (text.len() + 1);
    let refused = Error::toml(text, Some(at..at), "missing field `fuzzed`");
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

fn dotenv(text: &str, limits: Limits, which: u8, value: &str) {
    let Ok(file) = Dotenv::read(text, limits) else {
        return;
    };
    assert_eq!(file.text(), text, "a file is read as the text it is");
    let keys: Vec<String> = file.keys().map(str::to_owned).collect();
    let key = keys
        .get(usize::from(which) % keys.len().max(1))
        .cloned()
        .unwrap_or_else(|| "NEW".to_owned());
    let others: Vec<(String, String)> = keys
        .iter()
        .filter(|other| **other != key)
        .map(|other| {
            (
                other.clone(),
                file.get(other)
                    .map(|value| value.text().to_owned())
                    .unwrap_or_default(),
            )
        })
        .collect();
    let mut set = file.clone();
    if set.put(&key, value).is_ok() {
        assert_eq!(
            set.get(&key).map(|held| held.text()),
            Some(value),
            "a value set reads back"
        );
        for (other, said) in &others {
            assert_eq!(set.get(other).map(|held| held.text()), Some(said.as_str()));
        }
    }
    let mut taken = file;
    if taken.remove(&key).is_ok() {
        assert_eq!(taken.get(&key), None, "every line of a key taken out goes");
        assert_eq!(
            taken.remove(&key).map_err(|error| error.kind()),
            Err("no_path")
        );
    }
}

fn ini(text: &str, limits: Limits, which: u8, value: &str) {
    let Ok(file) = Ini::read(text, limits) else {
        return;
    };
    assert_eq!(file.text(), text, "a file is read as the text it is");
    let settings: Vec<(Option<String>, String)> = file
        .settings()
        .map(|(section, key, _)| (section.map(str::to_owned), key.to_owned()))
        .collect();
    let (section, key) = settings
        .get(usize::from(which) % settings.len().max(1))
        .cloned()
        .unwrap_or_else(|| (Some("new".to_owned()), "key".to_owned()));
    let mut set = file.clone();
    if set
        .put(section.as_deref(), &key, &Value::Text(value.to_owned()))
        .is_ok()
    {
        assert_eq!(
            set.get(section.as_deref(), &key),
            Some(&Value::Text(value.to_owned())),
            "a value set reads back"
        );
        for (other_section, other) in &settings {
            if (other_section, other) != (&section, &key) {
                assert_eq!(
                    set.get(other_section.as_deref(), other),
                    file.get(other_section.as_deref(), other)
                );
            }
        }
    }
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
    let settings: Vec<(Vec<String>, Option<toml::Value>)> = file.settings().collect();
    let path = settings
        .get(usize::from(which) % settings.len().max(1))
        .map_or_else(|| vec!["new".to_owned()], |(path, _)| path.clone());
    let others = |file: &Toml, but: &[String]| -> Vec<(Vec<String>, Option<toml::Value>)> {
        file.settings()
            .filter(|(other, _)| !other.starts_with(but))
            .collect()
    };
    let kept = others(&file, &path);
    let new = toml::Value::Text(value.to_owned());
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
    let table = toml::Value::Table(vec![
        ("put by the fuzzer".to_owned(), new.clone()),
        (
            "within".to_owned(),
            toml::Value::Table(vec![("k".to_owned(), new.clone())]),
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
            Some(toml::Value::Table(Vec::new())),
            "a table cleared holds no key"
        );
    }
    // The file spliced into itself: each table a header opens taken over
    // at a new key, and read back as it was.
    let mut spliced = file.clone();
    let mut target = within.to_vec();
    target.push("spliced by the fuzzer".to_owned());
    if !within.is_empty() && spliced.splice(&target, &file, within).is_ok() {
        // One nested a step deeper may pass the bound it is read within.
        if let Some(taken) = spliced.get(&target) {
            assert_eq!(
                Some(taken),
                file.get(within),
                "a table spliced in reads as it did"
            );
        }
    } else {
        assert_eq!(spliced.text(), text, "a refused splice leaves the file");
    }
    let mut pushed = file.clone();
    // An array that holds a float reads as none, before and after.
    let read = matches!(file.get(&path), Some(toml::Value::List(_)));
    if pushed.push(&path, &new).is_ok() {
        let last = match pushed.get(&path) {
            Some(toml::Value::List(mut items)) => items.pop(),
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
