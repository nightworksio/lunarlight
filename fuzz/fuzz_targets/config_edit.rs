//! The readers and editors of `lunarlight_config` on any text: a `.env`
//! and an INI file read back as the same text, a value set reads back as
//! itself with every other setting as it was, a value taken out is gone,
//! a region put is found holding its body and taken out again, a file
//! marked is the caller's until a byte of it changes, and a PHP file read
//! as the same text with a value put, inserted at an index, renamed and
//! taken out. A value set at a path of a JSON or an XML file reads back, or
//! the edit is refused. A TOML file is `toml_edit`'s to read and edit.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_config::ini::Value;
use lunarlight_config::{Dotenv, Format, Ini, Limits, Marker, Php, Regions, Standing, path, php};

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

/// Paths into the small names a fuzzer writes, of keys, items, elements and
/// attributes, and of what is no name in XML.
const PATHS: [&[&str]; 8] = [
    &["a"],
    &["a", "b"],
    &["a", "0"],
    &["a", "b", "1", "c"],
    &["a", "@b"],
    &["a", "b", "c", "@d"],
    &["a", "b c"],
    &[],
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
    php_file(text, limits, which, value);
    let steps = PATHS[usize::from(which) % PATHS.len()];
    for format in [Format::Json, Format::Xml] {
        if let Ok(set) = path::set(format, text, steps, value, &limits) {
            let read = path::get(format, &set, steps, &limits);
            let read = read.expect("a file that is written reads");
            assert_eq!(read.as_deref(), Some(value), "a value set reads back");
        }
    }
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
