//! Every vector under `vectors/redact/`, answered by this crate.
//!
//! What a vector's `input` and `expect` hold is in
//! `vectors/redact/README.md`, for every implementation that reads them. The
//! directory is read when the test runs, so a vector added since the last
//! build is answered with the others.

#[cfg(test)]
mod runner {
    use std::num::NonZeroUsize;
    use std::time::Duration;

    use jiff::Timestamp;
    use lunarlight_redact::reference::is_reference;
    use lunarlight_redact::{
        Alike, Builder, Checksum, Gate, Keys, Learned, MarkerKey, Redactor, Report, RuleError,
        Shape, Stream, TooMany, spellings, spellings_in_either_case,
    };
    use lunarlight_secret::{Secret, SecretText};
    use lunarlight_testkit::vectors::{Vector, described, without_seams};
    use lunarlight_testkit::{StoppedClock, exposed};
    use serde_json::{Map, Value, json};

    /// Where the vectors of `redact` are.
    const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/redact");

    fn keys(given: &Value) -> Keys {
        described::texts(&given["sets"])
            .unwrap()
            .into_iter()
            .fold(Keys::none(), |keys, set| {
                keys.and(match set {
                    "credentials" => Keys::credentials(),
                    "private_content" => Keys::private_content(),
                    "settings" => Keys::settings(),
                    other => panic!("{other} is no set of keys"),
                })
            })
            .named(&described::texts(&given["named"]).unwrap())
            .holding(&described::texts(&given["holding"]).unwrap())
            .ending(&described::texts(&given["ending"]).unwrap())
    }

    fn shape(given: &Value) -> Result<Shape, RuleError> {
        if let Some(prefix) = given["after"].as_str() {
            return Shape::segment_after(given["name"].as_str().unwrap(), prefix);
        }
        let shape = Shape::new(
            given["name"].as_str().unwrap(),
            given["pattern"].as_str().unwrap(),
        )?;
        let proofs = match &given["proof"] {
            Value::Array(proofs) => proofs.iter().map(|proof| proof.as_str().unwrap()).collect(),
            proof => Vec::from_iter(proof.as_str()),
        };
        let shape = proofs.into_iter().try_fold(shape, Shape::proven_by)?;
        Ok(match given["checksum"].as_str() {
            Some(name) => shape.checked_by(Checksum::named(name).unwrap()),
            None => shape,
        })
    }

    fn known(given: &Value) -> Secret<String> {
        let value = given["value"].as_str().unwrap();
        Secret::named_if(given["name"].as_str(), value)
    }

    /// The secret `given` names, carrying when it expires where it says.
    fn carried(given: &Value) -> Secret<String> {
        let secret = known(given);
        match given.get("expires") {
            Some(expires) => secret.with_expires(instant(expires)),
            None => secret,
        }
    }

    /// The redactor `rules` make, handing the values they hand.
    fn redactor(rules: &Value) -> Result<Redactor, RuleError> {
        let redactor = builder(rules)?.build()?;
        match rules.get("handed") {
            Some(handed) => {
                let handed: Vec<Secret<String>> = described::texts(handed)
                    .unwrap()
                    .into_iter()
                    .map(Secret::new)
                    .collect();
                redactor.handing(&handed)
            }
            None => Ok(redactor),
        }
    }

    /// The values `given` lists, each replaced by the text of its own where it
    /// has one.
    fn knowing(builder: Builder, given: &Value) -> Builder {
        let (replaced, plain): (Vec<_>, Vec<_>) = given
            .as_array()
            .unwrap()
            .iter()
            .partition(|one| one.get("replacement").is_some());
        replaced.into_iter().fold(
            builder.known(plain.into_iter().map(known).collect()),
            |builder, one| builder.known_as(one["replacement"].as_str().unwrap(), vec![known(one)]),
        )
    }

