//! The shared vectors of `vectors/said/`, run through this crate.
//!
//! # The shape
//!
//! An argument is `{ "kind", "value" }`: a `text`, a `phrase`, a `name`, a
//! `decimal` and an `instant` a string, a `whole` and a size in `bytes` a
//! string of its digits, which JSON's numbers do not all hold, a `lasting`
//! a count of milliseconds, a `list` a list of strings, and a `said` a
//! message.
//!
//! A message is `{ "id", "arguments" }`, its arguments a list in their
//! order, each with its `name` and its `marking`, `public` or `private`,
//! beside its kind and its value.
//!
//! - `json/…`: `input` is `{ "said" }`, a message. `expect` is
//!   `{ "ok": <text> }`, the JSON it leaves as, to the byte.
//! - `english/…`: `input` is `{ "arguments" }`, a list of arguments of any
//!   kind but `said`. `expect` is `{ "ok": [<text>, …] }`, how English
//!   writes each in a sentence, where a `whole` is written twice, as its
//!   digits and grouped, as `[<text>, <text>]`; or `null` for a `decimal`
//!   or an `instant` whose text writes none.
//! - `open/…`: `input` is `{ "said" }`, a message. `expect` is
//!   `{ "ok": <bool> }`, whether whoever reads it may see all of it, so
//!   that it can leave in English.
//! - `fields/…`: `input` is `{ "said" }`, a message. `expect` is
//!   `{ "ok": [[<key>, <value>], …] }`, the fields of a line of a log it is,
//!   in order: `message.id` and each public argument under
//!   `message.arguments.`, a message within it under its name the same way,
//!   each value a string, a number or a list of strings, as the JSON writes
//!   it.

#[cfg(test)]
mod runner {
    use std::time::Duration;

    use lunarlight_said::{
        Argument, ByteSize, Decimal, Field, Instant, Lasting, List, Name, Phrase, Said, Whole,
    };
    use lunarlight_testkit::vectors::Vector;
    use serde_json::{Value as Json, json};

    /// A string that lives as long as the test, as an id's and a name's do.
    fn kept(value: &Json) -> &'static str {
        Box::leak(text(value).to_owned().into_boxed_str())
    }

    fn text(value: &Json) -> &str {
        value.as_str().unwrap()
    }

    fn texts(value: &Json) -> Vec<String> {
        serde_json::from_value(value.clone()).unwrap()
    }

    fn whole(value: &Json) -> Whole {
        let digits = text(value);
        let unsigned = digits.parse::<u64>().map(Whole::from);
        unsigned.unwrap_or_else(|_| Whole::from(digits.parse::<i64>().unwrap()))
    }

    fn argument(given: &Json) -> Argument<'static> {
        let value = &given["value"];
        let argument: Argument<'_> = match text(&given["kind"]) {
            "text" => text(value).into(),
            "phrase" => Phrase::of(text(value)).into(),
            "name" => Name::of(kept(value)).into(),
            "whole" => whole(value).into(),
            "decimal" => Decimal::written(text(value)).unwrap().into(),
            "instant" => Instant::written(text(value)).unwrap().into(),
            "lasting" => lasting(value).into(),
            "bytes" => size(value).into(),
            "list" => return Argument::from(List::of(&texts(value))).into_owned(),
            "said" => said(value).into(),
            other => panic!("{other} is no kind of argument"),
        };
        argument.into_owned()
    }

    fn lasting(value: &Json) -> Lasting {
        Lasting::of(Duration::from_millis(value.as_u64().unwrap()))
    }

    fn size(value: &Json) -> ByteSize {
        ByteSize::of(text(value).parse().unwrap())
    }

    fn said(written: &Json) -> Said<'static> {
        let given = written["arguments"].as_array().unwrap();
        given
            .iter()
            .fold(Said::new(kept(&written["id"])), |said, given| {
                let (name, argument) = (kept(&given["name"]), argument(given));
                match text(&given["marking"]) {
                    "public" => said.public(name, argument),
                    "private" => said.private(name, argument),
                    other => panic!("{other} is no marking"),
                }
            })
    }

    /// How English writes an argument, or nothing where its text is none.
    fn english(given: &Json) -> Json {
        let value = &given["value"];
        match text(&given["kind"]) {
            "text" => value.clone(),
            "phrase" => json!(Phrase::of(text(value)).to_string()),
            "name" => json!(Name::of(kept(value)).to_string()),
            "whole" => json!([whole(value).to_string(), whole(value).grouped()]),
            "decimal" => json!(Decimal::written(text(value)).map(|written| written.to_string())),
            "instant" => json!(Instant::written(text(value)).map(|written| written.to_string())),
            "lasting" => json!(lasting(value).to_string()),
            "bytes" => json!(size(value).to_string()),
            "list" => json!(List::of(&texts(value)).to_string()),
            other => panic!("{other} is no kind of argument written alone"),
        }
    }

    /// A field's value, as the JSON of a vector holds it.
    fn field(value: Field) -> Json {
        match value {
            Field::Text(text) => json!(text),
            Field::Whole(number) => json!(number),
            Field::Texts(texts) => json!(texts),
        }
    }

    fn answer(case: &str, input: &Json) -> Json {
        if case.starts_with("json/") {
            json!({ "ok": said(&input["said"]).json() })
        } else if case.starts_with("english/") {
            let given = input["arguments"].as_array().unwrap();
            json!({ "ok": given.iter().map(english).collect::<Vec<_>>() })
        } else if case.starts_with("open/") {
            json!({ "ok": said(&input["said"]).is_open() })
        } else if case.starts_with("fields/") {
            let fields = said(&input["said"]).fields().into_iter();
            let fields: Vec<Json> = fields
                .map(|(key, value)| json!([key, field(value)]))
                .collect();
            json!({ "ok": fields })
        } else {
            panic!("{case}: no such kind of case")
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/said"),
            "said",
            |vector: Vector| {
                let answer = answer(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }

    /// What leaves is JSON to any reader, and not only to the vectors.
    #[test]
    fn what_leaves_is_read_back_by_a_reader_of_json() {
        let every: String = (0..=0x7f_u8).map(char::from).collect();
        let said = Said::new("acme.every").public("text", every.as_str());
        let read: Json = serde_json::from_str(&said.json()).unwrap();
        assert_eq!(
            read,
            json!({ "id": "acme.every", "arguments": { "text": every } })
        );
    }
}
