//! The shared vectors of `vectors/http/`, run through this crate.
//!
//! # The shape of a vector
//!
//! Every `input` has `template`, a path template. Where it is refused,
//! `expect` is its kind, whatever the case asks.
//!
//! - `template/check/…`: `expect` is `{ "ok": { "parameters" } }`, the
//!   names of the template's parameters in the order they appear.
//! - `template/match/…`: `input` adds `paths`. `expect` is `{ "ok": [ … ] }`,
//!   one item for each path: `null` where it is none of the template's, and
//!   otherwise an object of each parameter's value, as the path writes it,
//!   by its name.
//! - `template/fill/…`: `input` adds `values`, an object of a value by a
//!   parameter's name, and may add `base`, the URL the path is put below.
//!   `expect` is `{ "ok": <path or URL> }`.
//!
//! An error is its kind. A template is refused as `too_long`, `relative`,
//! `character`, `empty_segment`, `dot_segment`, `unclosed`, `unopened`,
//! `nested`, `name`, `repeated` or `adjacent`; it is not filled as
//! `missing`, `unknown`, `repeated`, `empty`, `dot` or `base`.

#[cfg(test)]
mod directory {
    //! `vectors/http/`, read when the test runs.

    /// Every vector of `vectors/http/`, in the order of their cases.
    pub(crate) fn vectors() -> Vec<(String, String)> {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/http");
        lunarlight_testkit::vectors::read(directory).unwrap()
    }
}

#[cfg(test)]
mod runner {
    use std::collections::BTreeMap;

    use lunarlight_http::PathTemplate;
    use lunarlight_testkit::vectors::answer_every;
    use serde::Deserialize;
    use serde_json::{Map, Value as Json, json};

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
        template: String,
        paths: Option<Vec<String>>,
        values: Option<BTreeMap<String, String>>,
        base: Option<String>,
    }

    /// The answer to a vector of `case`, as a vector holds it.
    fn answer(case: &str, input: &Input) -> Json {
        let template = match PathTemplate::new(&input.template) {
            Ok(template) => template,
            Err(refused) => return json!({ "error": refused.kind() }),
        };
        let answered = if case.starts_with("template/check/") {
            Ok(json!({ "parameters": template.parameters().collect::<Vec<_>>() }))
        } else if case.starts_with("template/match/") {
            let paths = input.paths.as_ref().expect("the vector names paths");
            let matched = paths.iter().map(|path| {
                template.matches(path).map(|values| {
                    let values = values.into_iter();
                    let values = values.map(|(name, value)| (name.to_owned(), json!(value)));
                    Json::Object(values.collect::<Map<_, _>>())
                })
            });
            Ok(json!(matched.collect::<Vec<_>>()))
        } else if case.starts_with("template/fill/") {
            let values = input.values.as_ref().expect("the vector names values");
            let values = values.iter();
            match &input.base {
                Some(base) => template.under(base, values),
                None => template.fill(values),
            }
            .map(Json::from)
            .map_err(|refused| refused.kind())
        } else {
            panic!("{case} is no kind of case this runner knows");
        };
        match answered {
            Ok(answer) => json!({ "ok": answer }),
            Err(kind) => json!({ "error": kind }),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let cases = directory::vectors()
            .into_iter()
            .map(|(path, text)| (path.clone(), (path, text)));
        answer_every(cases, |(path, text)| {
            let vector: Vector = serde_json::from_str(&text).unwrap();
            assert_eq!(vector.component, "http");
            assert_eq!(vector.case, path);
            let answer = answer(&vector.case, &vector.input);
            (vector.expect, answer)
        })
        .unwrap();
    }
}
