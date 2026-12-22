//! The shared vectors of `vectors/translate/`, run through this crate.
//!
//! They hold the request each service is sent, what each answer is read
//! as, texts split into batches, a language's tag as each service names
//! it, and DeepL's glossaries created, listed and deleted.
//!
//! # The shapes
//!
//! Every `input` names its `service`: `deepl`, `google`, `google-basic`,
//! `azure` or `libretranslate`. Beside it, each where it is given:
//!
//! - `base`, the API's base in place of the service's own, and for
//!   `libretranslate` the server's, `https://translate.example` where none
//!   is given; `http`, `true` where plain HTTP to any host is allowed;
//! - `key` or `token`, the credential; `project` and `location`, Google's,
//!   `my-project` and `global` where none is given; `region`, Azure's;
//! - `bounds`, `{ "texts", "characters", "text_characters", "bytes" }`,
//!   what one request may carry in place of the service's own, starting
//!   from no bound at all;
//! - `limits`, `{ "answer", "depth", "excerpt" }`, what an answer is read
//!   within, each left out the reader's own (2 MiB, 16 and 300).
//!
//! What is asked is `translate`: `{ "to", "from", "texts", "formality",
//! "glossary", "context" }`, the languages as tags, the formality by its
//! name and the glossary by its id. Each text is a string to translate, or
//! a list of pieces, each `{ "translate": … }` or `{ "keep": … }`.
//!
//! - `request/<service>/…`: `expect` is `{ "ok": { "method", "url",
//!   "headers", "sealed", "body" } }`, the request written: its headers as
//!   `Name: value` in order with the credential in full, whether its body
//!   is sealed, and its body as the JSON it holds, or `null` where it has
//!   none.
//! - `answer/<service>/…`: `input` has a `response`, `{ "status",
//!   "headers", "body", "most_bytes" }`, its headers as pairs, and its body
//!   a string taken as it is, any other JSON written compactly, or `null`
//!   for one longer than was read, beside the `most_bytes` that were.
//!   `expect` is `{ "ok": { "translations", "billed" } }`: each
//!   translation as `{ "text", "detected" }`, or `{ "lost", "detected" }`
//!   with `dropped`, `repeated` or `markup` where its kept parts could not
//!   be read back, the detected language as a tag or `null`, and the
//!   characters billed or `null`.
//! - `batches/…`: `expect` is `{ "ok": [ … ] }`, the number of texts in
//!   each batch, in order.
//! - `language/<service>/…`: `input` has a `tag`, and `expect` is `{ "ok":
//!   { "to", "from" } }`, the language as the service names the one it
//!   translates to and the one it translates from.
//! - `glossary/…`: `input` has `glossary`, `{ "name", "dictionaries" }`
//!   with each dictionary `{ "from", "to", "terms" }` and each term a pair,
//!   to create one; or `list`, `true`; or `delete`, an id. Without a
//!   `response`, `expect` is the request, as `request/` writes one. With
//!   one, it is `{ "ok": … }` with the glossary as `{ "id", "name",
//!   "dictionaries", "created" }`, each dictionary `{ "from", "to",
//!   "entries" }`, a list of them, or `null` for one deleted.
//!
//! A refusal is `{ "error" }`, the kind's name, with what the error names
//! beside it: `status`, the status answered; `wait_ms`, the wait the
//! service asked for, `retry_after()`, in milliseconds; `text`, the place
//! of the text that is too long; and `most_bytes`, the most bytes of an
//! answer that were read.
//!
//! # Where the cases come from
//!
//! The requests and the answers are written as each service's reference
//! documents them, with test keys of no account. The refusals are the
//! statuses, codes and sentences each service documents, and the hostile
//! answers are of this suite's own making: an answer that is no JSON, of
//! another shape, with a key twice, longer or deeper than is read and at
//! each of those limits, and markup that drops, repeats or breaks a kept
//! part, or never ends.

