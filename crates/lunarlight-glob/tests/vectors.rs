//! The shared vectors of `vectors/glob/`, run through this crate.
//!
//! # The shape of a vector
//!
//! - `match/…`: `input` is `{ "glob", "deep", "confined", "classes",
//!   "escapes", "paths" }`. `deep` says whether a `**` segment crosses
//!   directories, `true` where it is left out; `confined` whether the glob
//!   is kept below its root, `classes` whether `[...]` is a class and
//!   `escapes` whether `\` escapes, each `false` where it is left out.
//!   `expect` is `{ "ok": { "base", "depth", "literal", "matched" } }`:
//!   the glob's base, the number of segments of every path it matches or
//!   `null` where that is not fixed, whether it holds no wildcard, and
//!   those of `paths` it matches, in their order.
//! - `below/…`: `input` is `{ "path" }`. `expect` is `{ "ok": null }` where
//!   the path stays below its root.
//!
//! An error is its kind: `too_long`, `absolute`, `parent` or `backslash`.

#[cfg(test)]
mod directory {
    //! `vectors/glob/`, read when the test runs.

    /// Every vector of `vectors/glob/`, in the order of their cases.
    pub(crate) fn vectors() -> Vec<(String, String)> {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/glob");
        lunarlight_testkit::vectors::read(directory).unwrap()
    }
}

#[cfg(test)]
mod runner {
    use lunarlight_glob::{Glob, Options, stays_below};
    use lunarlight_testkit::vectors::answer_every;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    use super::directory;

    /// A vector, as `vectors/README.md` defines one.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Vector {
        component: String,
        case: String,
        input: Input,
        expect: Json,
    }

    /// What a vector reads: the fields each kind of case uses.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        glob: Option<String>,
        deep: Option<bool>,
        confined: Option<bool>,
        classes: Option<bool>,
        escapes: Option<bool>,
        paths: Option<Vec<String>>,
        path: Option<String>,
    }

    /// The answer to a vector of `case`, as a vector holds it.
    fn answer(case: &str, input: &Input) -> Json {
        let answered = if case.starts_with("match/") {
            let options = Options::new()
                .deep(input.deep.unwrap_or(true))
                .confined(input.confined.unwrap_or(false))
                .classes(input.classes.unwrap_or(false))
                .escapes(input.escapes.unwrap_or(false));
            let text = input.glob.as_deref().expect("the vector names a glob");
            Glob::with(text, options).map(|glob| {
                let paths = input.paths.iter().flatten();
                let matched: Vec<&String> = paths.filter(|path| glob.matches(path)).collect();
                json!({
                    "base": glob.base(),
                    "depth": glob.depth(),
                    "literal": glob.is_literal(),
                    "matched": matched,
                })
            })
        } else if case.starts_with("below/") {
            let path = input.path.as_deref().expect("the vector names a path");
            stays_below(path).map(|()| Json::Null)
        } else {
            panic!("{case} is no kind of case this runner knows");
        };
        match answered {
            Ok(answer) => json!({ "ok": answer }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let cases = directory::vectors()
            .into_iter()
            .map(|(path, text)| (path.clone(), (path, text)));
        answer_every(cases, |(path, text)| {
            let vector: Vector = serde_json::from_str(&text).unwrap();
            assert_eq!(vector.component, "glob");
            assert_eq!(vector.case, path);
            let answer = answer(&vector.case, &vector.input);
            (vector.expect, answer)
        })
        .unwrap();
    }
}
