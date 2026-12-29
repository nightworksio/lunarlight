//! Reading, checking and writing translated messages, and gettext's
//! `Plural-Forms`.
//!
//! A [`Message`] is read once, in `mf1` or `mf2`, and then asked about and
//! written. What the engine answers in a struct is a JSON object with the
//! names of its fields, and a place is the first byte of the message in
//! UTF-8 and the one after the last, as in the vectors. An error is
//! `{ "kind", "start", "end" }`, and a finding `{ "kind", "name", "start",
//! "end" }`.
//!
//! A message is written with a request:
//!
//! ```text
//! { "locale": "nl", "isolate": false,
//!   "arguments": { "name": "Ada", "count": 3, "price": { "number": "1.50" }, "names": ["a", "b"] },
//!   "functions": ["shop:price"] }
//! ```
//!
//! A value is text, a list of texts, or a number: a JSON number, or
//! `{ "number": "<as MF2 writes it>" }` where its spelling matters, so that
//! `1.0` stays `1.0`, which a JSON reader of any host may not keep. Where
//! `isolate` is left out, the characters that keep the direction of a value
//! from moving the text around it are written in MF2 and not in MF1. The
//! answer is `{ "text", "parts", "errors" }`: a part that is text is itself,
//! and every other an object with one of `value`, `isolate`, `fallback`,
//! `open`, `close` and `standalone`, and where there are any its `id`,
//! `direction` and `options`.
//!
//! `functions` lists the names of the application's own functions, which
//! only the host can answer. The engine asks each call of one through the
//! question loop, and the message is written again with every answer given
//! so far until it asks nothing new. A function is asked to format a value:
//!
//! ```text
//! { "port": "functions", "call": "format", "name": "shop:price", "locale": "nl",
//!   "operand": <input> | null, "options": { "currency": <input> }, "variable": ["currency"] }
//! ```
//!
//! An input is a value as a function is given it, `{ "value", "options" }`:
//! the value, and the options the function that resolved it gives the next
//! with it, each an input itself. An option is resolved as an operand is,
//! so its value is a number where a variable's is one. `variable` names the
//! options whose value is a variable's. The host answers `{ "ok": <resolved> }`,
//! or `{ "error": "<kind>" }` where the function cannot resolve a value,
//! one of the five kinds [`is_function_error`] tells. A resolved value is a
//! string, which is text that is written as itself and selects nothing, or
//! `{ "value", "options", "text", "direction", "selects", "errors" }`: the
//! value another function is given, the options it is given with it, how it
//! is written or `{ "error": "<kind>" }` where it cannot be, `ltr` or `rtl`,
//! whether a variant can be chosen by it, and the kinds of what is wrong
//! though there is an answer. Only `value` and `text` are needed. A field
//! of another name is refused, and so is one that is null, but for
//! `direction`, which is then not there.
//!
//! A value a function resolved and said it selects by is asked of again,
//! with the keys the variants have for it, each once, in the message's
//! order, and the locale the message is written for:
//!
//! ```text
//! { "port": "functions", "call": "select", "name": "shop:gender",
//!   "value": <input>, "keys": ["feminine", "masculine"], "locale": "nl" }
//! ```
//!
//! The host answers `{ "ok": { "matches", "bad" } }`, the keys it matches,
//! best first, and those it finds bad, each a `bad_variant_key` error at
//! every variant that has it; or `{ "error": "<kind>" }` where it cannot
//! choose by the value. Only `matches` is needed, and neither is null. A
//! function is asked again with the same question each time the message is
//! written, so it answers the same. A message calls the application's
//! functions, to format and to select, `Formatter::MOST_CALLS` times at
//! most, so it asks no more questions than that, and is written no more
//! often. A name it was not told of is an `unknown_function`, and asks
//! nothing.
//!
//! A message is written as a pseudo-localised one by [`pseudo`], and a
//! plain message of Laravel by [`pseudo_laravel`], and a text around the
//! ranges of its bytes to keep, `[[6, 14]]`, by [`pseudo_keeping`], with
//! options that are a preset by its name, `{ "preset": "expanded" }`, or
//! the caller's own, all four of them:
//!
//! ```text
//! { "accents": true, "share": 40, "open": "[", "close": "]" }
//! ```

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use lunarlight_locale::Tag;
use lunarlight_messageformat::{
    Arguments, Call, Category, Direction, Finding, FormFinding, FormattedPart, Formatter,
    FunctionErrorKind, Input, MessageError, MessageFunction, Number, Options, Pseudo, PseudoError,
    PseudoPreset, Resolved, Sample, Selection, Syntax, Value,
};
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::failure::{Failure, read, written};
use crate::given::never_null;
use crate::object::read_object;
use crate::task::{Answer, Answers, Ran, Step, replayed};

