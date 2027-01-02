//! Translated messages, the plural rules and `Plural-Forms`.

use std::collections::BTreeMap;

use lunarlight_bridge::{Failure as Failed, Step, Task, messageformat};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value as Json, json};

use crate::Component;
use crate::bindings::exports::nightworksio::lunarlight::messageformat::{
    Answer as Answered, Argument, Call, Category, Failure, Fault, Finding, FormatCall, Formatted,
    Formatting, Guest, GuestMessage, GuestPluralForms, GuestPluralRules, GuestQuestion, Input,
    Mapping, Markup, Message, MessageBorrow, Part, PluralForms, PluralRules, PseudoOptions,
    Question, Refusal, Resolved, Sample, SelectCall, Syntax, Unreadable, ValueOption, Writing,
    WrittenValue,
};
use crate::crossing::{
    Answer, MOST_DEPTH, Request, answered, counted, kind, length, quiet, unread,
};

impl From<Failed> for Failure {
    fn from(failure: Failed) -> Self {
        // The kinds of an error of a message are the message's, each beside
        // its place in `faults`. Errors that cannot be read are a fault of
        // the component's.
        let faults = failure
            .detail
            .get("errors")
            .cloned()
            .map(read::<Vec<Fault>>);
        let kind = match faults {
            Some(Ok(faults)) if !faults.is_empty() => Refusal::Unreadable(Unreadable {
                kind: failure.kind.to_owned(),
                faults,
            }),
            Some(Err(_)) => Refusal::Unanswered,
            None | Some(Ok(_)) => kind(&failure, None, Refusal::Other),
        };
        Self {
            kind,
            said: crate::said::of(&failure),
            message: failure.message,
        }
    }
}

/// `value` as a type of the world.
fn read<T: DeserializeOwned>(value: Json) -> Result<T, Failed> {
    serde_json::from_value(value).map_err(|_| unread())
}

/// The name of `syntax`, as the bridge takes it.
const fn name(syntax: Syntax) -> &'static str {
    match syntax {
        Syntax::Mf1 => "mf1",
        Syntax::Mf2 => "mf2",
    }
}

/// The list the world has of `options`, the bridge's object of them, each
/// with options of its own: every option after the one it is an option of,
/// which `within` names. The bridge wrote them with a call for each level,
/// so there is room for one here.
fn listed(options: Json, within: Option<u32>, list: &mut Vec<ValueOption>) -> Result<(), Failed> {
    let options: BTreeMap<String, Map<String, Json>> = read(options)?;
    for (name, mut option) in options {
        let place = counted(list.len());
        list.push(ValueOption {
            name,
            value: read(option.remove("value").unwrap_or_default())?,
            within,
        });
        if let Some(own) = option.remove("options") {
            listed(own, Some(place), list)?;
        }
    }
    Ok(())
}

/// The bridge's object of `options`, a list of the world's.
///
/// # Errors
///
/// A [`Failed`] of kind `request` where an option names one that is not
/// before it, which would be an option of itself, where options are of one
/// another deeper than is read, and where two of one value have one name.
fn nested(options: &[ValueOption]) -> Result<Json, Failed> {
    let refused = |why: &str| Failed::new(Failed::REQUEST, why);
    let misplaced = || refused("an option is of the value, or of an option before it");
    // How deep each option is, so none is built that is deeper than is read.
    let mut depths: Vec<usize> = Vec::with_capacity(options.len());
    for option in options {
        let depth = match option.within {
            None => 0,
            Some(within) => {
                let holder = depths.get(length(within)).ok_or_else(misplaced)?;
                holder.saturating_add(1)
            }
        };
        if depth > MOST_DEPTH {
            return Err(refused("the options are deeper than they are read"));
        }
        depths.push(depth);
    }
    let mut own: Vec<Map<String, Json>> = vec![Map::new(); options.len()];
    let mut outer = Map::new();
    for (place, option) in options.iter().enumerate().rev() {
        let inner = own.get_mut(place).map(std::mem::take).unwrap_or_default();
        let input = json!({ "value": Request::of(&option.value)?.json, "options": inner });
        let holder = match option.within {
            None => &mut outer,
            Some(within) => own.get_mut(length(within)).ok_or_else(misplaced)?,
        };
        if holder.insert(option.name.clone(), input).is_some() {
            return Err(refused("an option is given twice"));
        }
    }
    Ok(Json::Object(outer))
}

/// The input `value` is, `{ "value", "options" }`.
fn input(value: Json) -> Result<Input, Failed> {
    let mut fields: Map<String, Json> = read(value)?;
    let mut options = Vec::new();
    listed(
        fields.remove("options").unwrap_or_else(|| json!({})),
        None,
        &mut options,
    )?;
    Ok(Input {
        value: read(fields.remove("value").unwrap_or_default())?,
        options,
    })
}

