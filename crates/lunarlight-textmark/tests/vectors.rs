//! The shared vectors of `vectors/textmark/`, run through this crate.
//!
//! They hold how a text is marked and what a text is read as holding. A
//! place is the first byte of a text in UTF-8, and the one after the last.
//!
//! # The shapes
//!
//! - `mark/…`: `input` is `{ "text", "name" }`, or with the `parts` that are
//!   marked, each `[start, end]`. `expect` is `{ "ok": { "marked" } }`, the
//!   text with its markers, or the error: `no_name`, `name_too_long` (over
//!   4096 bytes) or `part_out_of_place`, looked at in that order.
//! - `read/…`: `input` is `{ "text" }`. `expect` is
//!   `{ "ok": { "plain", "marks", "faults" } }`: the text without its
//!   markers; each name in the order the texts begin, `{ "name", "range",
//!   "plain", "whole" }`, where it is in `text` and in the plain text, and
//!   whether its end is there; and each marker that names nothing,
//!   `[kind, start, end]`, the kind `cut`, `changed` or `unstarted`.

#[cfg(test)]
mod runner {
    use lunarlight_testkit::vectors::Vector;
    use lunarlight_textmark::{mark, mark_each, read};
    use serde_json::{Value as Json, json};

    fn marked(input: &Json) -> Json {
        let (text, name) = (&input["text"], &input["name"]);
        let (text, name) = (text.as_str().unwrap(), name.as_str().unwrap());
        let written = match input.get("parts") {
            None => mark(text, name),
            Some(parts) => {
                let parts: Vec<[usize; 2]> = serde_json::from_value(parts.clone()).unwrap();
                let parts: Vec<_> = parts.into_iter().map(|[start, end]| start..end).collect();
                mark_each(text, name, &parts)
            }
        };
        match written {
            Ok(marked) => json!({ "ok": { "marked": marked } }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    fn held(input: &Json) -> Json {
        let reading = read(input["text"].as_str().unwrap());
        let marks: Vec<_> = reading
            .marks()
            .iter()
            .map(|mark| {
                let (range, plain) = (mark.range(), mark.plain());
                json!({
                    "name": mark.name(),
                    "range": [range.start, range.end],
                    "plain": [plain.start, plain.end],
                    "whole": mark.is_whole(),
                })
            })
            .collect();
        let faults: Vec<_> = reading
            .faults()
            .iter()
            .map(|fault| json!([fault.kind().name(), fault.range().start, fault.range().end]))
            .collect();
        json!({ "ok": { "plain": reading.plain(), "marks": marks, "faults": faults } })
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/textmark"),
            "textmark",
            |vector: Vector| {
                let answer = match vector.case.split('/').next() {
                    Some("mark") => marked(&vector.input),
                    Some("read") => held(&vector.input),
                    _ => panic!("{} is no kind of case", vector.case),
                };
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
