//! The shared vectors of `vectors/http/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A case of `template/` has `template` in its `input`, a path template.
//! Where it is refused, `expect` is its kind, whatever the case asks.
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
//! A case of `host/` has `name` in its `input`, a text read as a host name.
//!
//! - `host/read/…`: `expect` is `{ "ok": { "folded", "rooted", "labels" } }`:
//!   the name in lower case without the root's dot, whether it was written
//!   with that dot, and its labels as written, the root left out. Where the
//!   text is refused, `expect` is its kind.
//! - `host/refused/…`: the text is refused, and `expect` is
//!   `{ "ok": { "kind", "at" } }`: the kind of its first fault from the
//!   left and the byte that fault is at, counted from 0 in the text's UTF-8.
//! - `host/same/…`: `input` adds `other`, a second host name, and `expect`
//!   is `{ "ok": <bool> }`, whether the two name the same host.
//!
//! A case of `resolve/` has `base` and `reference` in its `input`, and
//! `expect` is `{ "ok": <the reference resolved against the base> }`, or
//! `{ "ok": null }` where the base has no scheme and so is no base. The
//! cases of `resolve/rfc3986/` are the examples of RFC 3986 §5.4, the
//! normal ones and the abnormal ones read strictly.
//!
//! A case of `date/` has `text` in its `input`, and `expect` is
//! `{ "ok": <seconds> }`, the whole seconds since 1970 began of the moment
//! the text names as an HTTP date, or `{ "ok": null }` where it names none.
//!
//! A case of `retry-after/` has `headers` in its `input`, each name and
//! value of a response in the order they were received, and `expect` is
//! `{ "ok": <milliseconds> }`, the whole milliseconds its `Retry-After` asks
//! to wait, or `{ "ok": null }` where it asks for none that can be read.
//!
//! A case of `structured/dictionary/` has `field` in its `input`, a field
//! read as an RFC 9651 dictionary. `expect` is `{ "ok": { "members" } }`,
//! each key and its member in the order the keys were first written, or
//! `{ "ok": { "malformed": <at> } }`, the byte where reading stopped. A
//! member is `{ "item", "parameters" }` or `{ "inner", "parameters" }`,
//! `inner` its items; `parameters` is a list of each key and its bare
//! item. A bare item is an object of one field named by its kind:
//! `integer`, `decimal` in thousandths, `string`, `token`, `bytes` as a
//! list of numbers, `boolean`, `date` in seconds, or `display`.
//!
//! An error is its kind. A template is refused as `too_long`, `relative`,
//! `character`, `empty_segment`, `dot_segment`, `unclosed`, `unopened`,
//! `nested`, `name`, `repeated` or `adjacent`; it is not filled as
//! `missing`, `unknown`, `repeated`, `empty`, `dot` or `base`. A host name
//! is refused as `empty`, `too_long`, `empty_label`, `label_too_long`,
//! `character`, `hyphen` or `numeric`.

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

    use lunarlight_http::reference::resolve;
    use lunarlight_http::structured::{
        Bare, Item, Member, Parameters, StructuredError, parse_dictionary,
    };
    use lunarlight_http::{Headers, HostName, PathTemplate, Response, http_date};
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
        template: Option<String>,
        name: Option<String>,
        other: Option<String>,
        paths: Option<Vec<String>>,
        values: Option<BTreeMap<String, String>>,
        base: Option<String>,
        reference: Option<String>,
        text: Option<String>,
        field: Option<String>,
        headers: Option<Vec<(String, String)>>,
    }

    /// The answer to a vector of `case`, as a vector holds it.
    fn answer(case: &str, input: &Input) -> Json {
        if case.starts_with("host/") {
            return host(case, input);
        }
        if case.starts_with("date/") {
            let text = input.text.as_deref().expect("the vector names a text");
            return json!({ "ok": http_date(text).map(jiff::Timestamp::as_second) });
        }
        if case.starts_with("structured/dictionary/") {
            let field = input.field.as_deref().expect("the vector names a field");
            return match parse_dictionary(field) {
                Ok(members) => {
                    let members = members
                        .iter()
                        .map(|(key, member)| json!([key, member_of(member)]));
                    json!({ "ok": { "members": members.collect::<Vec<_>>() } })
                }
                Err(refused) => {
                    let StructuredError::Malformed { at } = refused else {
                        panic!("a dictionary is refused as malformed alone")
                    };
                    json!({ "ok": { "malformed": at } })
                }
            };
        }
        if case.starts_with("retry-after/") {
            let headers = input.headers.clone().expect("the vector names headers");
            let response = Response::new(429, Headers::received(headers), "");
            let wait = response.retry_after().map(|wait| wait.as_millis());
            let wait = wait.map(|wait| u64::try_from(wait).expect("a wait a vector holds"));
            return json!({ "ok": wait });
        }
        if case.starts_with("resolve/") {
            let base = input.base.as_deref().expect("the vector names a base");
            let reference = input.reference.as_deref();
            let reference = reference.expect("the vector names a reference");
            return json!({ "ok": resolve(base, reference) });
        }
        let template = input
            .template
            .as_deref()
            .expect("the vector names a template");
        let template = match PathTemplate::new(template) {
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

    /// A member of a dictionary, as a vector holds it.
    fn member_of(member: &Member) -> Json {
        match member {
            Member::Item(item) => item_of(item),
            Member::InnerList(list) => json!({
                "inner": list.items.iter().map(item_of).collect::<Vec<_>>(),
                "parameters": parameters_of(&list.parameters),
            }),
        }
    }

    fn item_of(item: &Item) -> Json {
        json!({ "item": bare_of(&item.bare), "parameters": parameters_of(&item.parameters) })
    }

    fn parameters_of(parameters: &Parameters) -> Json {
        let each = parameters
            .iter()
            .map(|(key, bare)| json!([key, bare_of(bare)]));
        Json::Array(each.collect())
    }

    fn bare_of(bare: &Bare) -> Json {
        match bare {
            Bare::Integer(number) => json!({ "integer": number }),
            Bare::Decimal(decimal) => json!({ "decimal": decimal.thousandths() }),
            Bare::String(text) => json!({ "string": text }),
            Bare::Token(token) => json!({ "token": token }),
            Bare::Bytes(bytes) => json!({ "bytes": bytes }),
            Bare::Boolean(flag) => json!({ "boolean": flag }),
            Bare::Date(seconds) => json!({ "date": seconds }),
            Bare::DisplayString(text) => json!({ "display": text }),
        }
    }

    /// The answer to a vector of `case` below `host/`.
    fn host(case: &str, input: &Input) -> Json {
        let text = input.name.as_deref().expect("the vector names a host name");
        let read = HostName::new(text);
        if case.starts_with("host/read/") {
            match read {
                Ok(name) => json!({ "ok": {
                    "folded": name.folded(),
                    "rooted": name.is_rooted(),
                    "labels": name.labels().collect::<Vec<_>>(),
                } }),
                Err(refused) => json!({ "error": refused.kind() }),
            }
        } else if case.starts_with("host/refused/") {
            let refused = read.expect_err("the vector names a text that is refused");
            json!({ "ok": { "kind": refused.kind(), "at": refused.at() } })
        } else if case.starts_with("host/same/") {
            let other = input.other.as_deref().expect("the vector names another");
            let other = HostName::new(other).expect("the other is a host name");
            json!({ "ok": read.expect("the name is a host name") == other })
        } else {
            panic!("{case} is no kind of case this runner knows");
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
