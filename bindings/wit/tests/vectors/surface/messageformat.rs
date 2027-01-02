//! `messageformat`, over the component.

use std::collections::BTreeMap;

use lunarlight_bridge::messageformat as bridge;
use serde::Serialize;
use serde_json::{Map, Value, json};

use super::{Failure, Step, Task, failed, lean, typed, unsaid, whole, written};
use crate::caller::nightworksio::lunarlight::messageformat as wit;

impl From<wit::Failure> for Failure {
    fn from(failure: wit::Failure) -> Self {
        let (kind, faults) = match failure.kind {
            // The bridge names a message that cannot be read by its first
            // error, and says every error beside it.
            wit::Refusal::Unreadable(unreadable) => (json!(unreadable.kind), unreadable.faults),
            kind => (json!(kind), Vec::new()),
        };
        failed(&kind, failure.message, |_| json!({ "errors": faults }))
    }
}

fn syntax(name: &str) -> wit::Syntax {
    serde_json::from_value(name.into()).unwrap()
}

/// The object the bridge has of `options`, those of the option at `within`.
fn nested(options: &[wit::ValueOption], within: Option<u32>) -> Value {
    let own = (0_u32..)
        .zip(options)
        .filter(|(_, option)| option.within == within);
    own.map(|(place, option)| {
        let input = json!({ "value": option.value, "options": nested(options, Some(place)) });
        (option.name.clone(), input)
    })
    .collect()
}

/// The value `given` writes, where the world has a type for it: a number
/// that JSON writes as one is, as the world has it, its text.
fn valued(given: &Value) -> Option<wit::Value> {
    let given = if given.is_number() {
        json!({ "number": given.to_string() })
    } else {
        given.clone()
    };
    serde_json::from_value(given).ok()
}

/// The list the world has of `options`, the bridge's object of them.
fn listed(options: &Value, within: Option<u32>, list: &mut Vec<wit::ValueOption>) -> Option<()> {
    for (name, input) in options.as_object()? {
        let place = u32::try_from(list.len()).unwrap();
        let fields = input.as_object()?;
        if !fields
            .keys()
            .all(|name| name == "value" || name == "options")
        {
            return None;
        }
        let value = valued(&input["value"])?;
        list.push(wit::ValueOption {
            name: name.clone(),
            value,
            within,
        });
        if let Some(options) = fields.get("options") {
            listed(options, Some(place), list)?;
        }
    }
    Some(())
}

fn input(input: &wit::Input) -> Value {
    json!({ "value": input.value, "options": nested(&input.options, None) })
}

/// The question the bridge asks for `call`.
fn question(call: &wit::Call) -> Value {
    match call {
        wit::Call::Format(call) => json!({
            "port": "functions",
            "call": "format",
            "name": call.name,
            "locale": call.locale,
            "operand": call.operand.as_ref().map(input),
            "options": nested(&call.options, None),
            "variable": call.variable,
        }),
        wit::Call::Select(call) => json!({
            "port": "functions",
            "call": "select",
            "name": call.name,
            "value": input(&call.value),
            "keys": call.keys,
            "locale": call.locale,
        }),
    }
}

/// What a runner answers a call with, where the world has a type for it.
fn answered(answer: &Value, select: bool) -> Option<wit::Answer> {
    if let Some(kind) = answer.get("error") {
        return serde_json::from_value(kind.clone())
            .ok()
            .map(wit::Answer::Error);
    }
    let answer = &answer["ok"];
    if select {
        let mut selection = answer.clone();
        if selection.as_object()?.get("bad").is_none() {
            selection["bad"] = json!([]);
        }
        return whole(&selection.to_string(), &[]).map(wit::Answer::Selection);
    }
    if let Some(text) = answer.as_str() {
        return Some(wit::Answer::Resolved(wit::Resolved {
            value: wit::Value::Text(text.to_owned()),
            options: Vec::new(),
            text: Ok(text.to_owned()),
            direction: None,
            selects: false,
            errors: Vec::new(),
        }));
    }
    let fields = answer.as_object()?;
    let known = ["value", "options", "text", "direction", "selects", "errors"];
    if !fields.keys().all(|name| known.contains(&name.as_str())) {
        return None;
    }
    let field = |name: &str, default: Value| fields.get(name).cloned().unwrap_or(default);
    let mut options = Vec::new();
    let given = field("options", json!({}));
    listed(&given, None, &mut options)?;
    let text = match fields.get("text")? {
        Value::String(text) => Ok(text.clone()),
        Value::Object(stopped) if stopped.len() == 1 => {
            Err(serde_json::from_value(stopped.get("error")?.clone()).ok()?)
        }
        _ => return None,
    };
    Some(wit::Answer::Resolved(wit::Resolved {
        value: valued(&field("value", Value::Null))?,
        options,
        text,
        direction: serde_json::from_value(field("direction", Value::Null)).ok()?,
        selects: field("selects", json!(false)).as_bool()?,
        errors: serde_json::from_value(field("errors", json!([]))).ok()?,
    }))
}