/// The locale `text` writes.
fn locale(text: &str) -> Result<Tag, Failure> {
    text.parse().map_err(|error| crate::failure::tag(&error))
}

/// The syntax named `name`: `mf1` or `mf2`.
fn syntax(name: &str) -> Result<Syntax, Failure> {
    match name {
        "mf1" => Ok(Syntax::One),
        "mf2" => Ok(Syntax::Two),
        other => Err(Failure::new(
            Failure::REQUEST,
            format_args!("{other} is no syntax; it is mf1 or mf2"),
        )),
    }
}

/// The number `text` writes, as MF2 writes one.
fn read_number(text: &str) -> Result<Number, Failure> {
    text.parse()
        .map_err(|refused: lunarlight_messageformat::NotANumber| {
            Failure::new(refused.kind(), refused)
        })
}

/// The number `text` writes, as MF2 writes one, written as the engine
/// writes it: `1e3` is `1000`, and `1.0` stays `1.0`. A host that holds a
/// number of its own between calls holds this text, which is read as the
/// same number each time it is handed back.
///
/// # Errors
///
/// A [`Failure`] of kind `not_a_number` where `text` writes none, or one
/// with more digits than a message takes.
pub fn number(text: &str) -> Result<String, Failure> {
    read_number(text).map(|number| number.to_string())
}

/// Whether `kind` names an error an application's function may answer
/// with. A host that reads a function's answer from values of its own
/// refuses another kind where it reads it, in the order it reads the rest.
#[must_use]
pub fn is_function_error(kind: &str) -> bool {
    self::kind(kind).is_ok()
}

/// The options of a pseudo-localised message, as JSON describes them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PseudoAsked {
    #[serde(default, deserialize_with = "never_null")]
    preset: Option<String>,
    #[serde(default, deserialize_with = "never_null")]
    accents: Option<bool>,
    #[serde(default, deserialize_with = "never_null")]
    share: Option<serde_json::Number>,
    #[serde(default, deserialize_with = "never_null")]
    open: Option<String>,
    #[serde(default, deserialize_with = "never_null")]
    close: Option<String>,
}

impl PseudoAsked {
    /// The options it asks for: those of a preset, or the caller's own. A
    /// share that is no whole number the engine holds is past its bound.
    fn options(self) -> Result<Pseudo, Failure> {
        match (self.preset, self.accents, self.share, self.open, self.close) {
            (Some(name), None, None, None, None) => PseudoPreset::named(&name)
                .map(Pseudo::preset)
                .ok_or_else(|| Failure::new(Failure::REQUEST, format_args!("{name} is no preset"))),
            (None, Some(accents), Some(share), Some(open), Some(close)) => share
                .as_u64()
                .and_then(|share| u16::try_from(share).ok())
                .ok_or(PseudoError::ShareOutOfBounds)
                .and_then(|share| Pseudo::new(accents, share, &open, &close))
                .map_err(|refused| pseudo_refused(&refused)),
            _ => Err(Failure::new(
                Failure::REQUEST,
                "the options are a preset alone, or accents, share, open and close",
            )),
        }
    }
}

/// Why a message is not written as a pseudo-localised one, with every
/// error of a message that cannot be read under `errors` in its detail.
fn pseudo_refused(refused: &PseudoError) -> Failure {
    Failure::new(refused.kind(), refused)
        .explained_by(refused)
        .with("errors", errors(refused.errors()))
}

