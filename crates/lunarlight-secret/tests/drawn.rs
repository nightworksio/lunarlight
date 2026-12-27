//! The vectors of `vectors/secret/drawn/`: texts put together from a fixed seed,
//! each with what this crate shows of it as a URL and as a path.
//!
//! What a rule changes is read in the diff of these files, and whether it is
//! right is said by the vectors written by hand. Each language answers the same
//! texts. `LUNARLIGHT_REFRESH_GOLDEN=1` writes the files anew.

#![cfg(test)]

use std::collections::BTreeMap;

use lunarlight_secret::SecretText;
use lunarlight_secret::withheld::path_without_credentials;
use lunarlight_testkit::Seeded;
use lunarlight_testkit::tables::Tables;
use serde::Deserialize;
use serde_json::{Value, json};

/// The seed of the first file. Each other one's is the next number.
const SEED: u64 = 20_261_227;

/// How many texts a file has.
const TEXTS: usize = 300;

/// What each file is drawn from: its name, what every text of it opens with,
/// and the pieces that follow.
const DRAWN: &[(&str, &str, &[&str])] = &[
    (
        "beyond-ascii",
        "",
        &[
            "é",
            "ß",
            "漢",
            "😀",
            "%C3%A9",
            "\u{212a}",
            "ı",
            "tokens",
            "/",
            "@",
            "://",
            "ana",
            "given",
            "Ab3dE6gH9jK2mN5pQ8sT1w",
            " ",
            "\u{00a0}",
        ],
    ),
    (
        "escapes",
        "/",
        &[
            "%2F",
            "%2f",
            "%3A",
            "%40",
            "%3B",
            "%3F",
            "%23",
            "%3D",
            "%253A",
            "%",
            "%4",
            "tokens",
            "%74okens",
            "given",
            "Ab3dE6gH9jK2mN5pQ8sT1w",
            "/",
            ":",
            "https",
            "%3A%2F%2F",
        ],
    ),
    (
        "jwts",
        "/",
        &[
            "eyJhbGciOiJub25lIn0",
            ".",
            "eyJzdWIiOiJhbmEifQ",
            "Z2l2ZW4",
            "/",
            "%2E",
            "x",
            "-",
        ],
    ),
    (
        "near-a-key",
        "/",
        &[
            "Ab3dE6g",
            "H9jK2mN5",
            "pQ8sT1w",
            "0123456789",
            "abcdef",
            "-",
            "_",
            ".",
            "=",
            "Notes",
            "getUserById2",
            "sha256:",
            "x",
        ],
    ),
    (
        "parameters",
        "/",
        &[
            ";",
            "jsessionid",
            "=",
            "given",
            "&",
            "?",
            "#",
            "access_token",
            "/",
            "app",
            "%3B",
        ],
    ),
    (
        "paths",
        "/",
        &[
            "/",
            "/",
            "notes",
            "tokens",
            "keys",
            "access_token",
            "keyboard",
            "my-secret-9f2",
            "0123456789abcdef0123456789abcdef",
            "Release-Notes-2026-Q4",
            "{key}",
            "v2",
        ],
    ),
    (
        "schemeless",
        "",
        &[
            "ana",
            "@",
            ":",
            "host.example",
            "10.0.0.1",
            "1.2.3-rc.1",
            "/",
            "@scope",
            "packages",
            "https:/",
            "\\",
            "given-out-once",
        ],
    ),
    (
        "urls",
        "https://",
        &[
            "ana",
            "ana:given-out-once@",
            "host.example",
            "/",
            "/",
            "?q=1",
            "#top",
            ":8080",
            "notes",
            "%40",
            "@",
        ],
    ),
    (
        "commits",
        "/",
        &[
            "commit",
            "Tree",
            "raw",
            "user",
            "notes",
            "tokens",
            "/",
            "/",
            "%2F",
            ".",
            "...",
            "main",
            "0123456789abcdef0123456789abcdef01234567",
            "0123456789abcdef0123456789abcdef01234567",
            "-",
        ],
    ),
    (
        "beside-a-key",
        "/",
        &[
            "Ab3dE6gH9jK2mN5pQ8sT1w",
            "!",
            ",",
            "~",
            "@",
            "$",
            "%20",
            "%C3%A9",
            "é",
            "Notes",
            "/",
            "hf_",
            "AKIA",
            "x",
            "2026",
        ],
    ),
];

