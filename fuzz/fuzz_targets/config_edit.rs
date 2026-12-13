//! The readers and editors of `lunarlight_config` on any text: a `.env`
//! and an INI file read back as the same text, a value set reads back as
//! itself with every other setting as it was, a value taken out is gone,
//! a region put is found holding its body and taken out again, a file
//! marked is the caller's until a byte of it changes, and any byte of the
//! text read as where a TOML reader refused it.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_config::ini::Value;
use lunarlight_config::{Dotenv, Error, Ini, Limits, Marker, Regions, Standing};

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
    toml(text, which);
});

/// A TOML reader's refusal at a byte of `text`, as of a key that is
/// missing: it is placed at that byte, and its path ends with that key.
fn toml(text: &str, which: u8) {
    let at = (usize::from(which) * 31) % (text.len() + 1);
    let refused = Error::toml(text, Some(at..at), "missing field `fuzzed`");
    assert_eq!(refused.at(), Some(at));
    assert_eq!(
        refused.path().and_then(<[String]>::last).map(String::as_str),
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
    if set.set(&key, value).is_ok() {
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
    if taken.remove(&key) {
        assert!(
            taken.keys().filter(|other| *other == key).count()
                < keys.iter().filter(|other| **other == key).count()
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
    if set.set(section.as_deref(), &key, value).is_ok() {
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