/// The message `text` writes, in `syntax`, written as a pseudo-localised
/// message in the same syntax, as the JSON `options` ask: its text
/// accented, lengthened and in brackets, and all else as it was.
///
/// # Errors
///
/// A [`Failure`] of kind `request` for another syntax, and for options
/// that cannot be read or name no preset; of kind `share_out_of_bounds`,
/// `bracket_too_long` or `bracket_character` for options past their
/// bounds; of the kind of the first error of a message that cannot be
/// read, with every error under `errors` in its detail; and of kind
/// `pseudo_too_long` where what would be written is longer than a message
/// that is read.
pub fn pseudo(text: &str, syntax: &str, options: &str) -> Result<String, Failure> {
    let syntax = self::syntax(syntax)?;
    let options = read_object::<PseudoAsked>(options)?.options()?;
    options
        .write(text, syntax)
        .map_err(|refused| pseudo_refused(&refused))
}

/// The plain message of Laravel `text` writes, written as a
/// pseudo-localised one, as the JSON `options` ask: each segment by itself,
/// and its condition, each `|` and every `:name` as they were. Every text
/// is such a message.
///
/// # Errors
///
/// A [`Failure`] of kind `request` for options that cannot be read or name
/// no preset; of kind `share_out_of_bounds`, `bracket_too_long` or
/// `bracket_character` for options past their bounds; and of kind
/// `pseudo_too_long` where the message is, or would be written, longer than
/// a message that is read.
pub fn pseudo_laravel(text: &str, options: &str) -> Result<String, Failure> {
    let options = read_object::<PseudoAsked>(options)?.options()?;
    options
        .laravel(text)
        .map_err(|refused| pseudo_refused(&refused))
}

/// `text`, in a syntax of the caller's own, written as a pseudo-localised
/// one, as the JSON `options` ask, around the ranges the JSON `keep`
/// writes: each the first of its bytes and the one after its last.
///
/// # Errors
///
/// A [`Failure`] of kind `request` for ranges and options that cannot be
/// read; of the kinds of [`pseudo_laravel`]; and of kind
/// `keep_out_of_place` for a range out of order, past the end of the text
/// or within a character, and for a place that is no whole number.
pub fn pseudo_keeping(text: &str, keep: &str, options: &str) -> Result<String, Failure> {
    let keep: Vec<(serde_json::Number, serde_json::Number)> = read(keep)?;
    let options = read_object::<PseudoAsked>(options)?.options()?;
    let place = |place: &serde_json::Number| usize::try_from(place.as_u64()?).ok();
    let keep: Option<Vec<_>> = keep
        .iter()
        .map(|(start, end)| Some(place(start)?..place(end)?))
        .collect();
    keep.ok_or(PseudoError::KeepOutOfPlace)
        .and_then(|keep| options.keeping(text, &keep))
        .map_err(|refused| pseudo_refused(&refused))
}

/// `errors` as JSON objects of their kind and their place.
fn errors(errors: &[MessageError]) -> Json {
    let errors = errors.iter().map(|error| {
        json!({ "kind": error.kind(), "start": error.span().start, "end": error.span().end })
    });
    errors.collect()
}

/// `findings` as JSON objects of their kind, the name they are about and
/// their place.
fn findings(findings: &[Finding]) -> String {
    let findings: Vec<Json> = findings
        .iter()
        .map(|finding| {
            json!({
                "kind": finding.kind.name(),
                "name": finding.name,
                "start": finding.span.start,
                "end": finding.span.end,
                "meant": finding.meant,
            })
        })
        .collect();
    written(&findings)
}

/// A message that was read, and has nothing wrong with it.
#[derive(Debug, Clone)]
pub struct Message(lunarlight_messageformat::Message);

impl Message {
    /// The message `text` writes, in `syntax`: `mf1` or `mf2`.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of the kind of the first error, with every error under
    /// `errors` in its detail, where the message has one, and of kind
    /// `request` for another syntax.
    pub fn parse(text: &str, syntax: &str) -> Result<Self, Failure> {
        lunarlight_messageformat::Message::parse(text, self::syntax(syntax)?)
            .map(Self)
            .map_err(|found| {
                let first = found.first();
                let unnamed = Failure::new("syntax_error", "");
                first
                    .map_or(unnamed, |first| {
                        Failure::new(first.kind(), first).explained_by(first)
                    })
                    .with("errors", errors(&found))
            })
    }