fn shown(text: &str) -> Value {
    json!({
        "address": SecretText::plain(text).without_credentials(),
        "path": path_without_credentials(text),
    })
}

#[test]
fn the_drawn_vectors_are_what_the_seed_gives_and_the_crate_shows() {
    for (seed, (name, opens, pieces)) in (SEED..).zip(DRAWN) {
        let mut seeded = Seeded::new(seed);
        let texts: Vec<String> = (0..TEXTS)
            .map(|_| format!("{opens}{}", seeded.text(pieces)))
            .collect();
        let expected: Vec<Value> = texts.iter().map(|text| shown(text)).collect();
        let path = format!(
            "{}/../../vectors/secret/drawn/{name}.json",
            env!("CARGO_MANIFEST_DIR")
        );
        Tables::at(path)
            .check(&json!({
                "case": format!("drawn/{name}"),
                "component": "secret",
                "expect": { "ok": expected },
                "input": { "texts": texts },
            }))
            .unwrap();
    }
}

/// What follows the opening of a vendor's key, as `tables.json` has it.
#[derive(Deserialize)]
struct Body {
    joints: String,
    least: usize,
}

/// `length` characters of words, with each of `joints` in turn between them.
fn words(joints: &str, length: usize) -> String {
    let between = joints.chars().map(Some).chain([None]).cycle();
    let joined = |joint: Option<char>| "given".chars().chain(joint);
    between.flat_map(joined).take(length).collect()
}

/// Every row of `KEY_PREFIXES` has its vector, so a new one cannot come without:
/// words alone that are long enough, the same with what may join them, and one
/// character too few. Where a key says its kind first, so does each, and words
/// without one open no key. The first letter of each is percent-encoded, which the rule
/// reads and a secret scanner does not.
#[test]
fn every_vendor_s_opening_is_drawn_from_the_table() {
    let mut tables: Value = serde_json::from_str(include_str!("../tables.json")).unwrap();
    let rows: BTreeMap<String, Body> =
        serde_json::from_value(tables["KEY_PREFIXES"].take()).unwrap();
    let kinded: Vec<String> = serde_json::from_value(tables["KEY_KINDED"].take()).unwrap();
    let mut texts = Vec::new();
    for (prefix, Body { joints, least }) in &rows {
        let (first, rest) = prefix.split_at(1);
        let kind = if kinded.contains(prefix) {
            "api03-"
        } else {
            ""
        };
        let opens = format!("/%{:02X}{rest}", first.as_bytes()[0]);
        let written = |body: String| format!("{opens}{kind}{body}");
        let keys = [words("", *least), words(joints, *least)];
        let short = written(words("", least - 1));
        assert_eq!(path_without_credentials(&short), short, "{prefix}");
        for key in keys.map(written) {
            assert_eq!(path_without_credentials(&key), "/[REDACTED]", "{prefix}");
            if !texts.contains(&key) {
                texts.push(key);
            }
        }
        texts.push(short);
        if !kind.is_empty() {
            let slug = format!("{opens}{}", words(joints, least + kind.len()));
            assert_eq!(path_without_credentials(&slug), slug, "{prefix}");
            texts.push(slug);
        }
    }
    let expected: Vec<Value> = texts.iter().map(|text| shown(text)).collect();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../vectors/secret/drawn/prefixes.json"
    );
    Tables::at(path)
        .check(&json!({
            "case": "drawn/prefixes",
            "component": "secret",
            "expect": { "ok": expected },
            "input": { "texts": texts },
        }))
        .unwrap();
}
