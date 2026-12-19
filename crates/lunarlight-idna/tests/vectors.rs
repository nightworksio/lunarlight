//! The shared vectors of `vectors/idna/`, run through this crate.
//!
//! They hold `host::check`: whether a text is a host name as DNS writes it
//! in ASCII, by RFC 1123's grammar and the rules a caller adds, and where a
//! text is none, its first fault from the left and the byte it is at. Every
//! implementation of the grammar answers them, so a name one language takes
//! is a name each takes.
//!
//! # The shapes
//!
//! - `host/…`: `input` is `{ "text", "rooted", "wildcard" }`: the text, and,
//!   where they are given, whether one dot after the last label is read as
//!   the root's (`false` left out) and whether `*` is taken as the first
//!   label of a longer name (`false` left out). `expect` is `{ "ok": true }`
//!   where the text is a host name, and otherwise
//!   `{ "error": <fault>, "at": <byte> }`: the fault's kind, one of `empty`,
//!   `too_long`, `empty_label`, `label_too_long`, `character`, `hyphen` or
//!   `numeric`, and the byte of the text it is at, the first being 0. A
//!   text longer than any name is refused by its length at byte 253, before
//!   it is read.
//!
//! # Where the cases come from
//!
//! Each was written by hand from RFC 1123 (section 2.1) and RFC 1035
//! (section 2.3.4), which give the grammar and its lengths; the WHATWG URL
//! Standard, whose IPv4 parser says which last labels are numbers; and
//! RFC 6125 (section 6.4.3), which says where a wildcard stands.

#[cfg(test)]
mod runner {
    use lunarlight_idna::host::{Rules, check};
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Host {
        text: String,
        #[serde(default)]
        rooted: bool,
        #[serde(default)]
        wildcard: bool,
    }

    fn host(input: Json, case: &str) -> Json {
        let input: Host =
            serde_json::from_value(input).unwrap_or_else(|error| panic!("{case}: {error}"));
        let mut rules = Rules::new();
        if input.rooted {
            rules = rules.rooted();
        }
        if input.wildcard {
            rules = rules.wildcard();
        }
        match check(&input.text, rules) {
            Ok(()) => json!({ "ok": true }),
            Err((fault, at)) => json!({ "error": fault.kind(), "at": at }),
        }
    }

    fn answer(case: &str, input: Json) -> Json {
        if case.starts_with("host/") {
            host(input, case)
        } else {
            panic!("{case}: no such kind of case")
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/idna"),
            "idna",
            |vector: Vector| {
                let answer = answer(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
