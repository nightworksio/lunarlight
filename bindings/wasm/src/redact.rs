//! The redactor, from rules written as JSON.
//!
//! The rules are those of `lunarlight_redact::Builder`, and anything left out
//! is what ships: the marker `[REDACTED]`, the keys of the sets `credentials`
//! and `private_content`, and the standard shapes. Forgetting a rule must not
//! be how a token is logged, here as anywhere.
//!
//! ```text
//! { "marker": "[GONE]",
//!   "keys": { "sets": ["credentials"], "named": [], "holding": [], "ending": [] },
//!   "shapes": [{ "name": "acme", "pattern": "acme_[a-z]{8}", "proof": "acme_abcdefgh" }],
//!   "known": [{ "value": "hunter2", "name": "DATABASE" }] }
//! ```

use lunarlight_redact::{Keys, MOST_DEPTH, Redactor, Report, RuleError, Shape, Stream};
use lunarlight_secret::Secret;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::failure::{Failure, read, written};

/// The rules of a redactor, as JSON gives them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rules {
    marker: Option<String>,
    keys: Option<GivenKeys>,
    shapes: Option<Vec<GivenShape>>,
    #[serde(default)]
    known: Vec<Known>,
}

/// The keys whose values are removed.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GivenKeys {
    #[serde(default)]
    sets: Vec<Set>,
    #[serde(default)]
    named: Vec<String>,
    #[serde(default)]
    holding: Vec<String>,
    #[serde(default)]
    ending: Vec<String>,
}

/// A set of keys that ships.
#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum Set {
    Credentials,
    PrivateContent,
    Settings,
}

/// A shape, with the text that proves its pattern can match.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GivenShape {
    name: String,
    pattern: String,
    proof: Option<String>,
}

/// A value this process holds, and the name it is reported under.
///
/// `Deserialize` is derived for the value, which is held as a secret as soon
/// as it is read and never written out.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Known {
    value: String,
    name: Option<String>,
}

/// The redactor `rules` describe.
///
/// # Errors
///
/// A [`Failure`] of the kind of the `RuleError`, `marker` or `pattern`, or of
/// kind `request` where `rules` is not JSON of the shape above.
pub fn redactor(rules: &str) -> Result<Redactor, Failure> {
    let rules: Rules = read(rules)?;
    let mut builder = Redactor::builder();
    if let Some(marker) = &rules.marker {
        builder = builder.marker(marker);
    }
    if let Some(sets) = &rules.keys {
        builder = builder.keys(keys(sets));
    }
    if let Some(patterns) = rules.shapes {
        let shapes = patterns.into_iter().map(shape).collect::<Result<_, _>>();
        builder = builder.shapes(shapes.map_err(failed)?);
    }
    let known = rules
        .known
        .into_iter()
        .map(|Known { value, name }| match name {
            Some(name) => Secret::named(name, value),
            None => Secret::new(value),
        });
    builder.known(known.collect()).build().map_err(failed)
}

fn keys(given: &GivenKeys) -> Keys {
    given
        .sets
        .iter()
        .fold(Keys::none(), |keys, set| {
            keys.and(match set {
                Set::Credentials => Keys::credentials(),
                Set::PrivateContent => Keys::private_content(),
                Set::Settings => Keys::settings(),
            })
        })
        .named(&words(&given.named))
        .holding(&words(&given.holding))
        .ending(&words(&given.ending))
}

fn words(words: &[String]) -> Vec<&str> {
    words.iter().map(String::as_str).collect()
}

fn shape(given: GivenShape) -> Result<Shape, RuleError> {
    let shape = Shape::new(&given.name, &given.pattern)?;
    match given.proof {
        Some(proof) => shape.proven_by(&proof),
        None => Ok(shape),
    }
}

fn failed(error: RuleError) -> Failure {
    Failure::new(error.kind(), error)
}

/// `text` without what the rules match, and the report: `{ "text", "report" }`.
#[must_use]
pub fn text(redactor: &Redactor, text: &str) -> String {
    let mut report = Report::default();
    let text = redactor.text_reported(text, &mut report);
    written(&json!({ "text": text, "report": report }))
}

/// The JSON `value` without what the rules match, and the report:
/// `{ "value", "report" }`.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where `value` is not JSON, and of kind
/// `too_many` where it holds more values than a redactor reads,
/// `lunarlight_redact::MOST_VALUES`: the bound is the engine's, so it is the
/// same here as anywhere.
pub fn value(redactor: &Redactor, value: &str) -> Result<String, Failure> {
    let mut value = deep(value)?;
    let mut report = Report::default();
    redactor
        .value_reported(&mut value, &mut report)
        .map_err(|error| Failure::new(error.kind(), error))?;
    Ok(written(&json!({ "value": value, "report": report })))
}

