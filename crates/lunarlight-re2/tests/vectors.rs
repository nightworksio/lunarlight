//! The shared vectors of `vectors/re2/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A case's kind is its first directory. Every `input` and `expect` is a
//! list, whose items answer one another in order.
//!
//! - `find/…`: `input` is `{ "searches" }`, each an expression and the text
//!   it is looked for in. `expect` is `{ "ok": [ … ] }`, every match of each
//!   from the left, none over another, as the whole match and then each group:
//!   the bytes it starts and ends at, or `null` for a group that took no part.
//! - `groups/…`: `input` is `{ "expressions" }`. `expect` is
//!   `{ "ok": [ … ] }`, the name of each group of each, the whole match's
//!   first, or `null` for one without a name.
//! - `read/…`: `input` is `{ "expressions" }`. `expect` is `{ "ok": [ … ] }`,
//!   `null` for each that is read, and the kind of the error, `not_re2`, for
//!   each that is refused.
//!
//! What an expression is written as is Rust's own syntax and no part of an
//! answer. It is compiled here, and answers with what it matches.
//!
//! # Where the cases come from
//!
//! Every case is one of the tests of Go's own `regexp`, which
//! `vectors/re2/LICENSE.txt` names, and every answer is Go's. Its tests say
//! that an expression is refused and not in which words: those are in this
//! crate's own tests.

#[cfg(test)]
mod runner {
    use lunarlight_re2::{rust, written};
    use lunarlight_testkit::vectors::Vector;
    use regex::Regex;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// What a vector asks: the field its kind of case uses.
    #[derive(Deserialize)]
    #[serde(rename_all = "snake_case", deny_unknown_fields)]
    enum Input {
        Searches(Vec<(String, String)>),
        Expressions(Vec<String>),
    }

    /// Every match of `expression` in `text`, as `find/` writes them.
    fn found(expression: &str, text: &str) -> Json {
        let written = written(expression).unwrap();
        // Rust leaves out a group that is repeated no times, so each is asked
        // for by its number in Go.
        let groups = 0..written.names().len();
        Regex::new(written.text())
            .unwrap()
            .captures_iter(text)
            .map(|found| {
                groups
                    .clone()
                    .map(|number| {
                        found
                            .get(number)
                            .map_or(Json::Null, |group| json!([group.start(), group.end()]))
                    })
                    .collect::<Json>()
            })
            .collect()
    }

    /// The kind `expression` is refused with, or `null` where it is read and
    /// Rust compiles what is written of it.
    fn read(expression: &str) -> Json {
        match rust(expression) {
            Ok(written) => {
                Regex::new(&written).unwrap();
                Json::Null
            }
            Err(error) => error.kind().into(),
        }
    }

    fn answer(case: &str, input: Input) -> Json {
        let kind = case.split('/').next().unwrap();
        let ok: Json = match (kind, input) {
            ("find", Input::Searches(searches)) => searches
                .iter()
                .map(|(expression, text)| found(expression, text))
                .collect(),
            ("groups", Input::Expressions(expressions)) => expressions
                .iter()
                .map(|expression| json!(written(expression).unwrap().names()))
                .collect(),
            ("read", Input::Expressions(expressions)) => expressions
                .iter()
                .map(|expression| read(expression))
                .collect(),
            _ => panic!("{case}: no such kind of case"),
        };
        json!({ "ok": ok })
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/re2"),
            "re2",
            |vector: Vector| {
                let input: Input = serde_json::from_value(vector.input).unwrap();
                let answer = answer(&vector.case, input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
