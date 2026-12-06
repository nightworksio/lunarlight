//! Every vector under `vectors/locale/`, answered by this crate.
//!
//! What a vector's `input` and `expect` hold is in
//! `vectors/locale/README.md`, for every implementation that reads them. The
//! files are built into the test rather than read by it, because a component
//! reads no file.

#[cfg(test)]
mod runner {
    use std::str::FromStr;

    use include_dir::{Dir, File, include_dir};
    use lunarlight_locale::{
        AcceptLanguage, Range, Spelling, Tag, TagError, fallbacks, filter, lookup,
    };
    use serde_json::{Value, json};

    static VECTORS: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../vectors/locale");

    /// Every vector under `directory`.
    fn files(directory: &'static Dir) -> Vec<&'static File<'static>> {
        let mut found: Vec<_> = directory.dirs().flat_map(files).collect();
        found.extend(
            directory
                .files()
                .filter(|file| file.path().extension().is_some_and(|kind| kind == "json")),
        );
        found
    }

    fn texts(value: &Value) -> Vec<&str> {
        value
            .as_array()
            .unwrap()
            .iter()
            .map(|text| text.as_str().unwrap())
            .collect()
    }

    fn parse(text: &str) -> Result<Value, TagError> {
        let tag: Tag = text.parse()?;
        assert_eq!(tag.to_string().parse(), Ok(tag.clone()));
        let variants: Vec<_> = tag.variants().collect();
        let mut parts = json!({
            "tag": tag.as_str(),
            "language": tag.language(),
            "extlang": tag.extlang(),
            "script": tag.script(),
            "region": tag.region(),
            "variants": (!variants.is_empty()).then_some(variants),
            "extensions": tag.extensions(),
            "private_use": tag.private_use(),
        });
        parts
            .as_object_mut()
            .unwrap()
            .retain(|_, part| !part.is_null());
        Ok(parts)
    }

    fn canonical(text: &str) -> Result<Value, TagError> {
        let canonical = text.parse::<Tag>()?.canonical();
        assert_eq!(canonical.canonical(), canonical);
        Ok(json!(canonical.as_str()))
    }

    fn validate(text: &str) -> Result<Value, TagError> {
        text.parse::<Tag>()?.validate()?;
        Ok(json!(true))
    }

    /// The tags or the ranges in a list such as `nl-BE, en`.
    fn listed<T: FromStr>(text: &str) -> Result<Vec<T>, T::Err> {
        text.split(", ").map(str::parse).collect()
    }

    fn tags<'a>(tags: impl IntoIterator<Item = &'a Tag>) -> Value {
        tags.into_iter().map(Tag::as_str).collect()
    }

    fn ranges(ranges: &[Range]) -> Value {
        ranges.iter().map(Range::as_str).collect()
    }

    fn accept(header: &str, available: &[Tag]) -> Value {
        let accept = AcceptLanguage::read(header);
        json!({
            "ranges": ranges(accept.ranges()),
            "refused": ranges(accept.refused()),
            "lookup": accept.lookup(available).map(Tag::as_str),
        })
    }

    /// The system named by the `spelling` beside what is asked.
    fn spelling(input: &Value) -> Spelling {
        match input["spelling"].as_str() {
            Some("posix") => Spelling::Posix,
            Some("android") => Spelling::Android,
            Some("underscored") => Spelling::Underscored,
            other => panic!("{other:?} is no spelling"),
        }
    }

    /// The tag a text spells, and how it is written back.
    fn read(spelling: Spelling, text: &str) -> Result<Value, TagError> {
        let tag = spelling.read(text)?;
        Ok(json!({ "tag": tag.as_str(), "written": spelling.write(&tag)? }))
    }

    /// The spelling of a tag, which reads as the same tag.
    fn write(spelling: Spelling, text: &str) -> Result<Value, TagError> {
        let tag: Tag = text.parse()?;
        let written = spelling.write(&tag)?;
        assert_eq!(spelling.read(&written), Ok(tag), "{written}");
        Ok(json!(written))
    }

    /// The tag, or the kind of the error it is refused with.
    fn either(tag: &Result<Tag, TagError>) -> Value {
        match tag {
            Ok(tag) => json!(tag.as_str()),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    /// The tag with what CLDR finds likely added, and taken away. Each comes
    /// back from the other.
    fn likely(text: &str) -> Result<Value, TagError> {
        let tag: Tag = text.parse()?;
        let (max, min) = (tag.maximize(), tag.minimize());
        if let (Ok(max), Ok(min)) = (&max, &min) {
            assert_eq!(min.maximize().as_ref(), Ok(max), "{text}");
            assert_eq!(max.minimize().as_ref(), Ok(min), "{text}");
        }
        Ok(json!({ "maximize": either(&max), "minimize": either(&min) }))
    }

    /// What `answer` gives for each of the texts, under the text.
    fn each(texts: &Value, answer: impl Fn(&str) -> Result<Value, TagError>) -> Value {
        self::texts(texts)
            .into_iter()
            .map(|text| {
                let answer = answer(text).unwrap_or_else(|error| json!({ "error": error.kind() }));
                (text.to_owned(), answer)
            })
            .collect()
    }

    fn answer(input: &Value) -> Value {
        let available: Vec<Tag> = input.get("available").map_or_else(Vec::new, |available| {
            texts(available)
                .into_iter()
                .map(|tag| tag.parse().unwrap())
                .collect()
        });
        let (asked, given) = input
            .as_object()
            .unwrap()
            .iter()
            .find(|(key, _)| !["available", "spelling"].contains(&key.as_str()))
            .unwrap();
        match asked.as_str() {
            "parse" => each(given, parse),
            "canonical" => each(given, canonical),
            "validate" => each(given, validate),
            "fallbacks" => each(given, |text| Ok(tags(&fallbacks(&listed(text)?)))),
            "filter" => each(given, |text| Ok(tags(filter(&listed(text)?, &available)))),
            "lookup" => each(given, |text| {
                Ok(json!(lookup(&listed(text)?, &available).map(Tag::as_str)))
            }),
            "accept" => each(given, |text| Ok(accept(text, &available))),
            "read" => each(given, |text| read(spelling(input), text)),
            "write" => each(given, |text| write(spelling(input), text)),
            "likely" => each(given, likely),
            other => panic!("{other} is nothing to ask"),
        }
    }

    #[test]
    fn every_vector_is_answered() {
        let mut failed = Vec::new();
        for file in files(&VECTORS) {
            let vector: Value = serde_json::from_slice(file.contents()).unwrap();
            let answer = json!({ "ok": answer(&vector["input"]) });
            if answer != vector["expect"] {
                failed.push(format!(
                    "{}\n  expected {}\n  answered {answer}",
                    file.path().display(),
                    vector["expect"]
                ));
            }
        }
        assert!(failed.is_empty(), "{}", failed.join("\n"));
    }
}