/// The deepest a value is nested that `value` reads, in lists and objects.
///
/// The redactor reads a value [`MOST_DEPTH`] deep and writes the marker for
/// what is further down, and it does so in a loop. Reading the JSON is what
/// goes down a value one call at a time, so that is bounded here: at four
/// times what the redactor reads, which keeps the reading within the stack
/// and still answers a value that is somewhat too deep as the redactor does,
/// with a marker, where a tighter bound would refuse it.
const DEEPEST: usize = 4 * MOST_DEPTH;

/// The JSON `value`, nested up to [`DEEPEST`].
fn deep(json: &str) -> Result<Value, Failure> {
    if !within(json, DEEPEST) {
        return Err(Failure::new(
            Failure::REQUEST,
            format_args!("the value is nested more than {DEEPEST} deep"),
        ));
    }
    let mut reader = serde_json::Deserializer::from_str(json);
    // The depth was measured above, against a bound of this module's own.
    reader.disable_recursion_limit();
    let value = Value::deserialize(&mut reader).map_err(|error| Failure::request(&error))?;
    reader.end().map_err(|error| Failure::request(&error))?;
    Ok(value)
}

/// Whether `json` nests lists and objects no more than `most` deep. A
/// bracket within a string is text, and is not counted.
fn within(json: &str, most: usize) -> bool {
    let mut depth = 0_usize;
    let mut string = false;
    let mut escaped = false;
    for byte in json.bytes() {
        if escaped {
            escaped = false;
        } else if string {
            match byte {
                b'\\' => escaped = true,
                b'"' => string = false,
                _ => {}
            }
        } else {
            match byte {
                b'"' => string = true,
                b'[' | b'{' => {
                    depth += 1;
                    if depth > most {
                        return false;
                    }
                }
                b']' | b'}' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
    }
    true
}

/// A stream of `redactor`, which reads lines of up to `longest_line` bytes
/// whole where that is given.
#[must_use]
pub fn stream(redactor: &Redactor, longest_line: Option<usize>) -> Stream {
    let stream = redactor.stream();
    match longest_line {
        Some(longest) => stream.longest_line(longest),
        None => stream,
    }
}

/// What `stream` has removed so far, by rule.
#[must_use]
pub fn report(stream: &Stream) -> String {
    written(stream.report())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(rules: &str) -> Redactor {
        redactor(rules).unwrap()
    }

    #[test]
    fn what_is_left_out_is_what_ships() {
        // Built from pieces so that no scanner takes the source for a leak:
        // GitHub never issued it, as its last six characters are no checksum.
        let token = ["ghp", "_0123456789abcdefghij", "ABCDEFGHIJ012345"].concat();
        let answer = text(&made("{}"), &format!("password=hunter2 {token}"));
        let answer: Value = serde_json::from_str(&answer).unwrap();
        assert_eq!(answer["text"], "password=[REDACTED] [REDACTED]");
        assert_eq!(answer["report"]["key:password"], 1);
        assert_eq!(answer["report"].as_object().unwrap().len(), 2);
    }

    #[test]
    fn each_rule_is_taken_as_it_is_given() {
        let rules = r#"{
            "marker": "[GONE]",
            "keys": { "sets": ["settings"], "named": ["pin"], "holding": ["code"], "ending": ["_word"] },
            "shapes": [{ "name": "acme", "pattern": "acme_[a-z]{4}", "proof": "_w" }],
            "known": [{ "value": "swordfish", "name": "VAULT" }, { "value": "marlin" }]
        }"#;
        let redactor = made(rules);
        let said = text(
            &redactor,
            "pin=1 zipcode=2 pass_word=3 acme_wxyz swordfish marlin password=4",
        );
        let said: Value = serde_json::from_str(&said).unwrap();
        assert_eq!(
            said["text"],
            "pin=[GONE] zipcode=[GONE] pass_word=[GONE] [GONE] [GONE] [GONE] password=[GONE]"
        );
        assert_eq!(said["report"]["known:VAULT"], 1);
        for set in ["credentials", "private_content"] {
            let one = made(&format!(r#"{{ "keys": {{ "sets": ["{set}"] }} }}"#));
            let none = made(r#"{ "keys": {} }"#);
            let line = if set == "credentials" {
                "token=a"
            } else {
                "filename=a"
            };
            assert_ne!(text(&one, line), text(&none, line), "{set}");
        }
    }

    #[test]
    fn a_rule_that_cannot_be_made_is_refused_by_its_kind() {
        let refused = |rules: &str| redactor(rules).unwrap_err().kind;
        assert_eq!(refused(r#"{ "marker": "" }"#), "marker");
        assert_eq!(
            refused(r#"{ "shapes": [{ "name": "a", "pattern": "(?i)a" }] }"#),
            "pattern"
        );
        assert_eq!(
            refused(r#"{ "shapes": [{ "name": "a", "pattern": "b", "proof": "(?i)c" }] }"#),
            "pattern"
        );
        assert_eq!(refused(r#"{ "shapes": [{ "name": "a" }] }"#), "request");
        assert_eq!(refused(r#"{ "more": 1 }"#), "request");
    }

    #[test]
    fn a_value_is_redacted_as_json() {
        let redactor = made("{}");
        let answer = value(&redactor, r#"{"password":"hunter2","n":1}"#).unwrap();
        assert_eq!(
            answer,
            r#"{"report":{"key:password":1},"value":{"n":1,"password":"[REDACTED]"}}"#
        );
        assert_eq!(value(&redactor, "{").unwrap_err().kind, "request");
    }

    #[test]
    fn a_value_is_redacted_to_the_redactors_depth_and_read_no_deeper_than_the_stack_holds() {
        let nested = |depth: usize| {
            format!(
                "{}{{\"password\":\"x\"}}{}",
                "[".repeat(depth - 1),
                "]".repeat(depth - 1)
            )
        };
        let answered = |depth: usize| {
            let answer = value(&made("{}"), &nested(depth)).unwrap();
            let mut reader = serde_json::Deserializer::from_str(&answer);
            reader.disable_recursion_limit();
            let mut answer = Value::deserialize(&mut reader).unwrap();
            let held = answer.to_string().contains(r#"{"password":"[REDACTED]"}"#);
            (answer["report"].take(), held)
        };
        assert_eq!(answered(MOST_DEPTH), (json!({ "key:password": 1 }), true));
        assert_eq!(answered(MOST_DEPTH + 1), (json!({ "overlong": 1 }), false));
        assert_eq!(DEEPEST, 1_024);
        assert_eq!(answered(DEEPEST), (json!({ "overlong": 1 }), false));
        let redactor = made("{}");
        assert_eq!(
            value(&redactor, &nested(DEEPEST + 1)).unwrap_err().kind,
            "request"
        );
        // Brackets within a string are text, and an escaped quote ends none.
        let quoted = format!(
            r#"["{}\"{}", {{"a": [1]}}]"#,
            "[".repeat(2_000),
            "{".repeat(2_000)
        );
        assert!(within(&quoted, 3));
        assert!(!within(&quoted, 2));
        assert_eq!(value(&redactor, "[1] 2").unwrap_err().kind, "request");
    }

    #[test]
    fn a_stream_answers_as_the_text_does_and_keeps_its_report() {
        let redactor = made("{}");
        let mut whole = stream(&redactor, None);
        let mut out = whole.push(b"password=hun");
        out.extend(whole.push(b"ter2\n"));
        out.extend(whole.finish());
        assert_eq!(out, b"password=[REDACTED]\n");
        assert_eq!(report(&whole), r#"{"key:password":1}"#);

        let mut short = stream(&redactor, Some(4));
        let mut out = short.push(b"password=hunter2");
        out.extend(short.finish());
        assert_eq!(out, b"[REDACTED]");
    }

    #[test]
    fn a_value_of_more_values_than_the_engine_reads_is_refused_as_the_engine_refuses_it() {
        let most = lunarlight_redact::MOST_VALUES;
        let numbers = |items: usize| format!("[{}7]", "7,".repeat(items - 1));
        let redactor = made("{}");
        let at: Value = serde_json::from_str(&value(&redactor, &numbers(most - 1)).unwrap()).unwrap();
        assert_eq!(at["value"].as_array().map(Vec::len), Some(most - 1));
        assert_eq!(at["report"], json!({}));
        let past = value(&redactor, &numbers(most)).unwrap_err();
        assert_eq!(past.kind, "too_many");
        assert_eq!(
            past.message,
            "the value holds more than 1000000 values, which is more than is read"
        );
    }
}
