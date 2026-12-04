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
    use lunarlight_messageformat::{Finding, Message, MessageError, PluralRules, Span, Syntax};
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

    /// What `answer` gives for each of the texts, under the text.
    fn texts(texts: &Value, answer: impl Fn(&str) -> Value) -> Value {
        let texts = texts.as_array().unwrap().iter();
        let answers: Map<_, _> = texts
            .map(|text| text.as_str().unwrap())
            .map(|text| (text.to_owned(), answer(text)))
            .collect();
        Value::Object(answers)
    }

    fn errors(errors: &[MessageError]) -> Value {
        errors
            .iter()
            .map(|error| json!([error.kind.name(), error.span.start, error.span.end]))
            .collect()
    }

    fn parse(text: &str, syntax: Syntax) -> Value {
        Message::parse(text, syntax).map_or_else(|found| errors(&found), |_| json!(true))
    }

    fn arguments(message: &Message) -> Value {
        let arguments = message.arguments().into_iter();
        let answers: Map<_, _> = arguments
            .map(|argument| {
                let kinds: Vec<_> = argument.kinds.iter().map(|kind| kind.name()).collect();
                let Span { start, end } = argument.span;
                (argument.name, json!([kinds, start, end]))
            })
            .collect();
        Value::Object(answers)
    }

    fn findings(findings: &[Finding]) -> Value {
        findings
            .iter()
            .map(|Finding { kind, name, span }| json!([kind.name(), name, span.start, span.end]))
            .collect()
    }

    fn answer(input: &Value) -> Value {
        let syntax = match input.get("syntax").and_then(Value::as_str) {
            Some("mf1") => Syntax::One,
            _ => Syntax::Two,
        };
        let read = |text: &str| Message::parse(text, syntax).unwrap();
        let (asked, given) = input
            .as_object()
            .unwrap()
            .iter()
            .find(|(key, _)| *key != "syntax")
            .unwrap();
        match asked.as_str() {
            "parse" => texts(given, |text| parse(text, syntax)),
            "arguments" => texts(given, |text| arguments(&read(text))),
            "check" => each(given, |locale, messages| {
                let locale = locale.parse().unwrap();
                texts(messages, |text| findings(&read(text).check(&locale)))
            }),
            "compare" => each(given, |source, messages| {
                texts(messages, |text| {
                    findings(&read(text).compare(&read(source)))
                })
            }),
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