#[cfg(test)]
mod runner {
    use lunarlight_http::Request;
    use lunarlight_locale::Tag;
    use lunarlight_secret::Secret;
    use lunarlight_testkit::exchange::headers;
    use lunarlight_testkit::vectors::{Answered, Vector};
    use lunarlight_translate::{
        Api, Bounds, Dictionary, Error, Formality, Glossary, GlossaryInfo, Limits, Service, Text,
        Translate, Translated,
    };
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        service: String,
        base: Option<String>,
        #[serde(default)]
        http: bool,
        key: Option<String>,
        token: Option<String>,
        project: Option<String>,
        location: Option<String>,
        region: Option<String>,
        bounds: Option<Bound>,
        limits: Option<Read>,
        translate: Option<Asked>,
        tag: Option<String>,
        glossary: Option<Made>,
        list: Option<bool>,
        delete: Option<String>,
        response: Option<Answered>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Bound {
        texts: Option<usize>,
        characters: Option<usize>,
        text_characters: Option<usize>,
        bytes: Option<usize>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Read {
        answer: Option<usize>,
        depth: Option<usize>,
        excerpt: Option<usize>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Asked {
        to: String,
        from: Option<String>,
        texts: Vec<Json>,
        formality: Option<String>,
        glossary: Option<String>,
        context: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Made {
        name: String,
        dictionaries: Vec<Paired>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Paired {
        from: String,
        to: String,
        terms: Vec<(String, String)>,
    }

    fn tag(text: &str) -> Tag {
        text.parse().unwrap()
    }

    /// A text as a case writes it: a string to translate, or a list of
    /// pieces, each `{ "translate": … }` or `{ "keep": … }`.
    fn text(written: Json) -> Text {
        match written {
            Json::String(words) => Text::from(words),
            Json::Array(pieces) => pieces.into_iter().fold(Text::new(), |text, piece| {
                match (piece.get("translate"), piece.get("keep")) {
                    (Some(words), None) => text.translate(words.as_str().unwrap()),
                    (None, Some(kept)) => text.keep(kept.as_str().unwrap()),
                    _ => panic!("no such piece {piece}"),
                }
            }),
            other => panic!("no such text {other}"),
        }
    }

    fn translate(asked: Asked) -> Result<Translate, Error> {
        let mut translate = Translate::new(tag(&asked.to))?;
        if let Some(from) = &asked.from {
            translate = translate.from(tag(from))?;
        }
        translate = translate.texts(asked.texts.into_iter().map(text));
        if let Some(formality) = &asked.formality {
            translate = translate.formality(Formality::named(formality).unwrap());
        }
        if let Some(glossary) = &asked.glossary {
            translate = translate.glossary(glossary)?;
        }
        if let Some(context) = &asked.context {
            translate = translate.context(context);
        }
        Ok(translate)
    }

    fn api(input: &Input) -> Result<Api, Error> {
        let service = Service::named(&input.service).unwrap();
        let mut api = match service {
            Service::DeepL => Api::deepl(),
            Service::Google => Api::google(
                input.project.as_deref().unwrap_or("my-project"),
                input.location.as_deref().unwrap_or("global"),
            )?,
            Service::GoogleBasic => Api::google_basic(),
            Service::Azure => Api::azure(),
            _ => {
                let base = input.base.as_deref().unwrap_or("https://translate.example");
                if input.http {
                    Api::libretranslate_allowing_http(base)?
                } else {
                    Api::libretranslate(base)?
                }
            }
        };
        if service != Service::LibreTranslate
            && let Some(base) = &input.base
        {
            api = if input.http {
                api.at_allowing_http(base)?
            } else {
                api.at(base)?
            };
        }
        if let Some(key) = &input.key {
            api = api.key(Secret::new(key.clone()))?;
        }
        if let Some(token) = &input.token {
            api = api.token(Secret::new(token.clone()))?;
        }
        if let Some(region) = &input.region {
            api = api.region(region)?;
        }
        if let Some(bound) = &input.bounds {
            let mut bounds = Bounds::NONE;
            if let Some(most) = bound.texts {
                bounds = bounds.texts(most);
            }
            if let Some(most) = bound.characters {
                bounds = bounds.characters(most);
            }
            if let Some(most) = bound.text_characters {
                bounds = bounds.text_characters(most);
            }
            if let Some(most) = bound.bytes {
                bounds = bounds.bytes(most);
            }
            api = api.bounds(bounds);
        }
        if let Some(read) = &input.limits {
            let mut limits = Limits::new();
            if let Some(most) = read.answer {
                limits = limits.answer(most);
            }
            if let Some(depth) = read.depth {
                limits = limits.depth(depth);
            }
            if let Some(excerpt) = read.excerpt {
                limits = limits.excerpt(excerpt);
            }
            api = api.limits(limits);
        }
        Ok(api)
    }

    /// A request as a vector expects it: its headers as `Name: value` with
    /// the key in full, whether its body is sealed, and its body as the
    /// JSON it holds, or `null` where it has none.
    fn sent(request: &Request) -> Json {
        let headers = headers(&request.headers);
        let body = if request.body.is_empty() {
            Json::Null
        } else {
            serde_json::from_slice(&request.body).unwrap()
        };
        json!({
            "method": request.method.as_str(),
            "url": request.url.expose().as_str(),
            "headers": headers,
            "sealed": request.sealed,
            "body": body,
        })
    }

    fn translated(translated: &Translated) -> Json {
        let translations: Vec<Json> = translated
            .translations()
            .iter()
            .map(|translation| {
                let detected = translation.detected().map(Tag::as_str);
                match translation.text() {
                    Ok(text) => json!({ "text": text, "detected": detected }),
                    Err(lost) => json!({ "lost": lost.kind(), "detected": detected }),
                }
            })
            .collect();
        json!({ "translations": translations, "billed": translated.billed() })
    }

    fn glossary_info(info: &GlossaryInfo) -> Json {
        let dictionaries: Vec<Json> = info
            .dictionaries()
            .iter()
            .map(|dictionary| {
                json!({
                    "from": dictionary.from().map(Tag::as_str),
                    "to": dictionary.to().map(Tag::as_str),
                    "entries": dictionary.entries(),
                })
            })
            .collect();
        json!({
            "id": info.id(),
            "name": info.name(),
            "dictionaries": dictionaries,
            "created": info.created(),
        })
    }

    fn glossary(made: Made) -> Glossary {
        made.dictionaries
            .into_iter()
            .fold(Glossary::new(&made.name), |glossary, paired| {
                let dictionary = paired.terms.iter().fold(
                    Dictionary::new(tag(&paired.from), tag(&paired.to)),
                    |dictionary, (source, target)| dictionary.term(source, target),
                );
                glossary.dictionary(dictionary)
            })
    }

    fn answer(case: &str, mut input: Input) -> Result<Json, Error> {
        let api = api(&input)?;
        let response = input.response.take().map(Answered::response);
        match case.split('/').next() {
            Some("language") => {
                let tag = tag(input.tag.as_deref().unwrap());
                let service = api.service();
                Ok(json!({ "to": service.target_code(&tag), "from": service.source_code(&tag) }))
            }
            Some("batches") => {
                let batches = api.batches(&translate(input.translate.take().unwrap())?)?;
                Ok(batches
                    .iter()
                    .map(|batch| batch.all_texts().len())
                    .collect::<Vec<_>>()
                    .into())
            }
            Some("glossary") => {
                if let Some(made) = input.glossary.take() {
                    let manage = api.create_glossary(&glossary(made))?;
                    return match response {
                        Some(response) => Ok(glossary_info(&manage.read(&response)?)),
                        None => Ok(sent(manage.request())),
                    };
                }
                if let Some(id) = &input.delete {
                    let manage = api.delete_glossary(id)?;
                    return match response {
                        Some(response) => manage.read(&response).map(|()| json!(null)),
                        None => Ok(sent(manage.request())),
                    };
                }
                assert_eq!(input.list, Some(true), "{case}: create, list or delete");
                let manage = api.list_glossaries()?;
                match response {
                    Some(response) => Ok(manage
                        .read(&response)?
                        .iter()
                        .map(glossary_info)
                        .collect::<Vec<_>>()
                        .into()),
                    None => Ok(sent(manage.request())),
                }
            }
            Some("request") => {
                let call = api.call(&translate(input.translate.take().unwrap())?)?;
                Ok(sent(call.request()))
            }
            Some("answer") => {
                let call = api.call(&translate(input.translate.take().unwrap())?)?;
                Ok(translated(&call.read(&response.unwrap())?))
            }
            _ => panic!("{case}: no such kind of case"),
        }
    }

    /// An error as a vector expects it: its kind, and the status, the
    /// wait, the text and the most bytes read where it names them.
    fn refused(error: &Error) -> Json {
        let mut expected = json!({ "error": error.kind() });
        if let Some(status) = error.status() {
            expected["status"] = json!(status);
        }
        if let Some(wait) = error.retry_after() {
            expected["wait_ms"] = json!(u64::try_from(wait.as_millis()).unwrap());
        }
        if let Some(text) = error.text() {
            expected["text"] = json!(text);
        }
        if let Some(most) = error.most() {
            expected["most_bytes"] = json!(most);
        }
        expected
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/translate"),
            "translate",
            |vector: Vector| {
                let input: Input = serde_json::from_value(vector.input).unwrap();
                let answer = match answer(&vector.case, input) {
                    Ok(answer) => json!({ "ok": answer }),
                    Err(error) => refused(&error),
                };
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
