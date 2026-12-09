//! The shared vectors of `vectors/secret/`, run through this crate.
//!
//! They hold the one rule for a setting's name that holds a credential, which
//! the withholder reads a settings line by and `redact` reads an
//! application's settings by.
//!
//! # The shapes
//!
//! - `setting/…`: `input` is `{ "name" }`, a setting's name. `expect` is
//!   `{ "ok": { "secret": <bool> } }`: whether the name holds one of the credential
//!   words or the account words anywhere, or one of the whole words as a
//!   word of its own, without regard to ASCII case. A word of a name is
//!   what stands between characters that are no ASCII letter or digit.

#[cfg(test)]
mod directory {
    //! `vectors/secret/`, read when the test runs.

    /// Every vector of `vectors/secret/`, in the order of their cases.
    pub(crate) fn vectors() -> Vec<(String, String)> {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/secret");
        lunarlight_testkit::vectors::read(directory).unwrap()
    }
}

#[cfg(test)]
mod runner {
    use lunarlight_secret::withheld::is_secret;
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
        input: Json,
        expect: Json,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Setting {
        name: String,
    }

    fn setting(input: Json) -> Json {
        let input: Setting = serde_json::from_value(input).unwrap();
        json!({ "ok": { "secret": is_secret(&input.name) } })
    }

    fn answer_case(case: &str, input: Json) -> Json {
        match case.split('/').next() {
            Some("setting") => setting(input),
            _ => panic!("{case}: no such kind of case"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let cases = directory::vectors()
            .into_iter()
            .map(|(path, text)| (path.clone(), (path, text)));
        answer_every(cases, |(path, text)| {
            let vector: Vector = serde_json::from_str(&text).unwrap();
            assert_eq!(vector.component, "secret");
            assert_eq!(vector.case, path);
            let answer = answer_case(&vector.case, vector.input);
            (vector.expect, answer)
        })
        .unwrap();
    }
}
