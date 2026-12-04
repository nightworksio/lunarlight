//! Every vector under `vectors/redact/`, answered by this crate.
//!
//! What a vector's `input` and `expect` hold is in
//! `vectors/redact/README.md`, for every implementation that reads them. The
//! files are built into the test rather than read by it, because a component
//! reads no file. A file that is added while nothing else changes is seen at
//! the next clean build.

#[cfg(test)]
mod runner {
    use include_dir::{Dir, DirEntry, include_dir};
    use lunarlight_redact::{Keys, Redactor, Report, RuleError, Shape, Stream};
    use lunarlight_secret::Secret;
    use serde_json::{Value, json};

    static VECTORS: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../vectors/redact");

    /// Every vector under `directory`, as its path and its text.
    fn files(directory: &'static Dir) -> Vec<(String, &'static str)> {
        directory
            .entries()
            .iter()
            .flat_map(|entry| match entry {
                DirEntry::Dir(directory) => files(directory),
                DirEntry::File(file)
                    if file.path().extension().is_none_or(|kind| kind != "json") =>
                {
                    Vec::new()
                }
                DirEntry::File(file) => vec![(
                    file.path().display().to_string(),
                    file.contents_utf8().unwrap(),
                )],
            })
            .collect()
    }

    /// The vector `text` is, without its seams.
    fn vector(text: &str) -> Value {
        serde_json::from_str(&text.replace("<>", "")).unwrap()
    }

    fn texts(value: &Value) -> Vec<&str> {
        value
            .as_array()
            .into_iter()
            .flatten()
            .map(|text| text.as_str().unwrap())
            .collect()
    }

    fn keys(given: &Value) -> Keys {
        texts(&given["sets"])
            .into_iter()
            .fold(Keys::none(), |keys, set| {
                keys.and(match set {
                    "credentials" => Keys::credentials(),
                    "private_content" => Keys::private_content(),
                    "settings" => Keys::settings(),
                    other => panic!("{other} is no set of keys"),
                })
            })
            .named(&texts(&given["named"]))
            .holding(&texts(&given["holding"]))
            .ending(&texts(&given["ending"]))
    }

    fn shape(given: &Value) -> Result<Shape, RuleError> {
        let shape = Shape::new(
            given["name"].as_str().unwrap(),
            given["pattern"].as_str().unwrap(),
        )?;
        match given["proof"].as_str() {
            Some(proof) => shape.proven_by(proof),
            None => Ok(shape),
        }
    }

    fn known(given: &Value) -> Secret<String> {
        let value = given["value"].as_str().unwrap();
        match given["name"].as_str() {
            Some(name) => Secret::named(name, value),
            None => Secret::new(value),
        }
    }

    fn redactor(rules: &Value) -> Result<Redactor, RuleError> {
        let mut builder = Redactor::builder();
        for (rule, given) in rules.as_object().into_iter().flatten() {
            let each = || given.as_array().unwrap().iter();
            builder = match rule.as_str() {
                "marker" => builder.marker(given.as_str().unwrap()),
                "keys" => builder.keys(keys(given)),
                "shapes" => builder.shapes(each().map(shape).collect::<Result<_, _>>()?),
                "known" => builder.known(each().map(known).collect()),
                other => panic!("{other} is no rule"),
            };
        }
        builder.build()
    }

    fn streamed<'p>(mut stream: Stream, pieces: impl Iterator<Item = &'p [u8]>) -> Value {
        let mut out = Vec::new();
        for piece in pieces {
            out.extend(stream.push(piece));
        }
        out.extend(stream.finish());
        json!({ "text": String::from_utf8(out).unwrap(), "report": stream.report() })
    }

    fn text(redactor: &Redactor, text: &str) -> Value {
        let mut report = Report::default();
        let once = redactor.text_reported(text, &mut report);
        let mut again = Report::default();
        assert_eq!(redactor.text_reported(&once, &mut again), once);
        assert!(again.is_empty());

        let answer = json!({ "text": once, "report": report });
        for at in 0..=text.len() {
            let (first, second) = text.as_bytes().split_at(at);
            let pieces = [first, second].into_iter();
            assert_eq!(streamed(redactor.stream(), pieces), answer, "cut at {at}");
        }
        answer
    }

    fn value(redactor: &Redactor, given: &Value) -> Value {
        let mut value = given.clone();
        let mut report = Report::default();
        redactor.value_reported(&mut value, &mut report);

        let mut again = (value.clone(), Report::default());
        redactor.value_reported(&mut again.0, &mut again.1);
        assert_eq!(again, (value.clone(), Report::default()));
        json!({ "value": value, "report": report })
    }

    fn answer(input: &Value) -> Result<Value, RuleError> {
        let redactor = redactor(&input["rules"])?;
        Ok(if let Some(given) = input.get("value") {
            value(&redactor, given)
        } else if let Some(given) = input["text"].as_str() {
            text(&redactor, given)
        } else if input.get("pieces").is_some() {
            let stream = match input["longest_line"].as_u64() {
                Some(longest) => redactor
                    .stream()
                    .longest_line(usize::try_from(longest).unwrap()),
                None => redactor.stream(),
            };
            let pieces = texts(&input["pieces"]);
            streamed(stream, pieces.into_iter().map(str::as_bytes))
        } else {
            let lines = texts(&input["lines"]);
            assert!(!lines.is_empty(), "there is nothing to redact");
            lines
                .into_iter()
                .filter(|line| redactor.text(line) != *line)
                .collect()
        })
    }

    #[test]
    fn every_vector_is_answered() {
        let mut failed = Vec::new();
        for (path, text) in files(&VECTORS) {
            let vector = vector(text);
            let answer = match answer(&vector["input"]) {
                Ok(answer) => json!({ "ok": answer }),
                Err(error) => json!({ "error": error.kind() }),
            };
            if answer != vector["expect"] {
                failed.push(format!(
                    "{path}\n  expected {}\n  answered {answer}",
                    vector["expect"]
                ));
            }
        }
        assert!(failed.is_empty(), "{}", failed.join("\n"));
    }

    #[test]
    fn at_least_two_hundred_ordinary_lines_are_left_alone() {
        let ordinary: usize = files(&VECTORS)
            .into_iter()
            .map(|(_, text)| texts(&vector(text)["input"]["lines"]).len())
            .sum();
        assert!(ordinary >= 200, "{ordinary}");
    }
}
