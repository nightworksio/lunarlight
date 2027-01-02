//! The shared vectors of `vectors/directive/`, run through this crate.
//!
//! # The shape
//!
//! A case's directory says what it asks:
//!
//! - `read/…`: `input` is `{ "tool": <name>, "texts": [<text>, …] }`, the
//!   texts of comments between their marks, and each is answered as the
//!   directive it holds for the tool, `{ "form", "rules", "reason" }`, or
//!   `null` for none. `form` is `ignore`, `ignore-next-line`,
//!   `ignore-file`, `disable` or `enable`, `rules` a list of names, and
//!   `reason` left out where there is none;
//! - `resolve/…`: `input` is `{ "tool": <name>, "lines": <count>,
//!   "comments": [{ "text", "first", "last", "trailing" }, …] }`, the
//!   comments of a file in their order, and the answer is a reach for each
//!   comment that holds a directive, `{ "comment", "form", "covers" }`.
//!   `covers` is `{ "lines": [<first>, <last>], "rules" }`,
//!   `{ "unclosed": <first>, "rules" }`, `"file"`,
//!   `{ "ends": [[<reach>, <rule>], …] }`, `{ "narrows": [<reach>, …] }`,
//!   `{ "nothing": "past-the-end" }` or `{ "nothing": "unmatched" }`.
//!   `rules` is `[[<rule>, <last line>], …]`, each rule whose own span is
//!   told with its last line, `null` for one of an unclosed region that no
//!   enable ends, and left out where none is told; `<rule>` of `ends` is
//!   `null` for a region of every rule.
//!
//! `expect` is `{ "ok": [<answer>, …] }`. No case is refused: every text
//! holds a directive or none.

#[cfg(test)]
mod runner {
    use lunarlight_directive::{Comment, Covers, Directive, Form, Nothing, read, resolve};
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// A comment as a vector writes it.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Written {
        text: String,
        first: usize,
        last: usize,
        trailing: bool,
    }

    /// The name of `form`.
    fn form(form: Form) -> &'static str {
        match form {
            Form::Ignore => "ignore",
            Form::IgnoreNextLine => "ignore-next-line",
            Form::IgnoreFile => "ignore-file",
            Form::Disable => "disable",
            Form::Enable => "enable",
            _ => panic!("a form the vectors do not name"),
        }
    }

    /// `directive`, as a vector writes it.
    fn directive(directive: &Directive) -> Json {
        let mut written = json!({ "form": form(directive.form), "rules": directive.rules });
        if let Some(reason) = &directive.reason {
            written["reason"] = json!(reason);
        }
        written
    }

    /// `covers`, as a vector writes it.
    fn covers(covers: &Covers) -> Json {
        match covers {
            Covers::Lines { first, last, rules } => {
                told(json!({ "lines": [first, last] }), &json!(rules))
            }
            Covers::Unclosed { first, rules } => told(json!({ "unclosed": first }), &json!(rules)),
            Covers::File => json!("file"),
            Covers::Ends(ended) => json!({ "ends": ended }),
            Covers::Narrows(regions) => json!({ "narrows": regions }),
            Covers::Nothing(Nothing::PastTheEnd) => json!({ "nothing": "past-the-end" }),
            Covers::Nothing(Nothing::Unmatched) => json!({ "nothing": "unmatched" }),
            _ => panic!("a reach the vectors do not name"),
        }
    }

    /// `written` with the rules a span tells, where it tells any.
    fn told(mut written: Json, rules: &Json) -> Json {
        if rules.as_array().is_some_and(|rules| !rules.is_empty()) {
            written["rules"] = rules.clone();
        }
        written
    }

    fn answer_case(case: &str, input: &Json) -> Json {
        let tool = input["tool"].as_str().unwrap();
        let answers: Vec<Json> = match case.split('/').next() {
            Some("read") => {
                let texts: Vec<String> = serde_json::from_value(input["texts"].clone()).unwrap();
                texts
                    .iter()
                    .map(|text| read(text, tool).as_ref().map_or(Json::Null, directive))
                    .collect()
            }
            Some("resolve") => {
                let written: Vec<Written> =
                    serde_json::from_value(input["comments"].clone()).unwrap();
                let lines = usize::try_from(input["lines"].as_u64().unwrap()).unwrap();
                let comments = written.iter().map(|comment| Comment {
                    text: &comment.text,
                    first: comment.first,
                    last: comment.last,
                    trailing: comment.trailing,
                });
                resolve(tool, comments, lines)
                    .iter()
                    .map(|reach| {
                        json!({
                            "comment": reach.comment,
                            "form": form(reach.directive.form),
                            "covers": covers(&reach.covers),
                        })
                    })
                    .collect()
            }
            _ => panic!("{case}: no such kind of case"),
        };
        json!({ "ok": answers })
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let answered = lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/directive"),
            "directive",
            |vector: Vector| {
                let answer = answer_case(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
        assert!(answered >= 4);
    }
}
