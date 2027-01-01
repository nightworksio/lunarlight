//! `vectors/redact/`, through the surface's `redact` module.
//!
//! A value the vectors write as text where a binding holds a secret, a
//! value the rules know, one a gate looks for or one the values learned
//! keep or were sent, is lent as a secret handle, and the request names
//! its place, as a binding hands it over.

#![cfg(feature = "redact")]

use crate::surface::Failure;
use crate::surface::redact::{
    Alike, Gate, Learned, Redactor, Stream, Told, holds, is_reference, spellings,
};
use crate::surface::secret::Secret;
use jiff::Timestamp;
use lunarlight_clock::{Clock as _, SystemClock};
use lunarlight_testkit::vectors::{answer_every, described};
use serde::Deserialize;
use serde_json::{Value, json};

/// The directory of the vectors, read whole when the test runs.
const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/redact");

/// The vector `text` is, without its seams.
fn vector(text: &str) -> Value {
    serde_json::from_str(&text.replace("<>", "")).unwrap()
}

/// The text of each of `secrets`, in their order, as a JSON list: what the
/// vectors expect, where a binding hands each over as a handle.
fn texts(secrets: &[Secret]) -> Value {
    secrets.iter().map(|secret| utf8(secret.expose())).collect()
}

/// The text of `value`, a secret's bytes.
fn utf8(value: impl AsRef<[u8]>) -> String {
    String::from_utf8(value.as_ref().to_vec()).unwrap()
}

/// `text`, read however deep it nests.
fn deep(text: &str) -> Value {
    let mut reader = serde_json::Deserializer::from_str(text);
    reader.disable_recursion_limit();
    Value::deserialize(&mut reader).unwrap()
}

/// The rules of `input`, as the bridge reads them, none being what ships,
/// and the values they know, hand and draw with, each lent as a handle at the place
/// the rules name.
fn rules(input: &Value) -> (String, Vec<Secret>) {
    let mut rules = match &input["rules"] {
        Value::Null => json!({}),
        given => given.clone(),
    };
    let mut secrets = Vec::new();
    let mut replaced = Vec::new();
    if let Some(known) = rules.get_mut("known").and_then(Value::as_array_mut) {
        for given in std::mem::take(known) {
            let place = secrets.len();
            secrets.push(held(&given));
            match given.get("replacement") {
                Some(text) => replaced.push(json!({ "text": text, "known": [place] })),
                None => known.push(json!(place)),
            }
        }
    }
    if !replaced.is_empty() {
        rules["replaced"] = json!(replaced);
    }
    if let Some(handed) = rules.get_mut("handed").and_then(Value::as_array_mut) {
        for given in handed {
            let place = secrets.len();
            secrets.push(Secret::new(given.as_str().unwrap().as_bytes(), None));
            *given = json!(place);
        }
    }
    if let Some(key) = rules.get_mut("marker_key") {
        let place = secrets.len();
        secrets.push(Secret::new(key.as_str().unwrap().as_bytes(), None));
        *key = json!(place);
    }
    (rules.to_string(), secrets)
}

/// The handle of the secret `given` writes, `{ "value", "name" }`.
fn held(given: &Value) -> Secret {
    let value = given["value"].as_str().unwrap();
    Secret::new(value.as_bytes(), given["name"].as_str())
}

/// The secret `given` names, carrying when it expires where it says.
fn carried(given: &Value) -> Secret {
    let secret = held(given);
    match given.get("expires") {
        Some(expires) => secret.with_expires(millis(expires)),
        None => secret,
    }
}

/// `secrets`, lent to a call.
fn lent(secrets: &[Secret]) -> Vec<&Secret> {
    secrets.iter().collect()
}

/// The redactor of the rules of `input`.
fn redactor(input: &Value) -> Result<Redactor, Failure> {
    let (rules, secrets) = rules(input);
    Redactor::new(&rules, &lent(&secrets))
}

/// The milliseconds since the Unix epoch of the instant `text` writes, as
/// a host's date gives them.
fn millis(text: &Value) -> f64 {
    let at: Timestamp = text.as_str().unwrap().parse().unwrap();
    let seconds = f64::from(u32::try_from(at.as_second()).unwrap());
    seconds * 1000.0 + f64::from(at.subsec_millisecond())
}

/// What a gate of the secrets `input` gives answers.
fn gated(input: &Value) -> Result<Value, Failure> {
    let values = input["gate"].as_array().unwrap().iter();
    let secrets: Vec<Secret> = values
        .map(|value| Secret::new(value.as_str().unwrap().as_bytes(), None))
        .collect();
    let gate = Gate::new(&lent(&secrets))?;
    let checked = if let Some(text) = input["finds"].as_str() {
        return Ok(Value::Bool(gate.finds(text.as_bytes())));
    } else if let Some(text) = input["checked"].as_str() {
        gate.check(text)
    } else {
        gate.redacted(&redactor(input)?, input["redacted"].as_str().unwrap())
    }?;
    Ok(json!({ "text": checked }))
}

