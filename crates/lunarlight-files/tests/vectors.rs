//! The shared vectors of `vectors/files/`, run through this crate.
//!
//! # The shape of a vector
//!
//! - `below/…`: `input` is `{ "path", "names", "separators", "root" }`.
//!   `names` is `any`, `everywhere` or `portable`, `any` where it is left
//!   out;
//!   `separators` is `slash` or `both`, `slash` where it is left out, `both`
//!   reading a `\` as a separator as Windows does; and `root`, where it is
//!   `true`, reads the path as one that may name the directory itself.
//!   `expect` is `{ "ok": { "path", "segments" } }`: the path as it is
//!   kept, its segments joined by `/`, and its segments, from the directory
//!   down; or `{ "ok": null }` for the directory itself.
//!
//! An error is its kind: `absolute`, `backslash` or `parent` where the path
//! leaves its directory, `empty`, `nul` or `unportable`.

#[cfg(test)]
mod runner {
    use lunarlight_files::{Below, Names, Reading, Separators};
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// What a vector reads.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        path: String,
        names: Option<String>,
        separators: Option<String>,
        root: Option<bool>,
    }

    /// The answer to a vector of `case`, as a vector holds it.
    fn answer(case: &str, input: &Input) -> Json {
        assert!(
            case.starts_with("below/"),
            "{case} is no kind of case this runner knows"
        );
        let names = match input.names.as_deref() {
            None | Some("any") => Names::Any,
            Some("everywhere") => Names::Everywhere,
            Some("portable") => Names::Portable,
            Some(other) => panic!("{case} names no rule of names this runner knows: {other}"),
        };
        let separators = match input.separators.as_deref() {
            None | Some("slash") => Separators::Slash,
            Some("both") => Separators::Both,
            Some(other) => panic!("{case} names no separators this runner knows: {other}"),
        };
        let reading = Reading::new().names(names).separators(separators);
        let read = if input.root == Some(true) {
            Below::or_root(&input.path, reading)
        } else {
            Below::with(&input.path, reading).map(Some)
        };
        match read {
            Ok(Some(below)) => {
                json!({ "ok": { "path": below.as_str(), "segments": below.segments() } })
            }
            Ok(None) => json!({ "ok": null }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/files"),
            "files",
            |vector: Vector<Input>| {
                let answer = answer(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
