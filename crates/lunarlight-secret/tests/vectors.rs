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
//! - `excerpt/…`: `input` is `{ "said", "most" }`, another system's words
//!   and the most characters kept of them. `expect` is `{ "ok": <text> }`,
//!   what `Quoted::excerpt` keeps: at most `most` characters, withheld
//!   before they are cut, of `said` as far as four times `most`, and 1024
//!   characters at the least, reaches, and the cut withheld again.
//! - `without-secrets/…`: `input` is `{ "text", "secrets", "named" }`, a
//!   text, the secrets known to be in it, each `{ "value", "name" }` with
//!   its name left out where it has none, and whether each is written as it
//!   redacts itself, by its name where it has one, or as the bare marker.
//!   `expect` is `{ "ok": <text> }`, what `without_secrets` makes of it:
//!   the longest value, counted in UTF-8 bytes, taken out first, of two as
//!   long the first in the list, and an empty one passed over.

#[cfg(test)]
mod runner {
    use lunarlight_secret::withheld::{
        Quoted, Withholder, is_secret, login, withheld, withheld_by, withheld_text,
        without_credentials, without_query,
    };
    use lunarlight_secret::{REDACTED, Secret, without_secrets};
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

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

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Said {
        said: String,
        most: usize,
    }

    fn excerpt(input: Json) -> Json {
        let input: Said = serde_json::from_value(input).unwrap();
        json!({ "ok": Quoted::excerpt(&input.said, input.most).as_str() })
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Known {
        value: String,
        name: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Holding {
        text: String,
        secrets: Vec<Known>,
        named: bool,
    }

    fn taken_out(input: Json) -> Json {
        let input: Holding = serde_json::from_value(input).unwrap();
        let secrets: Vec<Secret<String>> = input
            .secrets
            .into_iter()
            .map(|known| match known.name {
                Some(name) => Secret::named(name, known.value),
                None => Secret::new(known.value),
            })
            .collect();
        let taken = without_secrets(&input.text, &secrets, |secret| {
            if input.named {
                secret.redacted()
            } else {
                REDACTED.to_owned()
            }
        });
        json!({ "ok": taken })
    }

    fn answer_case(case: &str, input: Json) -> Json {
        match case.split('/').next() {
            Some("setting") => setting(input),
            Some("withheld") => lines(input),
            Some("excerpt") => excerpt(input),
            Some("without-secrets") => taken_out(input),
            _ => panic!("{case}: no such kind of case"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/secret"),
            "secret",
            |vector: Vector| {
                let answer = answer_case(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