/// The first difference of two values, as `given` compares them.
fn compared(given: &Value) -> Result<Value, Failure> {
    let (uuids, hex, moments) = match given.get("fresh") {
        None => (true, vec![32], true),
        Some(fresh) => (
            fresh["uuids"].as_bool().unwrap_or(true),
            fresh.get("hex").map_or_else(
                || vec![32],
                |hex| {
                    hex.as_array()
                        .unwrap()
                        .iter()
                        .map(|digits| u32::try_from(digits.as_u64().unwrap()).unwrap())
                        .collect()
                },
            ),
            fresh["moments"].as_bool().unwrap_or(true),
        ),
    };
    let alike = Alike::new(uuids, &hex, moments);
    let difference = alike.difference(&given["held"].to_string(), &given["taken"].to_string())?;
    Ok(json!({ "difference": deep(&difference) }))
}

/// The host's clock, in milliseconds after the Unix epoch.
fn system_millis() -> f64 {
    SystemClock.now().as_duration().as_secs_f64() * 1000.0
}

/// The answer of each step to values learned as `input` says.
fn learning(input: &Value) -> Result<Value, Failure> {
    let given = &input["learned"];
    let shortest = u32::try_from(given["shortest"].as_u64().unwrap()).unwrap();
    let (rules, secrets) = rules(input);
    let mut learned = Learned::new(&rules, shortest, &lent(&secrets))?;
    let told = Told::new();
    if let Some(now) = given.get("timed") {
        // A `timed` of `system` is told the host's clock, as each
        // language's values are by default.
        told.set(if now.as_str() == Some("system") {
            system_millis()
        } else {
            millis(now)
        })?;
        learned = learned.told(&told)?;
    }
    if let Some(many) = given.get("many") {
        learned = learned.crowded_past(u32::try_from(many.as_u64().unwrap()).unwrap())?;
    }
    let seconds = |given: &Value| f64::from(i32::try_from(given.as_i64().unwrap()).unwrap());
    if let Some(margin) = given.get("margin") {
        learned = learned.margin(seconds(margin))?;
    }
    if let Some(retained) = given.get("retained") {
        learned = learned.retained(seconds(retained))?;
    }
    if given["spelled"].as_bool() == Some(true) {
        learned = learned.spelled()?;
    }
    let mut answers = Vec::new();
    for step in input["steps"].as_array().unwrap() {
        let (what, given) = step.as_object().unwrap().iter().next().unwrap();
        answers.push(match what.as_str() {
            "keep" => {
                learned.keep(&carried(given))?;
                Value::Null
            }
            "keep_until" => {
                learned.keep_until(&held(given), millis(&given["expires"]))?;
                Value::Null
            }
            "sent" => {
                let mut pieces = given.clone();
                let mut secrets = Vec::new();
                for piece in pieces.as_array_mut().unwrap() {
                    if let Some(secret) = piece.get_mut("secret") {
                        let place = secrets.len();
                        secrets.push(carried(secret));
                        *secret = json!(place);
                    }
                }
                learned.sent(&pieces.to_string(), &lent(&secrets))?;
                Value::Null
            }
            "at" => {
                if given.is_null() {
                    // A time no clock tells is refused, and is then none told.
                    assert_eq!(told.set(1e15).unwrap_err().kind, "request");
                    assert_eq!(learned.crowded(), None);
                } else {
                    told.set(millis(given))?;
                }
                Value::Null
            }
            "crowded" => json!(learned.crowded()),
            "many" => json!(learned.many()),
            "text" => deep(&learned.redactor()?.text(given.as_str().unwrap())),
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
    json!({ "text": String::from_utf8(out).unwrap(), "report": deep(&stream.report()) })
}

fn text(redactor: &Redactor, text: &str) -> Value {
    let answer = deep(&redactor.text(text));
    let once = answer["text"].as_str().unwrap();
    let again = deep(&redactor.text(once));
    assert_eq!(again, json!({ "text": once, "report": {} }));
    // A stream removes a line past its bound, 64 KiB if nothing else is said, and a
    // text has none. So one that is longer is read by a stream that holds all of
    // it, cut at a few places. The engine's own runner cuts every other text at each
    // byte, so here a long one is cut at some of them: what is asked is that the
    // pieces reach the engine.
    let longest = (text.len() > 64 * 1024).then_some(text.len());
    let step = match text.len() {
        0..=1024 => 1,
        length => length.div_ceil(if longest.is_some() { 4 } else { 256 }),
    };
    for at in (0..=text.len()).step_by(step) {
        let (first, second) = text.as_bytes().split_at(at);
        let pieces = [first, second].into_iter();
        assert_eq!(
            streamed(redactor.stream(longest), pieces),
            answer,
            "cut at {at}"
        );
    }
    answer
}

fn value(redactor: &Redactor, given: &str) -> Result<Value, Failure> {
    let answer = deep(&redactor.value(given)?);
    let again = deep(&redactor.value(&answer["value"].to_string())?);
    assert_eq!(again["value"], answer["value"]);
    assert_eq!(again["report"], json!({}));
    Ok(answer)
}

/// The JSON text `described` stands for: one too large to write out.
fn repeat(described: &Value) -> String {
    let times = usize::try_from(described["times"].as_u64().unwrap()).unwrap();
    let item = described["value"].to_string();
    format!("[{}]", vec![item; times].join(","))
}

/// The JSON text `described` stands for: one too deep to write out, and
/// so written out here as text, with no call per level.
fn nest(described: &Value) -> String {
    let levels = usize::try_from(described["levels"].as_u64().unwrap()).unwrap();
    let (open, close) = if described::in_lists(described).unwrap() {
        ("[", "]")
    } else {
        (r#"{"a":"#, "}")
    };
    let nested = format!(
        "{}{}{}",
        open.repeat(levels),
        described["value"],
        close.repeat(levels)
    );
    match described["under"].as_str() {
        Some(key) => format!("{{{}:{nested}}}", json!(key)),
        None => nested,
    }
}

/// The answer to `input`, or the failure it is refused with.
fn answer(input: &Value) -> Result<Value, Failure> {
    if let Some(value) = input["spell"].as_str() {
        let held = Secret::new(value.as_bytes(), None);
        return Ok(json!({
            "spellings": texts(&spellings(&held, false)?),
            "either_case": texts(&spellings(&held, true)?),
        }));
    } else if let Some(name) = input["reference"].as_str() {
        return Ok(json!({ "is": is_reference(name.as_bytes()) }));
    } else if input.get("left_out").is_some() {
        return Ok(deep(&redactor(input)?.left_out()));
    } else if let Some(name) = input["holds"].as_str() {
        return Ok(json!({ "is": holds(&input["keys"].to_string(), name)? }));
    } else if input.get("gate").is_some() {
        return gated(input);
    } else if let Some(given) = input.get("alike") {
        return compared(given);
    } else if input.get("learned").is_some() {
        return learning(input);
    }
    let redactor = redactor(input)?;
    Ok(if let Some(given) = input.get("value") {
        value(&redactor, &given.to_string())?
    } else if let Some(given) = input.get("nested") {
        let mut answer = value(&redactor, &nest(given))?;
        answer["nested"] = described::described(given, &answer["value"].take()).unwrap();
        answer.as_object_mut().unwrap().remove("value");
        answer
    } else if let Some(given) = input.get("repeated") {
        let mut answer = value(&redactor, &repeat(given))?;
        answer["repeated"] = described::repeated(&answer["value"].take()).unwrap();
        answer.as_object_mut().unwrap().remove("value");
        answer
    } else if let Some(given) = input["text"].as_str() {
        text(&redactor, given)
    } else if let Some(given) = input["taken"].as_str() {
        json!({
            "text": deep(&redactor.text(given))["text"],
            "taken": texts(&redactor.taken(given)),
        })
    } else if let Some(given) = input["scan"].as_str() {
        deep(&redactor.scan(given))
    } else if input.get("pieces").is_some() {
        let longest = input["longest_line"]
            .as_u64()
            .map(|longest| usize::try_from(longest).unwrap());
        let pieces = described::texts(&input["pieces"]).unwrap();
        streamed(
            redactor.stream(longest),
            pieces.into_iter().map(str::as_bytes),
        )
    } else {
        let lines = described::texts(&input["lines"]).unwrap();
        assert!(!lines.is_empty(), "there is nothing to redact");
        lines
            .into_iter()
            .filter(|line| deep(&redactor.text(line))["text"] != *line)
            .collect()
    })
}

#[test]
fn every_redact_vector_is_answered_through_the_bridge() {
    let ran = answer_every(
        lunarlight_testkit::vectors::read(VECTORS).unwrap(),
        |text| {
            let mut vector = vector(&text);
            let answer = match answer(&vector["input"]) {
                Ok(answer) => json!({ "ok": answer }),
                Err(failure) => json!({ "error": failure.kind }),
            };
            (vector["expect"].take(), answer)
        },
    )
    .unwrap();
    assert!(ran > 0, "vectors/redact holds no vector");
}