    /// Its arguments, by name, as JSON: `{ "kinds", "start", "end" }`, the
    /// kinds of value it takes each for and the first place of each.
    #[must_use]
    pub fn arguments(&self) -> String {
        let arguments: serde_json::Map<String, Json> = self
            .0
            .arguments()
            .into_iter()
            .map(|argument| {
                let kinds: Vec<_> = argument.kinds.iter().map(|kind| kind.name()).collect();
                let place = json!({
                    "kinds": kinds,
                    "start": argument.span.start,
                    "end": argument.span.end,
                });
                (argument.name, place)
            })
            .collect();
        written(&arguments)
    }

    /// What someone should look at in it, written for `locale`, as a JSON
    /// list of findings.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of the kind a locale is refused for, where `locale` is
    /// no language tag.
    pub fn check(&self, locale: &str) -> Result<String, Failure> {
        Ok(findings(&self.0.check(&self::locale(locale)?)))
    }

    /// What someone should look at in it, as a translation of `source`, as
    /// a JSON list of findings.
    #[must_use]
    pub fn compare(&self, source: &Self) -> String {
        findings(&self.0.compare(&source.0))
    }

    /// The message written as `request` asks, which asks the host for each
    /// call of a function the request names.
    ///
    /// It is done with `{ "text", "parts", "errors" }`, or with a
    /// [`Failure`] of kind `request` where the request or a function's
    /// answer cannot be read, of the kind a locale is refused for, or of
    /// kind `not_a_number` for a number no message is given.
    #[must_use]
    pub fn format(&self, request: &str) -> Step<String> {
        match Writing::read(request) {
            Ok(writing) => {
                let message = self.0.clone();
                replayed(move |answers| writing.write(&message, answers))
            }
            Err(failure) => Step::Done(Err(failure)),
        }
    }
}

/// What a message is written with, as JSON describes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    locale: String,
    #[serde(default, deserialize_with = "never_null")]
    isolate: Option<bool>,
    #[serde(default)]
    arguments: BTreeMap<String, Given>,
    /// The names of the application's functions, which the host answers.
    #[serde(default)]
    functions: BTreeSet<String>,
}

/// A value a message is given, as JSON writes it.
#[derive(Deserialize)]
#[serde(untagged)]
enum Given {
    Text(String),
    Number(serde_json::Number),
    Written { number: String },
    List(Vec<String>),
}

impl Given {
    fn value(self) -> Result<Value, Failure> {
        Ok(match self {
            Self::Text(text) => Value::Text(text),
            Self::Number(written) => Value::Number(read_number(&written.to_string())?),
            Self::Written { number: written } => Value::Number(read_number(&written)?),
            Self::List(texts) => Value::List(texts),
        })
    }
}

/// A request, read.
struct Writing {
    locale: Tag,
    isolate: Option<bool>,
    arguments: Arguments,
    functions: BTreeSet<String>,
}

impl Writing {
    fn read(request: &str) -> Result<Self, Failure> {
        let request: Request = read(request)?;
        let mut arguments = Arguments::new();
        for (name, given) in request.arguments {
            arguments = arguments.with(&name, given.value()?);
        }
        Ok(Self {
            locale: locale(&request.locale)?,
            isolate: request.isolate,
            arguments,
            functions: request.functions,
        })
    }

