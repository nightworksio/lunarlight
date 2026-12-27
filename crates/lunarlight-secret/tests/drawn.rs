//! The vectors of `vectors/secret/drawn/`: texts put together from a fixed seed,
//! each with what this crate shows of it as a URL and as a path.
//!
//! What a rule changes is read in the diff of these files, and whether it is
//! right is said by the vectors written by hand. Each language answers the same
//! texts. `LUNARLIGHT_REFRESH_GOLDEN=1` writes the files anew.

#![cfg(test)]

use lunarlight_secret::SecretText;
use lunarlight_secret::withheld::path_without_credentials;
use lunarlight_testkit::Seeded;
use lunarlight_testkit::tables::Tables;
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
