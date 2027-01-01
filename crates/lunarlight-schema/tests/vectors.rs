//! The vectors in `vectors/schema/`, answered by this crate.
//!
//! Every schema and every value is written as a string, the JSON text it
//! is, so its members keep their order and its numbers their spelling in
//! every language, and a span counts its bytes. `documents` is a list of
//! `[name, text]`, and the schema checks against `entry`, or the first of
//! them where there is none. `limits` sets any of `bytes`, `depth`,
//! `documents`, `schemas`, `pattern`, `nesting` and `work` on the defaults.
//!
//! - `suite/`: a case of the official JSON Schema Test Suite, in a
//!   directory named as its file, at the commit `suite/convert.py` names
//!   and under the licence in `suite/LICENSE.txt`. `input` is `{
//!   "description", "schema", "external"?: [[uri, text]], "formats"?,
//!   "tests": [{ "description", "data" }] }`, the schema named `""` and
//!   each external one by its URI, and `formats` `true` where `format`
//!   asserts, as in the suite's cases tagged `format-assertion`; `expect` is
//!   `{ "ok": [bool] }`, whether each test is valid, or the error reading
//!   the schema, or checking a test, gives.
//! - `read/`: `input` is `{ "documents", "entry"?, "limits"?, "secret"? }`,
//!   `secret` the keyword a secret is marked by; `expect` is `{ "ok": null }`, or the error reading them gives.
//! - `check/`: `input` adds `"value"`, the text checked, and `"formats"`,
//!   `true` where `format` asserts; `expect` is `{ "ok": null }` where it
//!   meets the schema, `{ "ok": { "keyword", "document", "at", "span":
//!   [start, end] } }` where it is first off, or an error.
//! - `every/`: `input` is as `check/`'s with `"most"`, how many places are
//!   asked for; `expect` is `{ "ok": { "places": [{ "pointer", "keyword",
//!   "document", "at", "span": [start, end] }], "cut" } }`, every place the
//!   value is off in the order the walk finds them, each the JSON Pointer
//!   of the place in the value and its failure as `check/` writes one, and
//!   whether the walk stopped at a place past `most`; or an error.
//! - `format/`: `input` is `{ "format", "texts" }`, strings each held to
//!   a schema of that `format` alone, which asserts; `expect` is `{ "ok":
//!   [bool] }`, whether each is of it.
//! - `model/`: `input` is as `read/`'s; `expect` is `{ "ok": model }` or an
//!   error. A model is `{ "definitions": [{ "name", "doc", "shape" }],
//!   "entry": type }`. A type is `"any"`, `"null"`, `"boolean"`, `{
//!   "integer" | "number" | "string": format }`, `{ "enum": [constant] }`
//!   (a constant as JSON writes it, and a number as `{ "number": text }`),
//!   `{ "list" | "map" | "nullable" | "secret": type }`, `{ "tuple": [type] }`, `{
//!   "named": name }` or `{ "inline": shape }`. A shape is `{ "struct": {
//!   "fields": [{ "name", "type", "required", "doc", "default"? }], "rest": "closed" |
//!   "open" | { "typed": type } } }`, `{ "tagged": { "tag", "variants": [{
//!   "value", "doc", "fields": struct }] } }`, `{ "untagged": [type] }` or
//!   `{ "alias": type }`. A default is `{ "constant": constant }`,
//!   `"empty_list"`, `"empty_map"` or `"other"`.
//! - `compare/`: `input` is `{ "before": documents, "after": documents,
//!   "secret"? }`, `secret` the keyword both mark a secret by; `expect` is
//!   `{ "ok": [{ "at", "what", "reader", "writer" }] }`, `reader` and
//!   `writer` whether the change breaks a client that reads or writes values
//!   of that type.
//!
//! An error is `{ "error": kind, "document"?, "at"?, "keyword"?, "line"?,
//! "offset"?, "what"?, "limit"? }`, each place it names that is not empty:
//! no `document` where it is about the value checked or the document named
//! `""`, no `at` where it is about a document's own value, and no `keyword`
//! where it is about a whole schema. A text the JSON reader refuses names
//! the `line` and the byte, `offset`, it is refused at, and its `kind` is
//! the reader's own name but for its bounds; a limit passed names `what`
//! limit it is, but for the work, and the `limit` it is set to.

#[cfg(test)]
mod runner {
    use lunarlight_schema::{
        Constant, Error, Failure, Field, Kind, Limits, Model, Preset, Rest, Schema, Shape, Struct,
        Type, compare,
    };
    use lunarlight_testkit::vectors::Vector;
    use serde_json::{Map, Value as Json, json};

