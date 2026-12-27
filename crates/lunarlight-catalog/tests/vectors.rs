//! The shared vectors of `vectors/catalog/`, run through this crate.
//!
//! # The shape
//!
//! - `check/…`: `input` is `{ "files" }`, each file of a catalog by its
//!   name, its text whole. `expect` is `{ "ok": [{ "kind", "file", "id" },
//!   …] }`, everything the check finds, in its order; or `{ "error",
//!   "file", "line" }` where a file is not read, `line` left out where the
//!   refusal is about the whole file.
//! - `source/…`: `input` is `{ "message" }`. `expect` is `{ "ok": <text> }`,
//!   what a translation of it names it by.

#[cfg(test)]
mod runner {
    use lunarlight_catalog::{Catalog, Error, Limits, check, source_of};
    use lunarlight_testkit::vectors::Vector;
    use serde_json::{Value as Json, json};

    fn checked(input: &Json) -> Json {
        let files = input["files"].as_object().unwrap();
        let files = files
            .iter()
            .map(|(name, text)| (name.as_str(), text.as_str().unwrap()));
        match Catalog::read(files, Limits::new()) {
            Ok(catalog) => {
                let found: Vec<Json> = check(&catalog)
                    .iter()
                    .map(|one| {
                        json!({ "kind": one.kind().name(), "file": one.file(), "id": one.id() })
                    })
                    .collect();
                json!({ "ok": found })
            }
            Err(error) => refused(&error),
        }
    }

    fn refused(error: &Error) -> Json {
        let mut answer = json!({ "error": error.kind(), "file": error.file() });
        if let Some(line) = error.line() {
            answer["line"] = json!(line);
        }
        answer
    }

    fn answer(case: &str, input: &Json) -> Json {
        if case.starts_with("check/") {
            checked(input)
        } else if case.starts_with("source/") {
            json!({ "ok": source_of(input["message"].as_str().unwrap()) })
        } else {
            panic!("{case}: no such kind of case")
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/catalog"),
            "catalog",
            |vector: Vector| {
                let answer = answer(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
