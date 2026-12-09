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
//! - `withheld/…`: `input` is `{ "lines" }`, texts another service wrote.
//!   `expect` is `{ "ok": [ … ] }`, one answer for each line, in order:
//!   `withheld`, `text`, `query` and `credentials` are what `withheld`,
//!   `withheld_text`, `without_query` and `without_credentials` make of
//!   it; `none` and `all` what `withheld_by` makes of it with a rule that
//!   takes no setting's name and with one that takes every name; `secret`
//!   whether `is_secret` takes the line as a setting's name; `login` the
//!   login `login` finds in it, or `null`; `worded` what a withholder
//!   whose marker is `(set, not shown)` makes of it; and `marker` whether
//!   the line may be a withholder's marker. `by-hand` holds texts written
//!   one by one, and `swept/…` every line put together from one name and
//!   the separators, values and texts around them that each rule starts
//!   at, stops at or looks past.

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
    use lunarlight_secret::withheld::{
        Withholder, is_secret, login, withheld, withheld_by, withheld_text, without_credentials,
        without_query,
    };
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

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Lines {
        lines: Vec<String>,
    }

    fn lines(input: Json) -> Json {
        let input: Lines = serde_json::from_value(input).unwrap();
        let worded = Withholder::new("(set, not shown)").unwrap();
        let answers: Vec<Json> = input
            .lines
            .iter()
            .map(|line| {
                let line = line.as_str();
                json!({
                    "withheld": withheld(line),
                    "text": withheld_text(line),
                    "query": without_query(line),
                    "credentials": without_credentials(line),
                    "none": withheld_by(line, &|_| false),
                    "all": withheld_by(line, &|_| true),
                    "secret": is_secret(line),
                    "login": login(line),
                    "worded": worded.withheld_text(line),
                    "marker": Withholder::new(line).is_some(),
                })
            })
            .collect();
        json!({ "ok": answers })
    }

    fn answer_case(case: &str, input: Json) -> Json {
        match case.split('/').next() {
            Some("setting") => setting(input),
            Some("withheld") => lines(input),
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
