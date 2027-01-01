//! The shared vectors of `vectors/catalog/`, run through this crate.
//!
//! # The shape
//!
//! - `check/…`: `input` is `{ "files" }`, each file of a catalog by its
//!   name, its text whole. `expect` is `{ "ok": [{ "kind", "file", "id" },
//!   …] }`, everything the check finds, in its order; or `{ "error",
//!   "file", "line" }` where a file is not read, `line` left out where the
//!   refusal is about the whole file.
//! - `lasting/…`: `input` is `{ "seconds", "nanoseconds", "language" }`, a
//!   length of time, `nanoseconds` left out where there are none, or `{
//!   "bytes", "language" }`, a size. Each is the one argument of a message
//!   that says it alone, in English, Dutch and French. `expect` is `{ "ok":
//!   { "text", "language" } }`, what it is in that language and which
//!   language that is.
//! - `agreed/…`: `input` is `{ "catalogs" }`, a list of the files of each
//!   catalog as `check/…` has them. `expect` is `{ "ok": [{ "kind", "file",
//!   "id" }, …] }`, everything `agreed` finds of them together, in its order.
//! - `translation/…`: `input` is `{ "english", "language", "message",
//!   "state", "source" }`: the text of an `en.toml` of one message, and that
//!   message as it is put into the language; `source` is left out where it
//!   was made from that English. `expect` is `{ "ok": [{ "kind", "file",
//!   "id", "what" }, …] }`, everything the check of the one translation
//!   finds, in its order, each with its sentence.
//! - `source/…`: `input` is `{ "message" }`. `expect` is `{ "ok": <text> }`,
//!   what a translation of it names it by.

#[cfg(test)]
mod runner {
    use std::time::Duration;

    use lunarlight_catalog::{Catalog, Catalogs, Error, Finding, Limits, agreed, check, source_of};
    use lunarlight_catalog::{State, Translated, check_translation};
    use lunarlight_said::{Argument, ByteSize, Lasting, Said};
    use lunarlight_testkit::vectors::Vector;
    use serde_json::{Value as Json, json};

    /// A catalog of one message that says its argument alone, of `kind`.
    fn alone(kind: &str) -> Catalog {
        let english = format!(
            "[a]\nnote = \"n\"\nmessage = '{{$x}}'\n\
             arguments.x = {{ kind = \"{kind}\", shown = \"public\" }}\n"
        );
        let source = source_of("{$x}");
        let other =
            format!("[a]\nmessage = '{{$x}}'\nstate = \"reviewed\"\nsource = \"{source}\"\n");
        let files = [
            ("catalog.toml", "prefix = \"acme\""),
            ("en.toml", english.as_str()),
            ("nl.toml", other.as_str()),
            ("fr.toml", other.as_str()),
        ];
        Catalog::read(files, Limits::new()).unwrap()
    }

    fn lasting(input: &Json) -> Json {
        let (kind, value) = if let Some(bytes) = input["bytes"].as_u64() {
            ("bytes", Argument::from(ByteSize::of(bytes)))
        } else {
            let seconds = input["seconds"].as_u64().unwrap();
            let nanoseconds = input["nanoseconds"].as_u64().unwrap_or(0);
            let time = Duration::new(seconds, u32::try_from(nanoseconds).unwrap());
            ("lasting", Argument::from(Lasting::of(time)))
        };
        let catalogs = Catalogs::new().with(&alone(kind)).unwrap();
        let language = input["language"].as_str().unwrap().parse().unwrap();
        let said = Said::new("acme.a").public("x", value);
        let rendered = catalogs.render(&said, &language).unwrap();
        json!({ "ok": { "text": rendered.text(), "language": rendered.language().as_str() } })
    }

    fn read(files: &Json) -> Result<Catalog, Error> {
        let files = files.as_object().unwrap();
        let files = files
            .iter()
            .map(|(name, text)| (name.as_str(), text.as_str().unwrap()));
        Catalog::read(files, Limits::new())
    }

    fn listed(found: &[Finding]) -> Json {
        let found: Vec<Json> = found
            .iter()
            .map(|one| json!({ "kind": one.kind().name(), "file": one.file(), "id": one.id() }))
            .collect();
        json!({ "ok": found })
    }

    fn checked(input: &Json) -> Json {
        match read(&input["files"]) {
            Ok(catalog) => listed(&check(&catalog)),
            Err(error) => refused(&error),
        }
    }

    fn together(input: &Json) -> Json {
        let catalogs: Vec<Catalog> = input["catalogs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|files| read(files).unwrap())
            .collect();
        let catalogs: Vec<&Catalog> = catalogs.iter().collect();
        listed(&agreed(&catalogs))
    }

    fn translation(input: &Json) -> Json {
        let text = |name: &str| input[name].as_str();
        let files = [
            ("catalog.toml", "prefix = \"acme\""),
            ("en.toml", text("english").unwrap()),
        ];
        let catalog = Catalog::read(files, Limits::new()).unwrap();
        let entry = &catalog.messages()[0];
        let state = State::named(text("state").unwrap()).unwrap();
        let mut written = Translated::of(entry, text("message").unwrap(), state);
        if let Some(source) = text("source") {
            written = written.made_from(source);
        }
        let language = text("language").unwrap().parse().unwrap();
        let found: Vec<Json> = check_translation(entry, &language, &written)
            .iter()
            .map(|one| {
                json!({
                    "kind": one.kind().name(),
                    "file": one.file(),
                    "id": one.id(),
                    "what": one.what(),
                })
            })
            .collect();
        json!({ "ok": found })
    }

    fn refused(error: &Error) -> Json {
        let mut answer = json!({ "error": error.kind(), "file": error.file() });
        if let Some(line) = error.line() {
            answer["line"] = json!(line);
        }
        answer
    }

    fn answer(case: &str, input: &Json) -> Json {
        if case.starts_with("check/") {
            checked(input)
        } else if case.starts_with("translation/") {
            translation(input)
        } else if case.starts_with("lasting/") {
            lasting(input)
        } else if case.starts_with("agreed/") {
            together(input)
        } else if case.starts_with("source/") {
            json!({ "ok": source_of(input["message"].as_str().unwrap()) })
        } else {
            panic!("{case}: no such kind of case")
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/catalog"),
            "catalog",
            |vector: Vector| {
                let answer = answer(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