    fn builder(rules: &Value) -> Result<Builder, RuleError> {
        let mut builder = Redactor::builder();
        for (rule, given) in rules.as_object().into_iter().flatten() {
            let each = || given.as_array().unwrap().iter();
            builder = match rule.as_str() {
                "marker" => builder.marker(given.as_str().unwrap()),
                "marker_key" => {
                    let key = given.as_str().unwrap().as_bytes();
                    builder.marker_key(MarkerKey::new(Secret::new(key))?)
                }
                "named_known" => builder.named_known(given.as_bool().unwrap()),
                "keys" => builder.keys(keys(given)),
                "shapes" => builder.shapes(each().map(shape).collect::<Result<_, _>>()?),
                "known" => knowing(builder, given),
                "shortest_known" => {
                    let shortest = usize::try_from(given.as_u64().unwrap()).unwrap();
                    builder.shortest_known(shortest.try_into().unwrap())
                }
                "references" => builder.references(keys(given)),
                // A redactor is handed them once it is made.
                "handed" => builder,
                other => panic!("{other} is no rule"),
            };
        }
        Ok(builder)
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
        let secrets: Vec<Secret<String>> = described::texts(&input["gate"])
            .unwrap()
            .into_iter()
            .map(Secret::new)
            .collect();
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

    /// A length of time, which is none where it is below 0: the crate takes
    /// one that has no sign.
    fn seconds(given: &Value) -> Result<Duration, &'static str> {
        Duration::try_from_secs_f64(given.as_f64().unwrap()).map_err(|_| "request")
    }

    /// The answer of each step to values learned as `input` says.
    fn learning(input: &Value) -> Result<Value, &'static str> {
        let given = &input["learned"];
        let shortest = usize::try_from(given["shortest"].as_u64().unwrap()).unwrap();
        let rules = builder(&input["rules"]).map_err(|error| error.kind())?;
        let mut learned = Learned::builder(rules, NonZeroUsize::new(shortest).unwrap());
        // A `timed` of `system` is the clock every language's values are
        // made with; the crate has no default, so it is handed here.
        let system = given["timed"].as_str() == Some("system");
        if system {
            learned = learned.timed(lunarlight_clock::SystemClock);
        }
        let clock = given
            .get("timed")
            .filter(|_| !system)
            .map(|now| StoppedClock::at(instant(now)));
        if let Some(clock) = &clock {
            learned = learned.timed(clock.clone());
        }
        if let Some(many) = given.get("many") {
            let many = usize::try_from(many.as_u64().unwrap()).unwrap();
            learned = learned.crowded_past(NonZeroUsize::new(many).unwrap());
        }
        if let Some(margin) = given.get("margin") {
            learned = learned.margin(seconds(margin)?);
        }
        if let Some(retained) = given.get("retained") {
            learned = learned.retained(seconds(retained)?);
        }
        if given["spelled"].as_bool() == Some(true) {
            learned = learned.spelled();
        }
        let learned = learned.build();
        let mut answers = Vec::new();
        for step in input["steps"].as_array().unwrap() {
            let (what, given) = step.as_object().unwrap().iter().next().unwrap();
            answers.push(match what.as_str() {
                "keep" => {
                    learned.keep(&carried(given));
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
                            Some(plain) => text.and(plain.as_str().unwrap()),
                            None => text.and_secret(carried(&piece["secret"])),
                        },
                    );
                    learned.sent(&text);
                    Value::Null
                }
                "at" => {
                    let clock = clock.as_ref().unwrap();
                    if given.is_null() {
                        // A time no timestamp holds is told as none, and read once.
                        clock.set(Timestamp::MIN);
                        assert_eq!(learned.crowded(), None);
                    } else {
                        clock.set(instant(given));
                    }
                    Value::Null
                }
                "crowded" => json!(learned.crowded()),
                "many" => json!(learned.many().get()),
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
        // A stream removes a line past its bound, 64 KiB if nothing else is said,
        // and a text has none. So one that is longer is read by a stream that holds
        // all of it, cut at a few places.
        let long = text.len() > 64 * 1024;
        let step = if long { text.len().div_ceil(16) } else { 1 };
        for at in (0..=text.len()).step_by(step) {
            let (first, second) = text.as_bytes().split_at(at);
            let pieces = [first, second].into_iter();
            let stream = if long {
                redactor.stream().longest_line(text.len())
            } else {
                redactor.stream()
            };
            assert_eq!(streamed(stream, pieces), answer, "cut at {at}");
        }
        answer
    }

