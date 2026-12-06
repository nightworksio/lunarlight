//! Every vector under `vectors/redact/`, answered by this crate.
//!
//! What a vector's `input` and `expect` hold is in
//! `vectors/redact/README.md`, for every implementation that reads them. The
//! files are built into the test rather than read by it, because a component
//! reads no file. `build.rs` has cargo notice one that is added.

#[cfg(test)]
mod runner {
    use include_dir::{Dir, DirEntry, include_dir};
    use lunarlight_redact::{Keys, Redactor, Report, RuleError, Shape, Stream, TooMany};
    use lunarlight_secret::Secret;
    use lunarlight_testkit::vectors::answer_every;
    use serde_json::{Map, Value, json};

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

    fn value(redactor: &Redactor, given: &Value) -> Result<Value, TooMany> {
        let mut value = given.clone();
        let mut report = Report::default();
        redactor.value_reported(&mut value, &mut report)?;

        let mut again = (value.clone(), Report::default());
        redactor.value_reported(&mut again.0, &mut again.1)?;
        assert_eq!(again, (value.clone(), Report::default()));
        Ok(json!({ "value": value, "report": report }))
    }

    /// The value `described` stands for: one too large to write out.
    fn repeat(described: &Value) -> Value {
        let times = usize::try_from(described["times"].as_u64().unwrap()).unwrap();
        Value::Array(vec![described["value"].clone(); times])
    }

    /// `answer`, a list of equal items, described as `given` was.
    fn repeated(answer: &Value) -> Value {
        let items = answer.as_array().unwrap();
        let first = items.first().unwrap();
        assert!(items.iter().all(|item| item == first), "the items differ");
        json!({ "times": items.len(), "value": first })
    }

    /// Whether a described value is nested in lists, and not in objects.
    fn in_lists(described: &Value) -> bool {
        match described["within"].as_str().unwrap() {
            "list" => true,
            "object" => false,
            other => panic!("a value is nested within list or object, not {other}"),
        }
    }

    /// The value `described` stands for: one too deep to write out.
    fn nest(described: &Value) -> Value {
        let lists = in_lists(described);
        let levels = described["levels"].as_u64().unwrap();
        let nested = (0..levels).fold(described["value"].clone(), |inner, _| {
            if lists {
                Value::Array(vec![inner])
            } else {
                Value::Object(Map::from_iter([("a".to_owned(), inner)]))
            }
        });
        match described["under"].as_str() {
            Some(key) => Value::Object(Map::from_iter([(key.to_owned(), nested)])),
            None => nested,
        }
    }

    /// `answer`, described as `given` was.
    fn described(given: &Value, answer: &Value) -> Value {
        let lists = in_lists(given);
        let mut value = match given["under"].as_str() {
            Some(key) => {
                assert_eq!(answer.as_object().map(Map::len), Some(1));
                &answer[key]
            }
            None => answer,
        };
        let mut levels = 0_u64;
        loop {
            let inner = match value {
                Value::Array(items) if lists && items.len() == 1 => items.first(),
                Value::Object(fields) if !lists && fields.len() == 1 => fields.get("a"),
                _ => None,
            };
            let Some(inner) = inner else { break };
            value = inner;
            levels += 1;
        }
        let mut described = given.clone();
        described["levels"] = levels.into();
        described["value"] = value.clone();
        described
    }

    /// The answer to `input`, or the kind of the error it is refused with.
    fn answer(input: &Value) -> Result<Value, &'static str> {
        let too_many = |error: TooMany| error.kind();
        let redactor = redactor(&input["rules"]).map_err(|error| error.kind())?;
        Ok(if let Some(given) = input.get("value") {
            value(&redactor, given).map_err(too_many)?
        } else if let Some(given) = input.get("nested") {
            let mut answer = value(&redactor, &nest(given)).map_err(too_many)?;
            answer["nested"] = described(given, &answer["value"].take());
            answer.as_object_mut().unwrap().remove("value");
            answer
        } else if let Some(given) = input.get("repeated") {
            let mut answer = value(&redactor, &repeat(given)).map_err(too_many)?;
            answer["repeated"] = repeated(&answer["value"].take());
            answer.as_object_mut().unwrap().remove("value");
            answer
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
        answer_every(files(&VECTORS), |text| {
            let mut vector = vector(text);
            let answer = match answer(&vector["input"]) {
                Ok(answer) => json!({ "ok": answer }),
                Err(kind) => json!({ "error": kind }),
            };
            (vector["expect"].take(), answer)
        })
        .unwrap();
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