    /// One run of writing `message` with every answer given so far.
    fn write(&self, message: &lunarlight_messageformat::Message, answers: &Answers) -> Ran<String> {
        let asked = Asked {
            answers,
            thrown: RefCell::new(None),
        };
        let hosted: Vec<Hosted> = self
            .functions
            .iter()
            .map(|name| Hosted {
                name,
                asked: &asked,
            })
            .collect();
        let mut engine = Formatter::new(self.locale.clone());
        for function in &hosted {
            engine = engine.with(function.name, function);
        }
        if let Some(isolate) = self.isolate {
            engine = engine.isolating(isolate);
        }
        let formatted = engine.format(message, &self.arguments);
        match asked.thrown.into_inner() {
            Some(Thrown::Unreadable(failure)) => return Ran::Done(Err(failure)),
            Some(Thrown::Missing(question)) => return Ran::Asks(question),
            None => {}
        }
        let parts: Vec<Json> = formatted.parts.iter().map(part).collect();
        Ran::Done(Ok(written(&json!({
            "text": formatted.to_string(),
            "parts": parts,
            "errors": errors(&formatted.errors),
        }))))
    }
}

/// The application's functions, asked through the question loop. A call
/// that has no answer yet is asked, and the run that asked it is thrown
/// away: what it wrote stands in for the answer that is not there.
struct Asked<'a> {
    answers: &'a Answers,
    /// Why the run is thrown away, which the first call that is not
    /// answered says.
    thrown: RefCell<Option<Thrown>>,
}

/// Why a run is thrown away.
enum Thrown {
    /// A call has no answer yet, and is asked this question.
    Missing(String),
    /// A call's answer could not be read.
    Unreadable(Failure),
}

impl Asked<'_> {
    /// The answer to `question`, read by `read`, or the error the host gave.
    fn ask<T>(
        &self,
        question: &Json,
        read: impl FnOnce(&Json) -> Result<T, Failure>,
    ) -> Result<T, FunctionErrorKind> {
        // What no answer would be, which the run that is thrown away writes.
        let standing = Err(FunctionErrorKind::UnsupportedOperation);
        // A run that asks or fails is thrown away, so no question is written
        // for a call after it: each run costs one question at most.
        if self.thrown.borrow().is_some() {
            return standing;
        }
        let question = written(question);
        let answered = match self.answers.get(&question) {
            Some(Answer::Ok(given)) => read(given).map(Ok),
            Some(Answer::Error(kind)) => self::kind(kind).map(Err),
            None => {
                *self.thrown.borrow_mut() = Some(Thrown::Missing(question));
                return standing;
            }
        };
        answered.unwrap_or_else(|failure| {
            *self.thrown.borrow_mut() = Some(Thrown::Unreadable(failure));
            standing
        })
    }
}

/// One of the application's functions, by its name, which the host answers.
struct Hosted<'a> {
    name: &'a str,
    asked: &'a Asked<'a>,
}

impl MessageFunction for Hosted<'_> {
    fn format(&self, call: &Call) -> Result<Resolved, FunctionErrorKind> {
        let question = json!({
            "port": "functions",
            "call": "format",
            "name": self.name,
            "locale": call.locale.as_str(),
            "operand": call.operand.map(input),
            "options": options(&call.options),
            "variable": call.variable,
        });
        self.asked.ask(&question, read_resolved)
    }

    fn select(
        &self,
        value: &Input,
        keys: &[String],
        locale: &Tag,
    ) -> Result<Selection, FunctionErrorKind> {
        let question = json!({
            "port": "functions",
            "call": "select",
            "name": self.name,
            "value": input(value),
            "keys": keys,
            "locale": locale.as_str(),
        });
        self.asked.ask(&question, read_selection)
    }
}

/// The kind of error named `name`.
fn kind(name: &str) -> Result<FunctionErrorKind, Failure> {
    FunctionErrorKind::ALL
        .into_iter()
        .find(|kind| kind.name() == name)
        .ok_or_else(|| {
            Failure::new(
                Failure::REQUEST,
                format_args!("{name} is no kind of error a function gives"),
            )
        })
}

/// `value` as a host is given it, and as it gives one back.
fn value(value: &Value) -> Json {
    match value {
        Value::Text(text) => json!(text),
        Value::Number(number) => json!({ "number": number.to_string() }),
        Value::List(texts) => json!(texts),
    }
}

/// `input` as a function is given it: `{ "value", "options" }`.
fn input(input: &Input) -> Json {
    json!({ "value": value(&input.value), "options": options(&input.options) })
}

