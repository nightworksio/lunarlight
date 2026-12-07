//! The redactor, from rules written as JSON, and the parts of redact beside
//! it: the values learned while the process runs, the gate, the spellings of
//! a value and the matching by shape.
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

use std::borrow::Cow;
use std::num::NonZeroUsize;

use jiff::{SignedDuration, Timestamp};
use lunarlight_redact::{
    Alike, Builder, Gate, Keys, Learned, MOST_DEPTH, Redactor, Report, RuleError, Shape, Spelling,
    Stream,
};
use lunarlight_secret::{Secret, SecretText};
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

/// A piece of a text that was sent: as it is, or a secret.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
enum Piece {
    Plain(String),
    Secret(Known),
}

impl From<Known> for Secret<String> {
    fn from(Known { value, name }: Known) -> Self {
        match name {
            Some(name) => Self::named(name, value),
            None => Self::new(value),
        }
    }
}

/// The redactor `rules` describe.
///
/// # Errors
///
/// A [`Failure`] of the kind of the `RuleError`, `marker` or `pattern`, or of
/// kind `request` where `rules` is not JSON of the shape above.
pub fn redactor(rules: &str) -> Result<Redactor, Failure> {
    builder(rules)?.build().map_err(failed)
}

/// The rules `rules` describe, before a redactor is made of them: a marker
/// it cannot have is refused only then.
fn builder(rules: &str) -> Result<Builder, Failure> {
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
    let known = rules.known.into_iter().map(Secret::from);
    Ok(builder.known(known.collect()))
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

/// `error` as the host is told it, by its kind.
pub(crate) fn failed(error: RuleError) -> Failure {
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

/// How deep in lists and objects a list or an object is that the redactor
/// writes the marker for whole: one around the value itself, and
/// [`MOST_DEPTH`] more. What such a list or object holds is never read.
const OPAQUE: usize = MOST_DEPTH + 1;

/// The JSON `value`, with what each list or object [`OPAQUE`] deep holds cut
/// out of it first.
///
/// The redactor reads a value in a loop and writes the marker for a list or
/// an object [`MOST_DEPTH`] down, without reading what it holds. Reading the
/// JSON is what goes down a value one call at a time, so what the redactor
/// would not read is cut out of the text before it is read: however deep a
/// value is written, it is read no more than [`OPAQUE`] deep, which the
/// stack holds, and it is answered as in every other language.
fn deep(json: &str) -> Result<Value, Failure> {
    let json = cut(json);
    let mut reader = serde_json::Deserializer::from_str(&json);
    // The text nests no deeper than `OPAQUE`, which `cut` saw to.
    reader.disable_recursion_limit();
    let value = Value::deserialize(&mut reader).map_err(|error| Failure::request(&error))?;
    reader.end().map_err(|error| Failure::request(&error))?;
    Ok(value)
}

/// `json`, with what each list or object [`OPAQUE`] deep holds left out:
/// `[[…]]` at that depth is `[]`. It is a scan of the text, with no call per
/// level. What is left out is not read, so it is not checked to be JSON
/// either, as the redactor does not look at it.
fn cut(json: &str) -> Cow<'_, str> {
    if within(json, OPAQUE) {
        return Cow::Borrowed(json);
    }
    let mut kept = String::with_capacity(json.len());
    // Where the text that is kept as it is starts, while it is kept.
    let mut from = Some(0_usize);
    let mut depth = 0_usize;
    for (at, bracket) in brackets(json) {
        if matches!(bracket, b'[' | b'{') {
            depth = depth.saturating_add(1);
            if depth == OPAQUE
                && let Some(start) = from.take()
            {
                kept.push_str(json.get(start..=at).unwrap_or_default());
            }
        } else {
            if depth == OPAQUE && from.is_none() {
                from = Some(at);
            }
            depth = depth.saturating_sub(1);
        }
    }
    // A list or an object that is never closed leaves the text unfinished,
    // and reading it then refuses it.
    if let Some(start) = from {
        kept.push_str(json.get(start..).unwrap_or_default());
    }
    Cow::Owned(kept)
}

/// Whether `json` nests lists and objects no more than `most` deep.
fn within(json: &str, most: usize) -> bool {
    let mut depth = 0_usize;
    for (_, bracket) in brackets(json) {
        if matches!(bracket, b'[' | b'{') {
            depth = depth.saturating_add(1);
            if depth > most {
                return false;
            }
        } else {
            depth = depth.saturating_sub(1);
        }
    }
    true
}

/// Each bracket of `json` that opens or closes a list or an object, and
/// where it is. A bracket within a string is text, and an escaped quote ends
/// no string.
fn brackets(json: &str) -> impl Iterator<Item = (usize, u8)> + '_ {
    let mut string = false;
    let mut escaped = false;
    json.bytes().enumerate().filter(move |&(_, byte)| {
        if escaped {
            escaped = false;
        } else if string {
            match byte {
                b'\\' => escaped = true,
                b'"' => string = false,
                _ => {}
            }
        } else if byte == b'"' {
            string = true;
        } else {
            return matches!(byte, b'[' | b'{' | b']' | b'}');
        }
        false
    })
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

/// A gate for `secrets`, a JSON list of texts. A blank one is left out: it
/// is in every text.
///
/// The gate is the engine's own, which shares no code with the redactor, and
/// it answers only whether a text holds a secret: the proof that a text was
/// checked is the package's, which only its gate makes.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where `secrets` is not a list of texts,
/// and of kind `known` where they are too many, or too long, to be looked
/// for at once.
pub fn gate(secrets: &str) -> Result<Gate, Failure> {
    let given: Vec<String> = read(secrets)?;
    let secrets: Vec<Secret<String>> = given.into_iter().map(Secret::new).collect();
    Gate::new(&secrets).map_err(failed)
}

/// What holds every value to itself, but a UUID where `uuids`, a text of
/// each number of hexadecimal digits in `hex`, and an RFC 3339 moment where
/// `moments`, each to its shape.
#[must_use]
pub fn alike(uuids: bool, hex: &[u32], moments: bool) -> Alike {
    let mut alike = Alike::exact();
    if uuids {
        alike = alike.uuids();
    }
    for &digits in hex {
        // A length no text has is a shape nothing takes.
        if let Ok(digits) = usize::try_from(digits) {
            alike = alike.hex(digits);
        }
    }
    if moments {
        alike = alike.moments();
    }
    alike
}

/// The pointers of the first difference of the JSON `taken` from the JSON
/// `held`, as a JSON list, or `null` where they are alike.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where either is not JSON, or nests lists
/// and objects deeper than the engine's JSON reader reads: the package
/// compares such a value with its own code.
pub fn difference(alike: &Alike, held: &str, taken: &str) -> Result<String, Failure> {
    let held: Value = read(held)?;
    let taken: Value = read(taken)?;
    let pointers = alike
        .difference(&held, &taken)
        .map(|difference| difference.pointers().to_vec());
    Ok(written(&pointers))
}

/// Values learned for a redactor of `rules`, none of them yet, each left
/// alone where it is shorter than `shortest` characters.
///
/// # Errors
///
/// A [`Failure`] of kind `pattern` for a shape that cannot be made, and of
/// kind `request` where `rules` is not JSON of the shape above or `shortest`
/// is 0. A marker the redactor cannot have is refused when one is asked for,
/// as the engine refuses it.
pub fn learned(rules: &str, shortest: u32) -> Result<Learned, Failure> {
    let shortest = counted(shortest, "the shortest value")?;
    Ok(Learned::new(builder(rules)?, shortest))
}

/// `count` as a count above 0.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where it is 0, which says what `what` is.
pub fn counted(count: u32, what: &str) -> Result<NonZeroUsize, Failure> {
    usize::try_from(count)
        .ok()
        .and_then(NonZeroUsize::new)
        .ok_or_else(|| Failure::new(Failure::REQUEST, format_args!("{what} is 0")))
}

/// `seconds` as a duration, to the nanosecond.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where it is no number, or is longer than
/// a duration can be. The message is the module's own: saying jiff's would
/// carry the words of every error jiff has into the module.
pub fn seconds(seconds: f64) -> Result<SignedDuration, Failure> {
    SignedDuration::try_from_secs_f64(seconds).map_err(|_| {
        Failure::new(
            Failure::REQUEST,
            "the seconds are no duration: not a number, or past what one holds",
        )
    })
}

/// The instant `millis` milliseconds after the Unix epoch, as the host's
/// `Date` gives it, or the first or the last there is where it is before or
/// after every one. An invalid date's time, `NaN`, is `unread`: what is safe
/// depends on what the instant is for.
#[must_use]
pub fn instant(millis: f64, unread: Timestamp) -> Timestamp {
    if millis.is_nan() {
        return unread;
    }
    SignedDuration::try_from_secs_f64(millis / 1000.0)
        .ok()
        .and_then(|since| Timestamp::UNIX_EPOCH.checked_add(since).ok())
        .unwrap_or(if millis < 0.0 {
            Timestamp::MIN
        } else {
            Timestamp::MAX
        })
}

/// The secret `given` holds, `{ "value", "name" }` as a known value is.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where it is not JSON of that shape. The
/// failure quotes nothing of it.
pub fn secret(given: &str) -> Result<Secret<String>, Failure> {
    read::<Known>(given).map(Secret::from)
}

/// The text `given` holds as it was sent: a list of `{ "plain": text }` and
/// `{ "secret": { "value", "name" } }`.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where it is not JSON of that shape. The
/// failure quotes nothing of it.
pub fn sent(given: &str) -> Result<SecretText, Failure> {
    let pieces: Vec<Piece> = read(given)?;
    Ok(pieces
        .into_iter()
        .fold(SecretText::default(), |text, piece| match piece {
            Piece::Plain(plain) => text.then(plain),
            Piece::Secret(secret) => text.then_secret(secret.into()),
        }))
}

/// `value` in the spelling named `spelling`.
///
/// # Errors
///
/// A [`Failure`] of kind `request` for a spelling there is not.
pub fn spelled(spelling: &str, value: &str) -> Result<String, Failure> {
    Spelling::ALL
        .into_iter()
        .find(|each| each.name() == spelling)
        .map(|each| each.of(value))
        .ok_or_else(|| {
            Failure::new(
                Failure::REQUEST,
                format_args!("there is no spelling {spelling}"),
            )
        })
}

/// `value` in every spelling, each text once, and each also in lower case
/// and in upper case where `either_case`, as a JSON list. A blank value has
/// none.
#[must_use]
pub fn spellings(value: &str, either_case: bool) -> String {
    let secret = Secret::new(value.to_owned());
    let spelled = if either_case {
        lunarlight_redact::spellings_in_either_case(&secret)
    } else {
        lunarlight_redact::spellings(&secret)
    };
    let texts: Vec<&String> = spelled.iter().map(Secret::expose).collect();
    written(&texts)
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
        let unproven = made(r#"{ "shapes": [{ "name": "acme", "pattern": "acme_[a-z]{4}" }] }"#);
        let said: Value = serde_json::from_str(&text(&unproven, "a acme_wxyz")).unwrap();
        assert_eq!(said["text"], "a [REDACTED]");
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

    /// `inner` within `depth - 1` lists, so that a list or an object it
    /// opens with is `depth` deep.
    fn nested(depth: usize, inner: &str) -> String {
        format!("{}{inner}{}", "[".repeat(depth - 1), "]".repeat(depth - 1))
    }

    /// The report of what the redactor answers for `json`, and whether the
    /// password in it was redacted where it is.
    fn answered(json: &str) -> (Value, bool) {
        let answer = value(&made("{}"), json).unwrap();
        let mut reader = serde_json::Deserializer::from_str(&answer);
        reader.disable_recursion_limit();
        let mut answer = Value::deserialize(&mut reader).unwrap();
        let held = answer.to_string().contains(r#"{"password":"[REDACTED]"}"#);
        (answer["report"].take(), held)
    }

    #[test]
    fn a_value_is_redacted_to_the_redactors_depth_however_deep_it_is_written() {
        let password = r#"{"password":"x"}"#;
        assert_eq!(OPAQUE, MOST_DEPTH + 1);
        assert_eq!(
            answered(&nested(MOST_DEPTH, password)),
            (json!({ "key:password": 1 }), true)
        );
        for depth in [OPAQUE, OPAQUE + 1, 1_500, 100_000] {
            let answer = answered(&nested(depth, password));
            assert_eq!(answer, (json!({ "overlong": 1 }), false), "{depth}");
        }
        // Each list or object that deep is the marker, and counted, and
        // nothing in it is read: not even whether it is JSON.
        let two = format!(
            "{0}[[1], {{\"a\": [[2, x]]}}]{1}",
            "[".repeat(MOST_DEPTH - 1),
            "]".repeat(MOST_DEPTH - 1)
        );
        assert_eq!(answered(&two), (json!({ "overlong": 2 }), false));
    }

    #[test]
    fn a_value_is_cut_where_the_redactor_stops_and_nowhere_else() {
        let deep = |depth: usize| nested(depth, "[1]");
        assert!(matches!(cut(&deep(OPAQUE - 1)), Cow::Borrowed(_)));
        assert!(matches!(cut(&deep(OPAQUE)), Cow::Borrowed(_)));
        let past = deep(OPAQUE + 1);
        let kept = cut(&past);
        assert_eq!(kept, nested(OPAQUE, "[]"));
        assert!(within(&kept, OPAQUE) && !within(&past, OPAQUE));
        // Brackets within a string are text, and an escaped quote or an
        // escaped backslash ends no string and is ended by none.
        let quoted = format!(
            r#"["{}\"{}\\", {{"a": "]}}", "b": [1]}}]"#,
            "[".repeat(2_000),
            "{".repeat(2_000)
        );
        assert!(within(&quoted, 3));
        assert!(!within(&quoted, 2));
        assert!(matches!(cut(&quoted), Cow::Borrowed(_)));
        let inside = nested(OPAQUE, r#"["]]]", "\"[[", {"k": "}"}]"#);
        assert_eq!(cut(&inside), nested(OPAQUE, "[]"));
        let around = format!(r#"[{}, "]]]", "\\"]"#, nested(OPAQUE - 1, r#"[["["]]"#));
        let kept = format!(r#"[{}, "]]]", "\\"]"#, nested(OPAQUE - 1, "[]"));
        assert_eq!(cut(&around), kept);
    }

    #[test]
    fn a_value_that_is_not_json_is_refused_however_deep_it_is() {
        let redactor = made("{}");
        let unclosed = "[".repeat(OPAQUE + 5);
        assert_eq!(value(&redactor, &unclosed).unwrap_err().kind, "request");
        assert_eq!(value(&redactor, "[1] 2").unwrap_err().kind, "request");
        assert_eq!(value(&redactor, "]]]").unwrap_err().kind, "request");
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
        let at: Value =
            serde_json::from_str(&value(&redactor, &numbers(most - 1)).unwrap()).unwrap();
        assert_eq!(at["value"].as_array().map(Vec::len), Some(most - 1));
        assert_eq!(at["report"], json!({}));
        let past = value(&redactor, &numbers(most)).unwrap_err();
        assert_eq!(past.kind, "too_many");
        assert_eq!(
            past.message,
            "the value holds more than 1000000 values, which is more than is read"
        );
    }

    #[test]
    fn a_gate_finds_what_it_was_given_however_it_is_written() {
        let gate = gate(r#"["hunter2", " "]"#).unwrap();
        assert!(gate.finds(b"a hunter2 b"));
        assert!(gate.finds(b"aHVudGVyMg"));
        assert!(!gate.finds(b"hunter 2"));
        assert!(!self::gate("[]").unwrap().finds(b"anything"));
        assert!(format!("{gate:?}").contains("secrets: 1"));
        assert_eq!(self::gate(r#"["a", 1]"#).unwrap_err().kind, "request");
        let failure = self::gate(r#"{"hunter2": 1}"#).unwrap_err();
        assert!(!failure.message.contains("hunter2"));
    }

    #[test]
    fn values_are_compared_by_the_shapes_given() {
        let uuid = r#"["0f8fad5b-d9cb-469f-a165-70867728950e"]"#;
        let other = r#"["7c9e6679-7425-40de-944c-e07fc1f90ae7"]"#;
        assert_eq!(
            difference(&alike(true, &[], false), uuid, other).unwrap(),
            "null"
        );
        assert_eq!(
            difference(&alike(false, &[], false), uuid, other).unwrap(),
            r#"["/0"]"#
        );
        let (one, two) = (r#"{"a": "abcd"}"#, r#"{"a": "0123"}"#);
        assert_eq!(
            difference(&alike(false, &[4], false), one, two).unwrap(),
            "null"
        );
        assert_eq!(
            difference(&alike(false, &[3], false), one, two).unwrap(),
            r#"["/a"]"#
        );
        let moments = (
            r#""2026-12-07T10:00:00Z""#,
            r#""2025-01-01T00:00:00+01:00""#,
        );
        assert_eq!(
            difference(&alike(false, &[], true), moments.0, moments.1).unwrap(),
            "null"
        );
        assert_eq!(
            difference(&alike(true, &[32], false), moments.0, moments.1).unwrap(),
            r#"[""]"#
        );
        let held = r#"{"doc": "{\"n\": 1}"}"#;
        let taken = r#"{"doc": "{\"n\": 2}"}"#;
        assert_eq!(
            difference(&alike(false, &[], false), held, taken).unwrap(),
            r#"["/doc","/n"]"#
        );
    }

    #[test]
    fn a_value_that_is_no_json_the_engine_reads_is_refused() {
        let alike = alike(true, &[32], true);
        let deep = format!("{}{}", "[".repeat(200), "]".repeat(200));
        assert_eq!(difference(&alike, &deep, "[]").unwrap_err().kind, "request");
        assert_eq!(difference(&alike, "[]", &deep).unwrap_err().kind, "request");
        assert_eq!(difference(&alike, "[1,", "[]").unwrap_err().kind, "request");
        assert_eq!(
            difference(&alike, "[]", r#"["\ud800"]"#).unwrap_err().kind,
            "request"
        );
    }

    #[test]
    fn a_value_is_spelled_by_the_name_of_its_spelling() {
        assert_eq!(spelled("url", "a b/c").unwrap(), "a%20b%2Fc");
        assert_eq!(spelled("form", "a b/c").unwrap(), "a+b%2Fc");
        assert_eq!(spelled("base64url_unpadded", "??>").unwrap(), "Pz8-");
        let refused = spelled("rot13", "hunter2").unwrap_err();
        assert_eq!(refused.kind, "request");
        assert_eq!(refused.message, "there is no spelling rot13");
        assert_eq!(spellings("a b", false), r#"["a b","a%20b","a+b","YSBi"]"#);
        assert_eq!(spellings(" ", true), "[]");
        let cased: Vec<String> = serde_json::from_str(&spellings("é", true)).unwrap();
        assert!(cased.contains(&"%c3%a9".to_owned()) && cased.contains(&"%C3%A9".to_owned()));
    }

    #[test]
    fn what_is_learned_is_removed_by_the_redactor_and_found_by_the_gate_it_hands_out() {
        let learned = learned(r#"{ "marker": "[GONE]" }"#, 4).unwrap();
        learned.keep(&secret(r#"{ "value": "hunter2", "name": "DB" }"#).unwrap());
        let text_sent = r#"[{ "plain": "Bearer " }, { "secret": { "value": "tok_abcdef" } },
            { "secret": { "value": "abc" } }]"#;
        learned.sent(&sent(text_sent).unwrap());
        let said = text(
            &learned.redactor().unwrap(),
            "hunter2 tok_abcdef abc Bearer",
        );
        let said: Value = serde_json::from_str(&said).unwrap();
        assert_eq!(said["text"], "[GONE] [GONE] abc Bearer");
        assert_eq!(said["report"], json!({ "known": 1, "known:DB": 1 }));
        let gate = learned.gate().unwrap();
        assert!(gate.finds(b"a tok_abcdef") && !gate.finds(b"abc Bearer"));
    }

    #[test]
    fn what_a_learned_is_made_of_is_refused_by_its_kind_and_quoted_nowhere() {
        let refused = learned("{}", 0).unwrap_err();
        assert_eq!(
            (refused.kind, refused.message.as_str()),
            ("request", "the shortest value is 0")
        );
        assert_eq!(learned(r#"{ "more": 1 }"#, 1).unwrap_err().kind, "request");
        let pattern = r#"{ "shapes": [{ "name": "a", "pattern": "(?i)a" }] }"#;
        assert_eq!(learned(pattern, 1).unwrap_err().kind, "pattern");
        // A marker the redactor cannot have is refused once one is asked
        // for, as the engine refuses it.
        let unmade = learned(r#"{ "marker": "" }"#, 1).unwrap();
        assert_eq!(failed(unmade.redactor().unwrap_err()).kind, "marker");
        assert_eq!(counted(3, "how many are many").unwrap().get(), 3);
        assert_eq!(counted(0, "how many are many").unwrap_err().kind, "request");
        let wrong = [
            secret(r#"{ "value": "hunter2", "more": 1 }"#).map(drop),
            secret(r#""hunter2""#).map(drop),
            sent(r#"[{ "hidden": "hunter2" }]"#).map(drop),
            sent(r#"[{ "secret": "hunter2" }]"#).map(drop),
        ];
        for refused in wrong.map(Result::unwrap_err) {
            assert_eq!(refused.kind, "request");
            assert!(!refused.message.contains("hunter2"), "{refused}");
        }
    }

    #[test]
    fn a_duration_and_an_instant_are_read_as_the_host_gives_them() {
        assert_eq!(seconds(60.0).unwrap(), SignedDuration::from_mins(1));
        assert_eq!(seconds(0.001).unwrap(), SignedDuration::from_millis(1));
        assert_eq!(seconds(-1.5).unwrap(), SignedDuration::from_millis(-1_500));
        for wrong in [f64::NAN, f64::INFINITY, 1e300] {
            let refused = seconds(wrong).unwrap_err();
            assert_eq!(refused.kind, "request", "{wrong}");
            assert_eq!(
                refused.message,
                "the seconds are no duration: not a number, or past what one holds"
            );
        }
        let at = |millis: i64| Timestamp::from_millisecond(millis).unwrap();
        assert_eq!(instant(61_001.0, Timestamp::MIN), at(61_001));
        assert_eq!(instant(-1.0, Timestamp::MAX), at(-1));
        assert_eq!(instant(f64::NAN, Timestamp::MIN), Timestamp::MIN);
        assert_eq!(instant(f64::NAN, Timestamp::MAX), Timestamp::MAX);
        // Past the last instant there is, as a duration and as a time.
        for (millis, clamped) in [(1e300, Timestamp::MAX), (1e15, Timestamp::MAX)] {
            assert_eq!(instant(millis, Timestamp::MIN), clamped);
            assert_eq!(instant(-millis, Timestamp::MAX), Timestamp::MIN);
        }
        assert_eq!(instant(f64::INFINITY, Timestamp::MIN), Timestamp::MAX);
    }

    #[test]
    fn a_number_is_read_and_written_to_its_last_bit() {
        // The least number above 0, and the first a host writes with an
        // exponent, cross the module as the host wrote them, and are
        // written as `JSON.stringify` writes them.
        let numbers = "[5e-324, 1e21, 0.30000000000000004]";
        assert_eq!(
            value(&made("{}"), numbers).unwrap(),
            r#"{"report":{},"value":[5e-324,1e+21,0.30000000000000004]}"#
        );
        let alike = alike(false, &[], false);
        assert_eq!(difference(&alike, "[5e-324]", "[0]").unwrap(), r#"["/0"]"#);
        let written = "[1000000000000000000000]";
        assert_eq!(difference(&alike, "[1e21]", written).unwrap(), "null");
        let near = difference(&alike, "[0.30000000000000004]", "[0.3]").unwrap();
        assert_eq!(near, r#"["/0"]"#);
        let documents = (r#"{"doc": "[5e-324]"}"#, r#"{"doc": "[0]"}"#);
        let inside = difference(&alike, documents.0, documents.1).unwrap();
        assert_eq!(inside, r#"["/doc","/0"]"#);
    }
}
