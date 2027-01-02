//! The shared vectors of `vectors/catalog/`, run through this crate.
//!
//! The shape of each case's `input` and `expect` is written in
//! `vectors/catalog/README.md`.

#[cfg(test)]
mod runner {
    use std::time::Duration;

    use lunarlight_catalog::{
        Catalog, Catalogs, Error, Finding, Limits, State, Translated, agreed, check,
        check_translation, dropped, source_of,
    };
    use lunarlight_said::{Argument, ByteSize, Lasting, Said, Whole};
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

    fn within(limits: &Json) -> Limits {
        let most = |name: &str| {
            limits[name]
                .as_u64()
                .map(|most| usize::try_from(most).unwrap())
        };
        let mut within = Limits::new();
        if let Some(bytes) = most("bytes") {
            within = within.bytes(bytes);
        }
        if let Some(messages) = most("messages") {
            within = within.messages(messages);
        }
        within
    }

    fn read(files: &Json) -> Result<Catalog, Error> {
        read_within(files, Limits::new())
    }

    fn read_within(files: &Json, limits: Limits) -> Result<Catalog, Error> {
        let files = files.as_object().unwrap();
        let files = files
            .iter()
            .map(|(name, text)| (name.as_str(), text.as_str().unwrap()));
        Catalog::read(files, limits)
    }

    fn listed(found: &[Finding]) -> Json {
        let found: Vec<Json> = found
            .iter()
            .map(|one| json!({ "kind": one.kind().name(), "file": one.file(), "id": one.id() }))
            .collect();
        json!({ "ok": found })
    }

    fn checked(input: &Json) -> Json {
        match read_within(&input["files"], within(&input["limits"])) {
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

    fn forgotten(input: &Json) -> Json {
        let version = |name: &str| read(&input[name]).unwrap();
        listed(&dropped(&version("before"), &version("now")))
    }

    /// What `said` of a case says, a message within it read the same way.
    fn said(said: &Json) -> Said<'static> {
        let mut read = Said::new(said["id"].as_str().unwrap().to_owned().leak());
        for (marking, private) in [("public", false), ("private", true)] {
            for (name, value) in said[marking].as_object().into_iter().flatten() {
                let name: &'static str = name.clone().leak();
                let value = if let Some(text) = value["text"].as_str() {
                    Argument::from(text.to_owned())
                } else if let Some(whole) = value["whole"].as_u64() {
                    Argument::from(Whole::from(whole))
                } else {
                    Argument::from(self::said(&value["said"]))
                };
                read = if private {
                    read.private(name, value)
                } else {
                    read.public(name, value)
                };
            }
        }
        read
    }

    fn rendered(input: &Json) -> Json {
        let asked = |name: &str| input[name].as_bool().unwrap_or(false);
        let mut catalogs = Catalogs::new();
        if asked("drafts") {
            catalogs = catalogs.drafts();
        }
        for files in input["catalogs"].as_array().unwrap() {
            catalogs = catalogs.with(&read(files).unwrap()).unwrap();
        }
        let mut told = said(&input["said"]);
        if asked("shown") {
            told = told.shown();
        }
        let language = input["language"].as_str().unwrap().parse().unwrap();
        let rendered = catalogs.render(&told, &language);
        let rendered =
            rendered.map(|one| json!({ "text": one.text(), "language": one.language().as_str() }));
        json!({ "ok": rendered })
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
        let mut answer = json!({
            "error": error.kind(),
            "file": error.file(),
        });
        if !error.path().is_empty() {
            answer["path"] = json!(error.path().join("."));
        }
        if let Some(line) = error.line() {
            answer["line"] = json!(line);
        }
        answer
    }

    fn answer(case: &str, input: &Json) -> Json {
        if case.starts_with("check/") {
            checked(input)
        } else if case.starts_with("dropped/") {
            forgotten(input)
        } else if case.starts_with("render/") {
            rendered(input)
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