/// `markup` as the bridge writes a part of `kind`.
fn marked(kind: &str, markup: &wit::Markup) -> Value {
    let options: BTreeMap<_, _> = markup.options.iter().cloned().collect();
    let options = (!options.is_empty()).then_some(options);
    lean(json!({ kind: markup.name, "id": markup.id, "options": options }))
}

fn part(part: &wit::Part) -> Value {
    match part {
        wit::Part::Text(text) => json!(text),
        wit::Part::Isolate(mark) => json!({ "isolate": mark }),
        wit::Part::Fallback(source) => json!({ "fallback": source }),
        wit::Part::Value(value) => lean(json!({
            "value": value.text,
            "id": value.id,
            "direction": value.direction,
        })),
        wit::Part::Open(markup) => marked("open", markup),
        wit::Part::Close(markup) => marked("close", markup),
        wit::Part::Standalone(markup) => marked("standalone", markup),
    }
}

fn formatting(step: wit::Formatting) -> Step<String> {
    match step {
        wit::Formatting::Done(done) => {
            let done = done.map(|done| {
                let parts: Vec<Value> = done.parts.iter().map(part).collect();
                json!({ "text": done.text, "parts": parts, "errors": done.errors }).to_string()
            });
            Step::Done(done.map_err(Failure::from))
        }
        wit::Formatting::Asks(asked) => {
            let call = asked.call();
            let select = matches!(call, wit::Call::Select(_));
            Step::Asks(Task::new(&question(&call), move |answer| {
                if let Some(answer) = answered(&answer, select) {
                    formatting(wit::Question::answer(asked, &answer))
                } else {
                    // The bridge refuses an answer of another shape as a
                    // request, which is all a vector asks of it.
                    unsaid("messageformat.answer");
                    let why = "a function answered what no type of the world says";
                    Step::Done(Err(Failure::new(Failure::REQUEST, why)))
                }
            }))
        }
    }
}

pub struct Message(wit::Message);

impl Message {
    pub fn parse(text: &str, name: &str) -> Result<Self, Failure> {
        Ok(Self(wit::Message::parse(text, syntax(name))?))
    }

    pub fn arguments(&self) -> String {
        let arguments: BTreeMap<_, _> = self.0.arguments().unwrap().into_iter().collect();
        written(&arguments)
    }

    pub fn check(&self, locale: &str) -> Result<String, Failure> {
        Ok(written(&self.0.check(locale)?))
    }

    pub fn compare(&self, source: &Self) -> String {
        written(&self.0.compare(&source.0).unwrap())
    }

    pub fn format(&self, request: &str) -> Step<String> {
        let mut given: Value = serde_json::from_str(request).unwrap();
        // JSON writes a number the world has as its text.
        for argument in given["arguments"]
            .as_object_mut()
            .into_iter()
            .flat_map(Map::values_mut)
        {
            if argument.is_number() {
                *argument = json!({ "number": argument.to_string() });
            }
        }
        formatting(
            self.0
                .format(&typed::<wit::Writing>(&given.to_string(), &[]).unwrap()),
        )
    }
}

/// `named`, each by its category, as an object.
fn by_category<T: Serialize>(named: Vec<(wit::Category, T)>) -> String {
    let named: Map<String, Value> = named
        .into_iter()
        .map(|(category, value)| (json!(category).as_str().unwrap().to_owned(), json!(value)))
        .collect();
    json!(named).to_string()
}

pub struct PluralRules(wit::PluralRules);

impl PluralRules {
    pub fn cardinal(locale: &str) -> Result<Self, Failure> {
        Ok(Self(wit::PluralRules::cardinal(locale)?))
    }

    pub fn ordinal(locale: &str) -> Result<Self, Failure> {
        Ok(Self(wit::PluralRules::ordinal(locale)?))
    }

    pub fn category(&self, number: &str) -> Result<Value, Failure> {
        Ok(json!(self.0.category(number)?))
    }

    pub fn samples(&self) -> String {
        let samples = self.0.samples().unwrap();
        assert_eq!(self.0.categories().unwrap().len(), samples.len());
        by_category(samples)
    }
}

pub struct PluralForms {
    forms: wit::PluralForms,
    written: String,
}

