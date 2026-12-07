//! The shared vectors of `vectors/files/`, run through this crate.
//!
//! # The shape of a vector
//!
//! - `below/…`: `input` is `{ "path", "names" }`. `names` is `any` or
//!   `portable`, `any` where it is left out. `expect` is `{ "ok": { "path",
//!   "segments" } }`: the path as it is kept, its segments joined by `/`,
//!   and its segments, from the directory down.
//!
//! An error is its kind: `absolute`, `backslash` or `parent` where the path
//! leaves its directory, `empty`, `nul` or `unportable`.

#[cfg(test)]
mod directory {
    //! `vectors/files/`, read when the test runs.

    /// Every vector of `vectors/files/`, in the order of their cases.
    pub(crate) fn vectors() -> Vec<(String, String)> {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/files");
        lunarlight_testkit::vectors::read(directory).unwrap()
    }
}

#[cfg(test)]
mod runner {
    use lunarlight_files::{Below, Names};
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

    /// What a vector reads.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        path: String,
        names: Option<String>,
    }

    /// The answer to a vector of `case`, as a vector holds it.
    fn answer(case: &str, input: &Input) -> Json {
        assert!(
            case.starts_with("below/"),
            "{case} is no kind of case this runner knows"
        );
        let names = match input.names.as_deref() {
            None | Some("any") => Names::Any,
            Some("portable") => Names::Portable,
            Some(other) => panic!("{case} names no rule of names this runner knows: {other}"),
        };
        match Below::with(&input.path, names) {
            Ok(below) => json!({ "ok": { "path": below.as_str(), "segments": below.segments() } }),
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
            assert_eq!(vector.component, "files");
            assert_eq!(vector.case, path);
            let answer = answer(&vector.case, &vector.input);
            (vector.expect, answer)
        })
        .unwrap();
    }
}
