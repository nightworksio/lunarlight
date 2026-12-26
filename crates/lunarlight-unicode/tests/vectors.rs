//! The shared vectors of `vectors/unicode/`, run through this crate.
//!
//! They hold `columns`, how wide a text is in a terminal, and
//! `grapheme::ends`: where each extended grapheme cluster of a
//! text ends, as UAX #29 says at the version of Unicode the crate's tables
//! are of. Another implementation of the rules answers them, so a text is
//! as many characters long, and cut at the same places, in each.
//!
//! # The shapes
//!
//! - `graphemes/…`: `input` is `{ "text" }`, the text. `expect` is
//!   `{ "ok": [<end>, …] }`: where each cluster ends, in the text's order,
//!   as the number of bytes of the text in UTF-8 up to and with the
//!   cluster. An implementation whose strings are of other units counts
//!   the bytes UTF-8 writes each cluster in. The last end is the text's
//!   length in bytes, and an empty text has none. There are as many
//!   clusters as ends.
//!
//! - `columns/…`: `input` is `{ "text" }`, and `expect` is
//!   `{ "ok": <columns> }`: how many columns of a terminal it takes.
//!
//! # Where the cases come from
//!
//! Each text was written by hand to ask a rule of UAX #29 (GB3 to GB13,
//! `GB9c` among them) or a count of bytes, and its answer worked out from
//! the rule and from the properties Unicode 17.0.0 gives its characters.
//! Unicode's own tests of the rules are the crate's
//! `data/grapheme-break-test.txt`, which its unit tests run.

#[cfg(test)]
mod runner {
    use lunarlight_testkit::vectors::Vector;
    use lunarlight_unicode::{columns, grapheme};
    use serde_json::{Value as Json, json};

    /// The text of `input`, which holds nothing else.
    fn held<'j>(input: &'j Json, case: &str) -> &'j str {
        let names: Vec<&str> = input
            .as_object()
            .into_iter()
            .flat_map(serde_json::Map::keys)
            .map(String::as_str)
            .collect();
        assert_eq!(names, ["text"], "{case}");
        input["text"].as_str().unwrap()
    }

    fn graphemes(input: &Json, case: &str) -> Json {
        let text = held(input, case);
        let ends: Vec<usize> = grapheme::ends(text).collect();
        // What is counted and cut by is the same ends.
        assert_eq!(grapheme::count(text), ends.len(), "{case}");
        assert_eq!(grapheme::clusters(text).collect::<String>(), text, "{case}");
        assert_eq!(grapheme::end_of(text, 0), Some(0), "{case}");
        for (before, end) in ends.iter().enumerate() {
            assert_eq!(
                grapheme::end_of(text, before.saturating_add(1)),
                Some(*end),
                "{case}"
            );
        }
        assert_eq!(
            grapheme::end_of(text, ends.len().saturating_add(1)),
            None,
            "{case}"
        );
        json!({ "ok": ends })
    }

    fn answer(case: &str, input: &Json) -> Json {
        if case.starts_with("columns/") {
            return json!({ "ok": columns(held(input, case)) });
        }
        assert!(
            case.starts_with("graphemes/"),
            "{case}: no such kind of case"
        );
        graphemes(input, case)
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let answered = lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/unicode"),
            "unicode",
            |vector: Vector| {
                let answer = answer(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
        assert!(answered >= 59, "{answered}");
    }
}