/// `options` as a function is given them, each an input.
fn options(options: &Options) -> Json {
    let options: serde_json::Map<String, Json> = options
        .iter()
        .map(|(name, option)| (name.clone(), input(option)))
        .collect();
    Json::Object(options)
}

fn direction(direction: Direction) -> &'static str {
    match direction {
        Direction::Ltr => "ltr",
        Direction::Rtl => "rtl",
    }
}

/// An input as the host answers it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GivenInput {
    value: Given,
    #[serde(default)]
    options: BTreeMap<String, GivenInput>,
}

impl GivenInput {
    /// The input, its options read before its value, as every host reads
    /// one, so that of an option with two faults each refuses the same.
    fn input(self) -> Result<Input, Failure> {
        let options = read_options(self.options)?;
        Ok(Input {
            value: self.value.value()?,
            options,
        })
    }
}

/// Options as the host answers them.
fn read_options(options: BTreeMap<String, GivenInput>) -> Result<Options, Failure> {
    options
        .into_iter()
        .map(|(name, option)| Ok((name, option.input()?)))
        .collect()
}

/// How a resolved value is written, as the host answers it: its text, or
/// the error that stops it being written.
#[derive(Deserialize)]
#[serde(untagged)]
enum Shown {
    Text(String),
    Stopped(Stopped),
}

/// The error that stops a value being written, as the host answers it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Stopped {
    error: String,
}

/// What a function resolved to, as the host answers it: text alone, or
/// the whole of it.
#[derive(Deserialize)]
#[serde(untagged)]
enum Answered {
    Text(String),
    Whole(Whole),
}

/// What a function resolved to, the whole of it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Whole {
    value: Given,
    #[serde(default)]
    options: BTreeMap<String, GivenInput>,
    text: Shown,
    direction: Option<String>,
    #[serde(default)]
    selects: bool,
    #[serde(default)]
    errors: Vec<String>,
}

/// `given` read as what a function resolved to.
fn read_resolved(given: &Json) -> Result<Resolved, Failure> {
    let answered = Answered::deserialize(given).map_err(|_| {
        Failure::new(
            Failure::REQUEST,
            "a function resolves to text, or to a value with its text or the error that stops it",
        )
    })?;
    let whole = match answered {
        Answered::Text(text) => return Ok(Resolved::from(text)),
        Answered::Whole(whole) => whole,
    };
    // Read in the order every host reads it, the value last, so that of an
    // answer with two faults each refuses the same one.
    let options = read_options(whole.options)?;
    let text = match whole.text {
        Shown::Text(text) => Ok(text),
        Shown::Stopped(stopped) => Err(kind(&stopped.error)?),
    };
    let direction = match whole.direction.as_deref() {
        Some("ltr") => Some(Direction::Ltr),
        Some("rtl") => Some(Direction::Rtl),
        Some(other) => {
            return Err(Failure::new(
                Failure::REQUEST,
                format_args!("{other} is no direction; it is ltr or rtl"),
            ));
        }
        None => None,
    };
    let errors = whole
        .errors
        .iter()
        .map(|name| kind(name))
        .collect::<Result<_, _>>()?;
    Ok(Resolved {
        value: whole.value.value()?,
        options,
        text,
        direction,
        selects: whole.selects,
        errors,
    })
}

/// What a function answered of the keys, as the host answers it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Selected {
    matches: Vec<String>,
    #[serde(default)]
    bad: Vec<String>,
}

/// `given` read as what a function answered of the keys.
fn read_selection(given: &Json) -> Result<Selection, Failure> {
    let selected = Selected::deserialize(given).map_err(|_| {
        Failure::new(
            Failure::REQUEST,
            "a function selects with the keys it matches and those it finds bad",
        )
    })?;
    Ok(Selection {
        matches: selected.matches,
        bad: selected.bad,
    })
}