/// The part `part` is: a text, or an object named by what it is.
fn part(part: Json) -> Result<Part, Failed> {
    let mut fields = match part {
        Json::String(text) => return Ok(Part::Text(text)),
        other => read::<Map<String, Json>>(other)?,
    };
    let mut taken = |name: &str| fields.remove(name);
    if let Some(mark) = taken("isolate") {
        return Ok(Part::Isolate(read(mark)?));
    }
    if let Some(source) = taken("fallback") {
        return Ok(Part::Fallback(read(source)?));
    }
    let id = read(taken("id").unwrap_or_default())?;
    if let Some(text) = taken("value") {
        return Ok(Part::Value(WrittenValue {
            text: read(text)?,
            id,
            direction: read(taken("direction").unwrap_or_default())?,
        }));
    }
    let options: BTreeMap<String, String> = read(taken("options").unwrap_or_else(|| json!({})))?;
    let options = options.into_iter().collect();
    let (name, made): (Json, fn(Markup) -> Part) = if let Some(name) = taken("open") {
        (name, Part::Open)
    } else if let Some(name) = taken("close") {
        (name, Part::Close)
    } else {
        // Neither is there where the part is of a kind the world has no case
        // for, and its name is then none.
        (taken("standalone").unwrap_or_default(), Part::Standalone)
    };
    let name = read(name)?;
    Ok(made(Markup { name, id, options }))
}

/// What a message was written as.
fn formatted(answer: &str) -> Result<Formatted, Failed> {
    let mut answer = Answer::of(answer)?;
    let parts: Vec<Json> = answer.field("parts")?;
    Ok(Formatted {
        text: answer.field("text")?,
        parts: parts.into_iter().map(part).collect::<Result<_, _>>()?,
        errors: answer.field("errors")?,
    })
}

/// A question to a function of the application's.
pub struct Calling {
    task: Task<String>,
    call: Call,
}

/// The call the question of `task` is.
fn call(task: &Task<String>) -> Result<Call, Failed> {
    let mut question = Answer::of(task.question())?;
    let asked: String = question.field("call")?;
    if asked == "select" {
        return Ok(Call::Select(SelectCall {
            name: question.field("name")?,
            value: input(question.field("value")?)?,
            keys: question.field("keys")?,
            locale: question.field("locale")?,
        }));
    }
    let operand: Option<Json> = question.field("operand")?;
    let mut options = Vec::new();
    listed(question.field("options")?, None, &mut options)?;
    Ok(Call::Format(FormatCall {
        name: question.field("name")?,
        locale: question.field("locale")?,
        operand: operand.map(input).transpose()?,
        options,
        variable: question.field("variable")?,
    }))
}

/// What `step` of writing a message comes to.
fn formatting(step: Step<String>) -> Formatting {
    let done = match step {
        Step::Done(done) => done.and_then(|done| formatted(&done)),
        Step::Asks(task) => match call(&task) {
            Ok(call) => return Formatting::Asks(Question::new(Calling { task, call })),
            Err(failure) => Err(failure),
        },
    };
    Formatting::Done(done.map_err(Failure::from))
}

/// `resolved` as the bridge reads one.
fn resolution(resolved: &Resolved) -> Result<Json, Failed> {
    let mut answer = json!({
        "value": Request::of(&resolved.value)?.json,
        "options": nested(&resolved.options)?,
        "text": match &resolved.text {
            Ok(text) => json!(text),
            Err(fault) => json!({ "error": fault }),
        },
        "selects": resolved.selects,
        "errors": resolved.errors,
    });
    if let (Some(direction), Json::Object(fields)) = (resolved.direction, &mut answer) {
        fields.insert("direction".to_owned(), json!(direction));
    }
    Ok(answer)
}

/// What a function answered, as the bridge's question loop reads it.
fn ported(answer: Answered) -> Result<Json, Failed> {
    Ok(match answer {
        Answered::Resolved(resolved) => json!({ "ok": resolution(&resolved)? }),
        Answered::Selection(selection) => json!({ "ok": selection }),
        Answered::Error(fault) => json!({ "error": fault }),
    })
}

impl GuestQuestion for Calling {
    fn call(&self) -> Call {
        self.call.clone()
    }

    fn answer(question: Question, answer: Answered) -> Formatting {
        let Self { task, .. } = question.into_inner();
        match ported(answer) {
            Ok(answer) => formatting(task.answer(&answer.to_string())),
            Err(failure) => Formatting::Done(Err(failure.into())),
        }
    }
}

/// A message.
pub struct Written(messageformat::Message);

impl GuestMessage for Written {
    fn parse(text: String, syntax: Syntax) -> Result<Message, Failure> {
        quiet();
        let message = messageformat::Message::parse(&text, name(syntax))?;
        Ok(Message::new(Self(message)))
    }

    fn arguments(&self) -> Result<Vec<(String, Argument)>, Failure> {
        let arguments: BTreeMap<String, Argument> = answered(&self.0.arguments())?;
        Ok(arguments.into_iter().collect())
    }

    fn check(&self, locale: String) -> Result<Vec<Finding>, Failure> {
        Ok(answered(&self.0.check(&locale)?)?)
    }

