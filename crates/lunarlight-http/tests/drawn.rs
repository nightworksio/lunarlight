//! The vectors of `vectors/http/credential/drawn/`: values of a header put
//! together from a fixed seed, each with what this crate shows of it.
//!
//! What a rule changes is read in the diff of these files, and whether it is
//! right is said by the vectors written by hand. Each language answers the same
//! texts. `LUNARLIGHT_REFRESH_GOLDEN=1` writes the files anew.

#![cfg(test)]

use lunarlight_http::withheld::shown;
use lunarlight_secret::SecretText;
use lunarlight_testkit::Seeded;
use lunarlight_testkit::tables::Tables;
use serde_json::json;

/// The seed of the first file. Each other one's is the next number.
const SEED: u64 = 20_261_227;

/// How many values a file has.
const TEXTS: usize = 300;

/// What each file is drawn from: its name, the header its values are of, and
/// their pieces.
const DRAWN: &[(&str, &str, &[&str])] = &[
    (
        "authorizations",
        "Authorization",
        &[
            "Bearer",
            "Basic",
            " ",
            "given",
            "0123456789abcdef0123456789abcdef",
            "=",
            ",",
            "[REDACTED]",
        ],
    ),
    (
        "links",
        "Link",
        &[
            "</y>",
            "<https://a.example/x?t=given>",
            ";",
            ", ",
            "rel",
            "=",
            "\"next\"",
            "anchor",
            "\"https://a.example/x?t=given\"",
            "\"",
            "\\",
            " ",
            "title",
            "<",
            ">",
        ],
    ),
    (
        "locations",
        "Location",
        &[
            "https://a.example",
            "/",
            "x",
            "?t=given",
            "#top",
            "ana:given@",
            " ",
            "0123456789abcdef0123456789abcdef",
        ],
    ),
    (
        "refreshes",
        "Refresh",
        &[
            "0",
            "5",
            ".",
            ";",
            ",",
            " ",
            "url",
            "URL",
            "=",
            "'",
            "\"",
            "/x?t=given",
            "https://a.example/x?t=given",
        ],
    ),
    (
        "sub-protocols",
        "Sec-WebSocket-Protocol",
        &[
            "access_token",
            "api-key",
            ".",
            ",",
            ", ",
            "chat",
            "graphql-ws",
            "given",
            "my-secret-9f2",
            "0123456789abcdef0123456789abcdef",
            "v1",
        ],
    ),
    (
        "link-parameters",
        "Link",
        &[
            "</y>",
            "; ",
            "title",
            "title*",
            "anchor*",
            "token",
            "rel",
            "=",
            "\"",
            "\"",
            "UTF-8''",
            "%2Fx%3Ft%3Dgiven",
            "%20",
            "/x?t=given",
            "next",
            "what?",
            " ",
            "\\",
        ],
    ),
    (
        "any-other",
        "X-Request-Target",
        &[
            "/x",
            "?t=given",
            "https://a.example/",
            "ana:given@",
            " ",
            "notes",
            "1",
            "#top",
            "/tokens/given",
        ],
    ),
];

#[test]
fn the_drawn_vectors_are_what_the_seed_gives_and_the_crate_shows() {
    for (seed, (name, header, pieces)) in (SEED..).zip(DRAWN) {
        let mut seeded = Seeded::new(seed);
        // No client sends a value with a space at its end.
        let texts: Vec<String> = (0..TEXTS)
            .map(|_| seeded.text(pieces).trim_matches(' ').to_owned())
            .collect();
        let expected: Vec<String> = texts
            .iter()
            .map(|text| shown(header, &SecretText::plain(text)))
            .collect();
        let path = format!(
            "{}/../../vectors/http/credential/drawn/{name}.json",
            env!("CARGO_MANIFEST_DIR")
        );
        Tables::at(path)
            .check(&json!({
                "case": format!("credential/drawn/{name}"),
                "component": "http",
                "expect": { "ok": expected },
                "input": { "name": header, "texts": texts },
            }))
            .unwrap();
    }
}