    #[test]
    fn every_vector_is_answered() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/schema"),
            "schema",
            |vector: Vector| {
                let answer = answered(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }

    fn answered(case: &str, input: &Json) -> Json {
        match case.split('/').next().unwrap_or_default() {
            "suite" => outcome(suite(input)),
            "read" => outcome(read(input).map(|_| Json::Null)),
            "check" => outcome(asserting(input).and_then(|schema| {
                let failure = schema.check(text(&input["value"]))?;
                Ok(failure.map_or(Json::Null, |failure| failed(&failure)))
            })),
            "every" => outcome(asserting(input).and_then(|schema| {
                let most = input["most"]
                    .as_u64()
                    .expect("how many places are asked for");
                let most = usize::try_from(most).unwrap();
                let every = schema.check_every(text(&input["value"]), most)?;
                let places: Vec<Json> = every
                    .places()
                    .iter()
                    .map(|unmet| {
                        let mut place = failed(unmet.failure());
                        place["pointer"] = json!(unmet.pointer());
                        place
                    })
                    .collect();
                Ok(json!({ "places": places, "cut": every.is_cut() }))
            })),
            "format" => format(input),
            "model" => outcome(
                read(input)
                    .and_then(|schema| schema.model())
                    .map(|model| written(&model)),
            ),
            "compare" => {
                let model = |documents: &Json| {
                    read(&json!({ "documents": documents, "secret": input["secret"] }))
                        .and_then(|schema| schema.model())
                };
                let (before, after) = (model(&input["before"]), model(&input["after"]));
                outcome(before.and_then(|before| {
                    let after = after?;
                    Ok(compare(&before, &after)
                        .into_iter()
                        .map(|change| {
                            json!({
                                "at": change.at,
                                "what": change.what.name(),
                                "reader": change.breaks_reader,
                                "writer": change.breaks_writer,
                            })
                        })
                        .collect())
                }))
            }
            other => panic!("no kind of vector `{other}`"),
        }
    }

    /// The schema `input` names, read, its `format` asserting where the
    /// input says so.
    fn asserting(input: &Json) -> Result<Schema, Error> {
        let schema = read(input)?;
        Ok(if input["formats"] == json!(true) {
            schema.asserting_formats()
        } else {
            schema
        })
    }

    /// A failure as a vector expects it.
    fn failed(failure: &Failure) -> Json {
        let span = failure.span();
        json!({
            "keyword": failure.keyword(),
            "document": failure.document(),
            "at": failure.at(),
            "span": [span.start, span.end],
        })
    }

    /// The text a vector holds as a string.
    fn text(value: &Json) -> &str {
        value.as_str().expect("JSON text is written as a string")
    }

    /// The schema `input` names, read.
    fn read(input: &Json) -> Result<Schema, Error> {
        let documents: Vec<(&str, &str)> = input["documents"]
            .as_array()
            .expect("documents")
            .iter()
            .map(|pair| (text(&pair[0]), text(&pair[1])))
            .collect();
        let entry = input["entry"]
            .as_str()
            .unwrap_or_else(|| documents.first().map_or("", |(name, _)| *name));
        let limits = limits(&input["limits"]);
        match input["secret"].as_str() {
            Some(secret) => Schema::read_marking(entry, &documents, limits, secret),
            None => Schema::read_all(entry, &documents, limits),
        }
    }

    /// The defaults, with what `given` sets set.
    fn limits(given: &Json) -> Limits {
        let mut limits = Limits::new();
        let Some(given) = given.as_object() else {
            return limits;
        };
        for (key, value) in given {
            let number = value.as_u64().expect("a limit is a whole number");
            let size = usize::try_from(number).unwrap();
            limits = match key.as_str() {
                "bytes" => limits.bytes(size),
                "depth" => limits.depth(size),
                "documents" => limits.documents(size),
                "schemas" => limits.schemas(size),
                "pattern" => limits.pattern(size),
                "nesting" => limits.nesting(size),
                "work" => limits.work(number),
                other => panic!("no limit `{other}`"),
            };
        }
        limits
    }

    /// `{"ok": answer}`, or the error.
    fn outcome(answer: Result<Json, Error>) -> Json {
        answer.map_or_else(|error| refused(&error), |answer| json!({ "ok": answer }))
    }

    /// An error as a vector expects it.
    fn refused(error: &Error) -> Json {
        let mut written = Map::new();
        written.insert("error".to_owned(), json!(error.kind()));
        let places = [
            ("document", error.document()),
            ("at", Some(error.at())),
            ("keyword", error.keyword()),
        ];
        for (key, place) in places {
            if let Some(place) = place.filter(|place| !place.is_empty()) {
                written.insert(key.to_owned(), json!(place));
            }
        }
        if let (Some(line), Some(offset)) = (error.line(), error.offset()) {
            written.insert("line".to_owned(), json!(line));
            written.insert("offset".to_owned(), json!(offset));
        }
        match error.reason() {
            Kind::TooLarge { what, limit } | Kind::TooDeep { what, limit } => {
                written.insert("what".to_owned(), json!(what.name()));
                written.insert("limit".to_owned(), json!(limit));
            }
            Kind::TooMuch { limit } => {
                written.insert("limit".to_owned(), json!(limit));
            }
            _ => {}
        }
        Json::Object(written)
    }

    /// Whether each text is of the format, held to a schema of it alone.
    fn format(input: &Json) -> Json {
        let written = json!({ "format": input["format"] }).to_string();
        let schema = Schema::read(&written).unwrap().asserting_formats();
        let valid: Vec<bool> = input["texts"]
            .as_array()
            .expect("texts")
            .iter()
            .map(|each| {
                let value = Json::String(text(each).to_owned()).to_string();
                schema.check(&value).unwrap().is_none()
            })
            .collect();
        json!({ "ok": valid })
    }

    /// A case of the suite, answered: whether each test is valid, or the
    /// first refusal.
    fn suite(case: &Json) -> Result<Json, Error> {
        let mut documents = vec![("", text(&case["schema"]))];
        if let Some(external) = case["external"].as_array() {
            documents.extend(external.iter().map(|pair| (text(&pair[0]), text(&pair[1]))));
        }
        let schema = Schema::read_all("", &documents, Limits::new())?;
        let schema = if case["formats"] == json!(true) {
            schema.asserting_formats()
        } else {
            schema
        };
        let valid = case["tests"]
            .as_array()
            .expect("tests")
            .iter()
            .map(|test| Ok(json!(schema.check(text(&test["data"]))?.is_none())))
            .collect::<Result<Vec<Json>, Error>>()?;
        Ok(json!(valid))
    }

    /// A model as a vector writes it.
    fn written(model: &Model) -> Json {
        json!({
            "definitions": model.definitions().iter().map(|definition| json!({
                "name": definition.name,
                "doc": definition.doc,
                "shape": shape(&definition.shape),
            })).collect::<Vec<_>>(),
            "entry": ty(model.entry()),
        })
    }

    fn ty(given: &Type) -> Json {
        match given {
            Type::Any => json!("any"),
            Type::Null => json!("null"),
            Type::Boolean => json!("boolean"),
            Type::Integer(format) => json!({ "integer": format }),
            Type::Number(format) => json!({ "number": format }),
            Type::String(format) => json!({ "string": format }),
            Type::Enum(values) => {
                json!({ "enum": values.iter().map(constant).collect::<Vec<_>>() })
            }
            Type::List(item) => json!({ "list": ty(item) }),
            Type::Tuple(items) => json!({ "tuple": items.iter().map(ty).collect::<Vec<_>>() }),
            Type::Map(value) => json!({ "map": ty(value) }),
            Type::Nullable(inner) => json!({ "nullable": ty(inner) }),
            Type::Secret(inner) => json!({ "secret": ty(inner) }),
            Type::Named(name) => json!({ "named": name }),
            Type::Inline(inner) => json!({ "inline": shape(inner) }),
            other => panic!("no vector writes the type {other:?}"),
        }
    }

    fn constant(value: &Constant) -> Json {
        match value {
            Constant::Null => Json::Null,
            Constant::Bool(one) => json!(one),
            Constant::Number(written) => json!({ "number": written }),
            Constant::String(text) => json!(text),
            other => panic!("no vector writes the constant {other:?}"),
        }
    }

    fn shape(shape: &Shape) -> Json {
        match shape {
            Shape::Struct(fields) => json!({ "struct": structure(fields) }),
            Shape::Tagged(tagged) => json!({ "tagged": {
                "tag": tagged.tag,
                "variants": tagged.variants.iter().map(|variant| json!({
                    "value": variant.value,
                    "doc": variant.doc,
                    "fields": structure(&variant.fields),
                })).collect::<Vec<_>>(),
            } }),
            Shape::Untagged(options) => {
                json!({ "untagged": options.iter().map(ty).collect::<Vec<_>>() })
            }
            Shape::Alias(alias) => json!({ "alias": ty(alias) }),
            other => panic!("no vector writes the shape {other:?}"),
        }
    }

    fn structure(fields: &Struct) -> Json {
        json!({
            "fields": fields.fields.iter().map(field).collect::<Vec<_>>(),
            "rest": match &fields.rest {
                Rest::Closed => json!("closed"),
                Rest::Open => json!("open"),
                Rest::Typed(rest) => json!({ "typed": ty(rest) }),
                other => panic!("no vector writes the rest {other:?}"),
            },
        })
    }

    fn field(field: &Field) -> Json {
        let mut written = json!({
            "name": field.name,
            "type": ty(&field.ty),
            "required": field.required,
            "doc": field.doc,
        });
        if let Some(preset) = &field.preset {
            written["default"] = match preset {
                Preset::Constant(value) => json!({ "constant": constant(value) }),
                Preset::EmptyList => json!("empty_list"),
                Preset::EmptyMap => json!("empty_map"),
                _ => json!("other"),
            };
        }
        written
    }
}