impl PluralForms {
    fn of(forms: wit::PluralForms) -> Self {
        let written = forms.written();
        Self { forms, written }
    }

    pub fn parse(value: &str) -> Result<Self, Failure> {
        Ok(Self::of(wit::PluralForms::parse(value)?))
    }

    pub fn from_header(header: &str) -> Result<Option<Self>, Failure> {
        Ok(wit::PluralForms::from_header(header)?.map(Self::of))
    }

    /// The count `count` writes, or the bridge's refusal of what is none.
    fn count(&self, count: &str) -> Result<u64, Failure> {
        // The digits alone: a sign before them is no count.
        let digits = count.bytes().all(|byte| byte.is_ascii_digit());
        count.parse().ok().filter(|_| digits).ok_or_else(|| {
            unsaid("messageformat.count");
            let here = bridge::PluralForms::parse(&self.written).unwrap();
            here.form(count).unwrap_err()
        })
    }

    pub fn evaluate(&self, count: &str) -> Result<String, Failure> {
        Ok(self.forms.evaluate(self.count(count)?)?.to_string())
    }

    pub fn form(&self, count: &str) -> Result<u32, Failure> {
        Ok(self.forms.form(self.count(count)?)?)
    }

    pub fn categories(&self, locale: &str) -> Result<String, Failure> {
        let mapping = self.forms.categories(locale)?;
        assert_eq!(
            mapping.forms.len(),
            usize::try_from(self.forms.nplurals()).unwrap()
        );
        Ok(written(&mapping))
    }

    pub fn written(&self) -> String {
        self.written.clone()
    }
}

/// The options `options` writes, where the world says them.
fn options(options: &str) -> Option<wit::PseudoOptions> {
    let read = typed(options, &[]);
    if read.is_none() {
        unsaid("messageformat.pseudo");
    }
    read
}

pub fn pseudo(text: &str, name: &str, asked: &str) -> Result<String, Failure> {
    match options(asked) {
        Some(asked) => Ok(wit::pseudo(text, syntax(name), &asked)?),
        None => bridge::pseudo(text, name, asked),
    }
}

pub fn pseudo_laravel(text: &str, asked: &str) -> Result<String, Failure> {
    match options(asked) {
        Some(asked) => Ok(wit::pseudo_laravel(text, &asked)?),
        None => bridge::pseudo_laravel(text, asked),
    }
}

pub fn pseudo_keeping(text: &str, keep: &str, asked: &str) -> Result<String, Failure> {
    match (ranges(keep), options(asked)) {
        (Some(ranges), Some(asked)) => Ok(wit::pseudo_keeping(text, &ranges, &asked)?),
        _ => bridge::pseudo_keeping(text, keep, asked),
    }
}

/// The ranges `keep` writes, where the world says them: places that fit in
/// a `u32`.
fn ranges(keep: &str) -> Option<Vec<(u32, u32)>> {
    let ranges = typed(keep, &[]);
    if ranges.is_none() {
        unsaid("messageformat.pseudo");
    }
    ranges
}

pub fn pseudo_write_keeping(
    text: &str,
    name: &str,
    keep: &str,
    asked: &str,
) -> Result<String, Failure> {
    match (ranges(keep), options(asked)) {
        (Some(ranges), Some(asked)) => Ok(wit::pseudo_write_keeping(
            text,
            syntax(name),
            &ranges,
            &asked,
        )?),
        _ => bridge::pseudo_write_keeping(text, name, keep, asked),
    }
}

pub fn pseudo_laravel_keeping(text: &str, keep: &str, asked: &str) -> Result<String, Failure> {
    match (ranges(keep), options(asked)) {
        (Some(ranges), Some(asked)) => Ok(wit::pseudo_laravel_keeping(text, &ranges, &asked)?),
        _ => bridge::pseudo_laravel_keeping(text, keep, asked),
    }
}

/// A refusal of a message that can be read is of its own kind, not of an
/// unreadable message with no error.
#[test]
fn a_refusal_with_no_error_of_the_message_is_of_its_own_kind() {
    let accented = wit::PseudoOptions::Preset(wit::Preset::Accented);
    let refused = wit::pseudo_keeping("Hi", &[(5, 9)], &accented).unwrap_err();
    assert!(matches!(refused.kind, wit::Refusal::KeepOutOfPlace));
}

#[test]
fn a_number_is_written_as_the_engine_writes_it() {
    assert_eq!(wit::number("1e3").unwrap(), "1000");
    assert!(matches!(
        wit::number("x").unwrap_err().kind,
        wit::Refusal::NotANumber
    ));
}
