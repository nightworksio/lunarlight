//! Every vector under `vectors/locale/`, answered by this crate.
//!
//! What a vector's `input` and `expect` hold is in
//! `vectors/locale/README.md`, for every implementation that reads them. The
//! files are built into the test rather than read by it, because a component
//! reads no file.

#[cfg(test)]
mod runner {
    use include_dir::{Dir, File, include_dir};
    use lunarlight_locale::{Tag, TagError};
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

    /// What `answer` gives for each of the texts, under the text.
    fn each(texts: &Value, answer: fn(&str) -> Result<Value, TagError>) -> Value {
        self::texts(texts)
            .into_iter()
            .map(|text| {
                let answer = answer(text).unwrap_or_else(|error| json!({ "error": error.kind() }));
                (text.to_owned(), answer)
            })
            .collect()
    }

    fn answer(input: &Value) -> Value {
        let (asked, given) = input.as_object().unwrap().iter().next().unwrap();
        match asked.as_str() {
            "parse" => each(given, parse),
            "canonical" => each(given, canonical),
            "validate" => each(given, validate),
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
