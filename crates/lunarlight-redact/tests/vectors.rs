//! Every vector under `vectors/redact/`, answered by this crate.
//!
//! What a vector's `input` and `expect` hold is in
//! `vectors/redact/README.md`, for every implementation that reads them. The
//! directory is read when the test runs, so a vector added since the last
//! build is answered with the others.

#[cfg(test)]
mod runner {
    use std::num::NonZeroUsize;

    use jiff::{SignedDuration, Timestamp};
    use lunarlight_redact::{
        Alike, Builder, Gate, Keys, Learned, Redactor, Report, RuleError, Shape, Stream, TooMany,
        spellings, spellings_in_either_case,
    };
    use lunarlight_secret::{Secret, SecretText};
    use lunarlight_testkit::FakeClock;
    use lunarlight_testkit::vectors::answer_every;
    use serde_json::{Map, Value, json};

    /// Every vector under `vectors/redact/`, as its case and its text,
    /// read when the test runs.
    fn vectors() -> Vec<(String, String)> {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/redact");
        lunarlight_testkit::vectors::read(directory).unwrap()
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
        builder(rules)?.build()
    }

    fn builder(rules: &Value) -> Result<Builder, RuleError> {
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
        Ok(builder)
    }

    fn exposed(secrets: &[Secret<String>]) -> Vec<String> {
        secrets
            .iter()
            .map(|secret| secret.expose().clone())
            .collect()
    }

    /// Every spelling of a value, as it is and in either case.
    fn spelled(value: &str) -> Value {
        let secret = Secret::new(value);
        json!({
            "spellings": exposed(&spellings(&secret)),
            "either_case": exposed(&spellings_in_either_case(&secret)),
        })
    }

    /// What a gate of the secrets `input` gives answers.
    fn gated(input: &Value) -> Result<Value, &'static str> {
        let secrets: Vec<Secret<String>> =
            texts(&input["gate"]).into_iter().map(Secret::new).collect();
        let gate = Gate::new(&secrets).map_err(|error| error.kind())?;
        let checked = if let Some(text) = input["finds"].as_str() {
            return Ok(Value::Bool(gate.finds(text.as_bytes())));
        } else if let Some(text) = input["checked"].as_str() {
            gate.check(text)
        } else {
            let redactor = redactor(&input["rules"]).map_err(|error| error.kind())?;
            gate.redacted(&redactor, input["redacted"].as_str().unwrap())
        };
        let checked = checked.map_err(|leak| leak.kind())?;
        Ok(json!({ "text": checked.as_str() }))
    }

    /// The first difference of two values, as `given` compares them.
    fn compared(given: &Value) -> Value {
        let alike = match given.get("fresh") {
            None => Alike::default(),
            Some(fresh) => {
                let mut alike = Alike::exact();
                if fresh["uuids"].as_bool().unwrap_or(true) {
                    alike = alike.uuids();
                }
                if fresh["moments"].as_bool().unwrap_or(true) {
                    alike = alike.moments();
                }
                let lengths = fresh.get("hex").map_or_else(
                    || vec![32],
                    |hex| {
                        hex.as_array()
                            .unwrap()
                            .iter()
                            .map(|digits| digits.as_u64().unwrap())
                            .collect()
                    },
                );
                for digits in lengths {
                    alike = alike.hex(usize::try_from(digits).unwrap());
                }
                alike
            }
        };
        let difference = alike.difference(&given["held"], &given["taken"]);
        json!({ "difference": difference.map(|difference| difference.pointers().to_vec()) })
    }

    fn instant(text: &Value) -> Timestamp {
        text.as_str().unwrap().parse().unwrap()
    }

    fn seconds(given: &Value) -> SignedDuration {
        SignedDuration::from_secs(given.as_i64().unwrap())
    }

    /// The answer of each step to values learned as `input` says.
    fn learning(input: &Value) -> Result<Value, &'static str> {
        let given = &input["learned"];
        let shortest = usize::try_from(given["shortest"].as_u64().unwrap()).unwrap();
        let rules = builder(&input["rules"]).map_err(|error| error.kind())?;
        let mut learned = Learned::new(rules, NonZeroUsize::new(shortest).unwrap());
        let clock = given.get("timed").map(|now| FakeClock::at(instant(now)));
        if let Some(clock) = &clock {
            learned = learned.timed(clock.clone());
        }
        if let Some(many) = given.get("many") {
            let many = usize::try_from(many.as_u64().unwrap()).unwrap();
            learned = learned.crowded_past(NonZeroUsize::new(many).unwrap());
        }
        if let Some(margin) = given.get("margin") {
            learned = learned.margin(seconds(margin));
        }
        if let Some(retained) = given.get("retained") {
            learned = learned.retained(seconds(retained));
        }
        if given["spelled"].as_bool() == Some(true) {
            learned = learned.spelled();
        }
        let mut answers = Vec::new();
        for step in input["steps"].as_array().unwrap() {
            let (what, given) = step.as_object().unwrap().iter().next().unwrap();
            answers.push(match what.as_str() {
                "keep" => {
                    learned.keep(&known(given));
                    Value::Null
                }
                "keep_until" => {
                    learned.keep_until(&known(given), instant(&given["expires"]));
                    Value::Null
                }
                "sent" => {
                    let text = given.as_array().unwrap().iter().fold(
                        SecretText::default(),
                        |text, piece| match piece.get("plain") {
                            Some(plain) => text.then(plain.as_str().unwrap()),
                            None => text.then_secret(known(&piece["secret"])),
                        },
                    );
                    learned.sent(&text);
                    Value::Null
                }
                "at" => {
                    clock.as_ref().unwrap().set(instant(given));
                    Value::Null
                }
                "crowded" => json!(learned.crowded()),
                "text" => {
                    let redactor = learned.redactor().map_err(|error| error.kind())?;
                    let mut report = Report::default();
                    let text = redactor.text_reported(given.as_str().unwrap(), &mut report);
                    json!({ "text": text, "report": report })
                }
                other => panic!("{other} is no step"),
            });
        }
        Ok(Value::Array(answers))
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
            levels = levels.saturating_add(1);
        }
        let mut described = given.clone();
        described["levels"] = levels.into();
        described["value"] = value.clone();
        described
    }

    /// The answer to `input`, or the kind of the error it is refused with.
    fn answer(input: &Value) -> Result<Value, &'static str> {
        if let Some(value) = input["spell"].as_str() {
            return Ok(spelled(value));
        } else if input.get("gate").is_some() {
            return gated(input);
        } else if let Some(given) = input.get("alike") {
            return Ok(compared(given));
        } else if input.get("learned").is_some() {
            return learning(input);
        }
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
        answer_every(vectors(), |text| {
            let mut vector = vector(&text);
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
        let ordinary: usize = vectors()
            .into_iter()
            .map(|(_, text)| texts(&vector(&text)["input"]["lines"]).len())
            .sum();
        assert!(ordinary >= 200, "{ordinary}");
    }
}