    /// The text redacted, and what each marker in it stands for.
    fn taken(redactor: &Redactor, text: &str) -> Value {
        let taken = redactor.taken(text).into_iter();
        let taken: Vec<String> = taken.map(|value| value.expose().clone()).collect();
        json!({ "text": redactor.text(text), "taken": taken })
    }

    /// Each secret found in the text, by its rule and its place.
    fn scanned(redactor: &Redactor, text: &str) -> Value {
        redactor
            .scan(text)
            .iter()
            .map(|found| {
                let place = found.place();
                json!({ "rule": found.rule(), "offset": place.offset(), "line": place.line() })
            })
            .collect()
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

    /// The value `described` stands for: one too deep to write out.
    fn nest(described: &Value) -> Value {
        let lists = described::in_lists(described).unwrap();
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

    /// The answer to `input`, or the kind of the error it is refused with.
    fn answer(input: &Value) -> Result<Value, &'static str> {
        if let Some(value) = input["spell"].as_str() {
            return Ok(spelled(value));
        } else if let Some(name) = input["reference"].as_str() {
            return Ok(json!({ "is": is_reference(name) }));
        } else if input.get("left_out").is_some() {
            let redactor = redactor(&input["rules"]).map_err(|error| error.kind())?;
            return Ok(json!(redactor.left_out()));
        } else if let Some(name) = input["holds"].as_str() {
            return Ok(json!({ "is": keys(&input["keys"]).holds(name) }));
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
            answer["nested"] = described::described(given, &answer["value"].take()).unwrap();
            answer.as_object_mut().unwrap().remove("value");
            answer
        } else if let Some(given) = input.get("repeated") {
            let mut answer = value(&redactor, &repeat(given)).map_err(too_many)?;
            answer["repeated"] = described::repeated(&answer["value"].take()).unwrap();
            answer.as_object_mut().unwrap().remove("value");
            answer
        } else if let Some(given) = input["text"].as_str() {
            text(&redactor, given)
        } else if let Some(given) = input["taken"].as_str() {
            taken(&redactor, given)
        } else if let Some(given) = input["scan"].as_str() {
            scanned(&redactor, given)
        } else if input.get("pieces").is_some() {
            let stream = match input["longest_line"].as_u64() {
                Some(longest) => redactor
                    .stream()
                    .longest_line(usize::try_from(longest).unwrap()),
                None => redactor.stream(),
            };
            let pieces = described::texts(&input["pieces"]).unwrap();
            streamed(stream, pieces.into_iter().map(str::as_bytes))
        } else {
            let lines = described::texts(&input["lines"]).unwrap();
            assert!(!lines.is_empty(), "there is nothing to redact");
            lines
                .into_iter()
                .filter(|line| redactor.text(line) != *line)
                .collect()
        })
    }

    #[test]
    fn every_vector_is_answered() {
        lunarlight_testkit::vectors::answer_vectors_with(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/redact"),
            "redact",
            |_, text| Some(without_seams(&text)),
            |vector: Vector| {
                let answer = match answer(&vector.input) {
                    Ok(answer) => json!({ "ok": answer }),
                    Err(kind) => json!({ "error": kind }),
                };
                (vector.expect, answer)
            },
        )
        .unwrap();
    }

    #[test]
    fn at_least_two_hundred_ordinary_lines_are_left_alone() {
        let ordinary: usize = lunarlight_testkit::vectors::read(VECTORS)
            .unwrap()
            .into_iter()
            .map(|(_, text)| {
                let vector: Vector = serde_json::from_str(&without_seams(&text)).unwrap();
                described::texts(&vector.input["lines"]).unwrap().len()
            })
            .sum();
        assert!(ordinary >= 200, "{ordinary}");
    }
}