    fn compare(&self, source: MessageBorrow<'_>) -> Result<Vec<Finding>, Failure> {
        Ok(answered(&self.0.compare(&source.get::<Self>().0))?)
    }

    fn format(&self, writing: Writing) -> Formatting {
        match Request::of(&writing) {
            Ok(request) => formatting(self.0.format(&request.text())),
            Err(failure) => Formatting::Done(Err(failure.into())),
        }
    }
}

/// The plural rules of a locale.
pub struct Counted(messageformat::PluralRules);

/// What `written`, an object by the name of a category, says of each.
///
/// # Errors
///
/// A [`Failed`] of kind `unanswered` where it is of another shape, or
/// names a category the world has no case for.
fn by_category<T: DeserializeOwned>(written: &str) -> Result<Vec<(Category, T)>, Failed> {
    let named: BTreeMap<String, T> = answered(written)?;
    named
        .into_iter()
        .map(|(name, value)| Ok((read(name.into())?, value)))
        .collect()
}

impl GuestPluralRules for Counted {
    fn cardinal(locale: String) -> Result<PluralRules, Failure> {
        quiet();
        let rules = messageformat::PluralRules::cardinal(&locale)?;
        Ok(PluralRules::new(Self(rules)))
    }

    fn ordinal(locale: String) -> Result<PluralRules, Failure> {
        quiet();
        let rules = messageformat::PluralRules::ordinal(&locale)?;
        Ok(PluralRules::new(Self(rules)))
    }

    fn category(&self, number: String) -> Result<Category, Failure> {
        Ok(read(self.0.category(&number)?.into())?)
    }

    fn categories(&self) -> Result<Vec<(Category, String)>, Failure> {
        Ok(by_category(&self.0.categories())?)
    }

    fn samples(&self) -> Result<Vec<(Category, Sample)>, Failure> {
        Ok(by_category(&self.0.samples())?)
    }
}

/// A `Plural-Forms` field.
pub struct Formed(messageformat::PluralForms);

impl GuestPluralForms for Formed {
    fn parse(value: String) -> Result<PluralForms, Failure> {
        quiet();
        let forms = messageformat::PluralForms::parse(&value)?;
        Ok(PluralForms::new(Self(forms)))
    }

    fn from_header(header: String) -> Result<Option<PluralForms>, Failure> {
        quiet();
        let forms = messageformat::PluralForms::from_header(&header)?;
        Ok(forms.map(|forms| PluralForms::new(Self(forms))))
    }

    fn nplurals(&self) -> u32 {
        counted(self.0.nplurals())
    }

    fn evaluate(&self, count: u64) -> Result<u64, Failure> {
        Ok(answered(&self.0.evaluate(&count.to_string())?)?)
    }

    fn form(&self, count: u64) -> Result<u32, Failure> {
        Ok(counted(self.0.form(&count.to_string())?))
    }

    fn categories(&self, locale: String) -> Result<Mapping, Failure> {
        Ok(answered(&self.0.categories(&locale)?)?)
    }

    fn written(&self) -> String {
        self.0.written()
    }
}

impl Guest for Component {
    type Message = Written;
    type PluralForms = Formed;
    type PluralRules = Counted;
    type Question = Calling;

    fn number(text: String) -> Result<String, Failure> {
        quiet();
        Ok(messageformat::number(&text)?)
    }

    fn pseudo(text: String, syntax: Syntax, options: PseudoOptions) -> Result<String, Failure> {
        let options = Request::of(&options)?.text();
        Ok(messageformat::pseudo(&text, name(syntax), &options)?)
    }

    fn pseudo_laravel(text: String, options: PseudoOptions) -> Result<String, Failure> {
        let options = Request::of(&options)?.text();
        Ok(messageformat::pseudo_laravel(&text, &options)?)
    }

    fn pseudo_keeping(
        text: String,
        keep: Vec<(u32, u32)>,
        options: PseudoOptions,
    ) -> Result<String, Failure> {
        let keep = Request::of(&keep)?.text();
        let options = Request::of(&options)?.text();
        Ok(messageformat::pseudo_keeping(&text, &keep, &options)?)
    }

    fn pseudo_write_keeping(
        text: String,
        syntax: Syntax,
        keep: Vec<(u32, u32)>,
        options: PseudoOptions,
    ) -> Result<String, Failure> {
        let keep = Request::of(&keep)?.text();
        let options = Request::of(&options)?.text();
        let written = messageformat::pseudo_write_keeping(&text, name(syntax), &keep, &options)?;
        Ok(written)
    }

    fn pseudo_laravel_keeping(
        text: String,
        keep: Vec<(u32, u32)>,
        options: PseudoOptions,
    ) -> Result<String, Failure> {
        let keep = Request::of(&keep)?.text();
        let options = Request::of(&options)?.text();
        Ok(messageformat::pseudo_laravel_keeping(
            &text, &keep, &options,
        )?)
    }
}