/// `part` as the answer writes it.
fn part(part: &FormattedPart) -> Json {
    let (mut written, id) = match part {
        FormattedPart::Text(text) => return json!(text),
        FormattedPart::Isolate(mark) => return json!({ "isolate": mark }),
        FormattedPart::Fallback(source) => return json!({ "fallback": source }),
        FormattedPart::Value {
            text,
            id,
            direction,
        } => {
            let mut written = json!({ "value": text });
            if let (Some(direction), Json::Object(fields)) = (direction, &mut written) {
                fields.insert("direction".to_owned(), json!(self::direction(*direction)));
            }
            (written, id)
        }
        FormattedPart::Markup {
            kind,
            name,
            id,
            options,
        } => {
            let mut written = json!({ kind.name(): name });
            if let (false, Json::Object(fields)) = (options.is_empty(), &mut written) {
                fields.insert("options".to_owned(), json!(options));
            }
            (written, id)
        }
    };
    if let (Some(id), Json::Object(fields)) = (id, &mut written) {
        fields.insert("id".to_owned(), json!(id));
    }
    written
}

/// The plural rules of a locale, cardinal (`1 file`) or ordinal (`1st`).
#[derive(Debug, Clone, Copy)]
pub struct PluralRules(lunarlight_messageformat::PluralRules);

impl PluralRules {
    /// The rules by which `locale` counts.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of the kind a locale is refused for.
    pub fn cardinal(locale: &str) -> Result<Self, Failure> {
        Ok(Self(lunarlight_messageformat::PluralRules::cardinal(
            &self::locale(locale)?,
        )))
    }

    /// The rules by which `locale` orders.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of the kind a locale is refused for.
    pub fn ordinal(locale: &str) -> Result<Self, Failure> {
        Ok(Self(lunarlight_messageformat::PluralRules::ordinal(
            &self::locale(locale)?,
        )))
    }

    /// The category of the number `number` writes as MF2 writes one, such
    /// as `one` or `other`: `1.0` is not `1`.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `not_a_number` where it writes none.
    pub fn category(&self, number: &str) -> Result<&'static str, Failure> {
        Ok(self.0.category(&read_number(number)?).name())
    }

    /// Its categories, each with the rule that chooses it, by name, as
    /// JSON.
    #[must_use]
    pub fn categories(&self) -> String {
        let categories: BTreeMap<&str, &str> = self
            .0
            .categories()
            .map(|(category, rule)| (category.name(), rule))
            .collect();
        written(&categories)
    }

    /// CLDR's samples of the numbers each category is for, by name, as
    /// JSON: `integers` and `decimals`, each as CLDR writes them, a number
    /// or a range `first~last`, and `more_integers` and `more_decimals`,
    /// whether CLDR's list goes on past them.
    #[must_use]
    pub fn samples(&self) -> String {
        let samples: BTreeMap<&str, Json> = self
            .0
            .samples()
            .map(|(category, samples)| {
                let answer = json!({
                    "integers": samples.integers.iter().map(Sample::to_string).collect::<Vec<_>>(),
                    "more_integers": samples.more_integers,
                    "decimals": samples.decimals.iter().map(Sample::to_string).collect::<Vec<_>>(),
                    "more_decimals": samples.more_decimals,
                });
                (category.name(), answer)
            })
            .collect();
        written(&samples)
    }
}

/// What a `Plural-Forms` field says: how many forms a language has, and
/// which of them a count takes.
///
/// A count and the value of an expression are 64-bit unsigned numbers,
/// which a JSON number does not hold, so both cross as decimal text.
#[derive(Debug, Clone)]
pub struct PluralForms(lunarlight_messageformat::PluralForms);

/// The failure of a header that cannot be read, with its one error under
/// `errors`: reading stops at the first.
fn unreadable(error: &lunarlight_messageformat::PluralFormsError) -> Failure {
    let errors = json!([{
        "kind": error.kind(),
        "start": error.span().start,
        "end": error.span().end,
    }]);
    Failure::new(error.kind(), error)
        .explained_by(error)
        .with("errors", errors)
}

/// The count `text` writes.
fn count(text: &str) -> Result<u64, Failure> {
    lunarlight_messageformat::PluralForms::count(text)
        .map_err(|refused| Failure::new(refused.kind(), refused))
}

fn names(categories: &[Category]) -> Vec<&'static str> {
    categories.iter().map(|category| category.name()).collect()
}

