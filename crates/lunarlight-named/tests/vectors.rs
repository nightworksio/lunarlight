//! The shared vectors of `vectors/named/`, run through this crate.
//!
//! They hold how far apart two names are, how many edits a budget allows
//! a name, which known name a misspelt one most likely meant, the words of
//! a name and the name in each casing. Every count is of characters,
//! Unicode scalar values, and never of bytes.
//!
//! # The shapes
//!
//! A budget is `{ "fewest", "letters_per_edit" }`: it allows a name of `n`
//! characters `max(fewest, n ÷ letters_per_edit)` edits, the division
//! rounded down, and `fewest` alone where `letters_per_edit` is 0. Where it
//! has `"adds": true` it allows the two together, `fewest + n ÷
//! letters_per_edit`. Where a case leaves it out, the budget is the standard
//! one, `{ "fewest": 1, "letters_per_edit": 3 }`.
//!
//! - `edits/…`: `input` is `{ "one", "other" }`. `expect` is
//!   `{ "ok": { "edits": <n> } }`, how many characters must be inserted,
//!   removed or replaced to make `one` into `other`, case counting.
//! - `within/…`: `input` is `{ "one", "other", "most" }`. `expect` is
//!   `{ "ok": { "edits": <n> } }`, the edits as `edits/…` counts them,
//!   where they are at most `most`, and `null` where they are more.
//! - `budget/…`: `input` is `{ "name", "budget" }`, the budget left out
//!   where it is the standard one. `expect` is `{ "ok": { "edits": <n> } }`,
//!   how many edits the budget allows `name`.
//! - `nearest/…`: `input` is `{ "name", "known", "budget" }`, a misspelt
//!   name, the list of names known, and the budget, left out where it is
//!   the standard one. `expect` is `{ "ok": { "nearest": <name> } }`, the
//!   known name fewest edits from `name` within what the budget allows it,
//!   as `known` writes it, or `null` where none is that near. ASCII's
//!   letters are compared without their case, and no other letter is;
//!   of names equally near, one that `name` is the start of wins, compared
//!   without ASCII's case, and then the first in `known`.
//! - `words/…`: `input` is `{ "text" }`, and `expect` is
//!   `{ "ok": { "words": [...] } }`, the words as the text writes them.
//! - `casing/…`: `input` is `{ "text" }`, and `expect` is
//!   `{ "ok": { "camel", "kebab", "pascal", "screaming_snake", "snake" } }`,
//!   the text in each casing.

#[cfg(test)]
mod runner {
    use lunarlight_named::{Budget, Casing, edits, nearest, within, words};
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Map, Value as Json, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Allowance {
        fewest: usize,
        letters_per_edit: usize,
        #[serde(default)]
        adds: bool,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Pair {
        one: String,
        other: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Bounded {
        one: String,
        other: String,
        most: usize,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Allowed {
        name: String,
        budget: Option<Allowance>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Misspelt {
        name: String,
        known: Vec<String>,
        budget: Option<Allowance>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Written {
        text: String,
    }

    fn budget(given: Option<Allowance>) -> Budget {
        given.map_or(Budget::STANDARD, |given| {
            let made = if given.adds {
                Budget::adding
            } else {
                Budget::new
            };
            made(given.fewest, given.letters_per_edit)
        })
    }

    fn apart(input: Json) -> Json {
        let input: Pair = serde_json::from_value(input).unwrap();
        json!({ "ok": { "edits": edits(&input.one, &input.other) } })
    }

    fn bounded(input: Json) -> Json {
        let input: Bounded = serde_json::from_value(input).unwrap();
        let one: Vec<char> = input.one.chars().collect();
        let other: Vec<char> = input.other.chars().collect();
        json!({ "ok": { "edits": within(&one, &other, input.most) } })
    }

    fn allowed(input: Json) -> Json {
        let input: Allowed = serde_json::from_value(input).unwrap();
        json!({ "ok": { "edits": budget(input.budget).allows(&input.name) } })
    }

    fn meant(input: Json) -> Json {
        let input: Misspelt = serde_json::from_value(input).unwrap();
        let known = input.known.iter().map(String::as_str);
        json!({ "ok": { "nearest": nearest(&input.name, known, budget(input.budget)) } })
    }

    fn split(input: Json) -> Json {
        let input: Written = serde_json::from_value(input).unwrap();
        json!({ "ok": { "words": words(&input.text) } })
    }

    fn cased(input: Json) -> Json {
        let input: Written = serde_json::from_value(input).unwrap();
        let answer: Map<String, Json> = Casing::ALL
            .into_iter()
            .map(|casing| (casing.name().to_owned(), json!(casing.of(&input.text))))
            .collect();
        json!({ "ok": answer })
    }

    fn answer_case(case: &str, input: Json) -> Json {
        match case.split('/').next() {
            Some("edits") => apart(input),
            Some("within") => bounded(input),
            Some("budget") => allowed(input),
            Some("nearest") => meant(input),
            Some("words") => split(input),
            Some("casing") => cased(input),
            _ => panic!("{case}: no such kind of case"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/named"),
            "named",
            |vector: Vector| {
                let answer = answer_case(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
