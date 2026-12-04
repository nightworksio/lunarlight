//! Every vector under `vectors/messageformat/`, answered by this crate.
//!
//! What a vector's `input` and `expect` hold is in
//! `vectors/messageformat/README.md`, for every implementation that reads
//! them. The files are built into the test rather than read by it, because a
//! component reads no file.

#[cfg(test)]
mod runner {
    use include_dir::{Dir, File, include_dir};
    use lunarlight_locale::Tag;
    use lunarlight_messageformat::PluralRules;
    use serde_json::{Map, Value, json};

    static VECTORS: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../vectors/messageformat");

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

    /// What `answer` gives for each entry of an object, under its name.
    fn each(asked: &Value, answer: impl Fn(&str, &Value) -> Value) -> Value {
        let answers = asked.as_object().unwrap().iter();
        let answers: Map<_, _> = answers
            .map(|(name, asked)| (name.clone(), answer(name, asked)))
            .collect();
        Value::Object(answers)
    }

    fn plural(asked: &Value, rules: fn(&Tag) -> PluralRules) -> Value {
        each(asked, |locale, numbers| {
            let rules = rules(&locale.parse().unwrap());
            let numbers = numbers.as_array().unwrap().iter();
            let answers: Map<_, _> = numbers
                .map(|number| {
                    let number = number.as_str().unwrap();
                    let category = rules.category(&number.parse().unwrap());
                    (number.to_owned(), json!(category.name()))
                })
                .collect();
            Value::Object(answers)
        })
    }

    fn answer(input: &Value) -> Value {
        let (asked, given) = input.as_object().unwrap().iter().next().unwrap();
        match asked.as_str() {
            "cardinal" => plural(given, PluralRules::cardinal),
            "ordinal" => plural(given, PluralRules::ordinal),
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