impl PluralForms {
    /// The value of a `Plural-Forms` field, `nplurals=N; plural=EXPR;`.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of the kind of the error, with it and its place under
    /// `errors` in its detail, where it cannot be read.
    pub fn parse(value: &str) -> Result<Self, Failure> {
        lunarlight_messageformat::PluralForms::parse(value)
            .map(Self)
            .map_err(|error| unreadable(&error))
    }

    /// The `Plural-Forms` of a PO header, the `msgstr` of the entry with an
    /// empty `msgid`, and nothing where it has none.
    ///
    /// # Errors
    ///
    /// As [`PluralForms::parse`], with its place in the header, and where
    /// the field is there twice.
    pub fn from_header(header: &str) -> Result<Option<Self>, Failure> {
        lunarlight_messageformat::PluralForms::from_header(header)
            .map(|found| found.map(Self))
            .map_err(|error| unreadable(&error))
    }

    /// How many forms the language has.
    #[must_use]
    pub fn nplurals(&self) -> usize {
        self.0.nplurals()
    }

    /// The value of the expression for `count`, both in decimal.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `not_a_count` where `count` is no count, in
    /// the words every language refuses it in, and of kind
    /// `division_by_zero` or `too_deep` where the expression has no value
    /// for it.
    pub fn evaluate(&self, count: &str) -> Result<String, Failure> {
        self.0
            .evaluate(self::count(count)?)
            .map(|value| value.to_string())
            .map_err(|error| Failure::new(error.kind(), error).explained_by(&error))
    }

    /// The form gettext takes for `count`, in decimal: the value of the
    /// expression, or the first form where it has none or the value is not
    /// below `nplurals`.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `not_a_count` where `count` is no count.
    pub fn form(&self, count: &str) -> Result<usize, Failure> {
        Ok(self.0.form(self::count(count)?))
    }

    /// How the forms go with the cardinal categories CLDR gives `locale`,
    /// as JSON: `forms`, the categories of each form; `names`, the category
    /// that names each form, or `null`; `findings`, where the header and
    /// CLDR disagree, each with its `kind` and what it is about; and
    /// `agrees`, whether there is none.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of the kind a locale is refused for.
    pub fn categories(&self, locale: &str) -> Result<String, Failure> {
        let mapping = self.0.categories(&self::locale(locale)?);
        let forms: Vec<Vec<&str>> = mapping.forms().iter().map(|form| names(form)).collect();
        let named: Vec<Option<&str>> = (0..forms.len())
            .map(|form| mapping.category(form).map(Category::name))
            .collect();
        let findings: Vec<Json> = mapping.findings().iter().map(form_finding).collect();
        Ok(written(&json!({
            "forms": forms,
            "names": named,
            "findings": findings,
            "agrees": mapping.agrees(),
        })))
    }

    /// The field as it is written back: `nplurals=N; plural=EXPR;`, with
    /// the parentheses C needs and no others.
    #[must_use]
    pub fn written(&self) -> String {
        self.0.to_string()
    }
}

/// A finding as the host is told it: its kind, and the fields of each kind
/// this build knows. A finding of another kind says its kind alone.
fn form_finding(finding: &FormFinding) -> Json {
    let mut written = serde_json::Map::new();
    let mut put = |name: &str, value: Json| {
        written.insert(name.to_owned(), value);
    };
    put("kind", json!(finding.name()));
    if let FormFinding::Unevaluable { count, error } = finding {
        put("count", json!(count.to_string()));
        put("error", json!(error.kind()));
    }
    if let FormFinding::OutOfRange { count, value } = finding {
        put("count", json!(count.to_string()));
        put("value", json!(value.to_string()));
    }
    if let FormFinding::UnusedForm { form } | FormFinding::SharedForm { form, .. } = finding {
        put("form", json!(form));
    }
    if let FormFinding::SharedForm { categories, .. } = finding {
        put("categories", json!(names(categories)));
    }
    if let FormFinding::SplitCategory { category, forms } = finding {
        put("category", json!(category.name()));
        put("forms", json!(forms));
    }
    Json::Object(written)
}

#[cfg(test)]
mod tests;
