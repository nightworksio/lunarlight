//! `Lunarlight\MessageFormat\…`: reading, checking and writing translated
//! messages, over the bridge's `messageformat`.
//!
//! The classes follow the engine's own API, in the shape the extension gives
//! every component: a `Message` is read once and then asked about, a `Formatter`
//! writes it for a locale, and what the engine answers in a struct is an
//! array with the names of the struct's fields. A place is the first byte of the message in
//! UTF-8, and the one after the last, as in the vectors.
//!
//! An application's own functions are given by their names, each a
//! `MessageFunction` or a callable (`function`). A number is a `Number`, so
//! that `1.0` stays `1.0` on its way through PHP. The engine asks each call
//! through the bridge's question loop, and the function answers it; what a
//! function throws that is no `FunctionError`, or answers that is none of
//! what it may answer, is thrown from `format`, and no function is asked
//! anything more.
//!
//! A message that cannot be read is an `Unreadable`, an
//! `InvalidArgumentException` with every error, and an expression of gettext
//! that has no value for a count an `Unevaluable`, a `RuntimeException` of
//! its kind: only the extension makes either.
//!
//! A `Pseudo` writes a message as a pseudo-localised one of the same syntax.

mod function;
mod gettext;
mod pseudo;
mod samples;

use std::collections::BTreeMap;

use ext_php_rs::boxed::ZBox;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendClassObject, ZendHashTable, Zval};
use lunarlight_bridge::messageformat as bridge;
use lunarlight_bridge::{Failure, Step};
use serde_json::{Map, Value as Json, json};

use crate::entries::invalid_argument_exception;
use crate::failure::{refused, value_error};
use crate::thrown::{Made, made_by_factories};
use crate::{bridged, failure};

pub(crate) use function::startup;

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .class::<Number>()
        .class::<function::FunctionError>()
        .class::<Message>()
        .class::<Formatter>()
        .class::<Formatted>()
        .class::<PluralRules>()
        .class::<gettext::PluralForms>()
        .class::<Unreadable>()
        .class::<gettext::Unevaluable>()
        .class::<pseudo::Pseudo>()
        .class::<pseudo::PseudoRefused>()
        .class::<samples::Samples>()
        .class::<samples::Sample>()
}

/// The syntax a message is read in unless another is named.
const MF2: &str = "mf2";

/// What a message the bridge does not write is refused with.
const UNWRITTEN: &str = "the message cannot be written";

/// Why: a function was asked for by a name none was given by.
const UNASKED: &str = "a function was asked for by a name none was given by";

/// Why: the bridge refused a request the extension wrote.
const REFUSED: &str = "the bridge refused the request it was handed";

/// A number as MF2 writes it, without the rounding of a float.
#[php_class]
#[php(name = "Lunarlight\\MessageFormat\\Number")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone)]
pub struct Number(String);

#[php_impl]
impl Number {
    /// The number `text` writes, as in `-1.5` or `1e6`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `text` is no number, or not one this small.
    #[php(sensitive(text))]
    pub fn __construct(text: &str) -> Result<Self, PhpException> {
        bridge::number(text)
            .map(Self)
            .map_err(|_| value_error(format!("{text} is not a number")))
    }

    /// The number `text` writes, as `new Number($text)` reads it.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `text` is no number, or not one this small.
    #[php(sensitive(text))]
    pub fn of(text: &str) -> Result<Self, PhpException> {
        Self::__construct(text)
    }

    /// The number, as it is written.
    pub fn __to_string(&self) -> String {
        self.0.clone()
    }
}

/// The text of the number `number`, a float, as the engine reads a float:
/// the shortest number that is it. Infinity is no number here.
fn float(number: f64) -> Result<String, PhpException> {
    bridge::number(&number.to_string())
        .map_err(|_| value_error(format!("{number} is not a number a message is given")))
}

/// A value as a message is given it.
enum Given {
    /// A number, as MF2 writes it.
    Number(String),
    Text(String),
    List(Vec<String>),
}

impl Given {
    /// `value` as a message is given it: an `int`, a `float` or a `Number`
    /// is a number, a string is text, and a list of strings is a list.
    fn of(value: &Zval) -> Result<Self, PhpException> {
        if let Some(number) = value.long() {
            return Ok(Self::Number(number.to_string()));
        }
        if let Some(number) = value.double() {
            return float(number).map(Self::Number);
        }
        if let Some(text) = value.str() {
            return Ok(Self::Text(text.to_owned()));
        }
        if let Some(number) = value.extract::<ClassRef<Number>>() {
            return Ok(Self::Number(number.0.clone()));
        }
        if let Some(list) = value.array() {
            return texts(list).map(Self::List);
        }
        Err(failure::type_error(
            "a value of a message is an int, a float, a string, a Number or a list of strings",
        ))
    }

    /// The value as the bridge reads one.
    fn json(self) -> Json {
        match self {
            Self::Number(number) => json!({ "number": number }),
            Self::Text(text) => json!(text),
            Self::List(texts) => json!(texts),
        }
    }
}

/// `value` as the bridge reads a value a message is given.
fn given(value: &Zval) -> Result<Json, PhpException> {
    Given::of(value).map(Given::json)
}

/// A value the bridge handed out, in PHP: a number, which it hands out as
/// `{ "number" }`, is a `Number`, and text and a list are as JSON reads
/// them.
fn written(value: &Json) -> Result<Zval, PhpException> {
    match value.get("number").and_then(Json::as_str) {
        Some(number) => ZendClassObject::new(Number(number.to_owned()))
            .into_zval(false)
            .map_err(PhpException::from),
        None => bridged::php(value),
    }
}

/// A message that was read, and has nothing wrong with it.
#[php_class]
#[php(name = "Lunarlight\\MessageFormat\\Message")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Message(bridge::Message);

#[php_impl]
impl Message {
    /// The longest message that is read, in bytes.
    const MOST_BYTES: i64 = 65_536;

    /// How deep messages within a message are nested, at most.
    const MOST_DEPTH: i64 = 32;

    /// The message `text` writes, in `syntax`: `mf1` or `mf2`.
    ///
    /// # Errors
    ///
    /// An `Unreadable`, with every error, where the message has one, and a
    /// `ValueError` for another syntax.
    #[php(defaults(syntax = MF2))]
    #[php(sensitive(text))]
    pub fn parse(text: &str, syntax: &str) -> Result<Self, PhpException> {
        bridge::Message::parse(text, syntax)
            .map(Self)
            .map_err(|failure| unreadable(&failure))
    }

    /// Its arguments, by name: `['kinds' => […], 'start' => …, 'end' => …]`,
    /// the kinds of value it takes them for and the first place of each.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the arrays.
    pub fn arguments(&self) -> Result<Zval, PhpException> {
        bridged::answer(&self.0.arguments())
    }

    /// What someone should look at in it, written for `locale`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `locale` is no language tag.
    pub fn check(&self, locale: &str) -> Result<Zval, PhpException> {
        bridged::answer(&self.0.check(locale).map_err(|failure| refused(&failure))?)
    }

    /// What someone should look at in it, as a translation of `source`.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the arrays.
    pub fn compare(&self, source: &Message) -> Result<Zval, PhpException> {
        bridged::answer(&self.0.compare(&source.0))
    }
}

/// A message that cannot be read. Its message names the first error, and
/// its `errors` every one. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\MessageFormat\\Unreadable")]
#[php(extends(ce = invalid_argument_exception, stub = "\\InvalidArgumentException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Unreadable {
    errors: Json,
}

#[php_impl]
impl Unreadable {
    /// Every error, each `['kind' => …, 'start' => …, 'end' => …]`, its
    /// place the first byte of the message in UTF-8 and the one after the
    /// last.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the arrays.
    #[php(getter)]
    pub fn get_errors(&self) -> Result<Zval, PhpException> {
        bridged::php(&self.errors)
    }
}

/// The `Unreadable` of `failure`, with the errors under `errors` in its
/// detail, or the `ValueError` of one that names no error: a syntax there
/// is not.
fn unreadable(failure: &Failure) -> PhpException {
    let Some(errors) = failure.detail.get("errors") else {
        return refused(failure);
    };
    let errors = errors.clone();
    Made::new(Unreadable { errors }, failure.message.clone()).thrown()
}

/// Writes messages for a locale.
#[php_class]
#[php(name = "Lunarlight\\MessageFormat\\Formatter")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Formatter {
    locale: String,
    isolate: Option<bool>,
    functions: BTreeMap<String, Zval>,
}

#[php_impl]
impl Formatter {
    /// How many bytes of values are written before the rest are left out.
    const MOST_BYTES: i64 = 1_048_576;

    /// How many times one message calls the application's functions: a
    /// call past it is not made, and is a `too_many_calls` error.
    const MOST_CALLS: i64 = 64;

    /// A formatter for `locale`. With `isolate`, the characters are written
    /// that keep the direction of a value from moving the text around it;
    /// where it is `null` they are, in MF2 and not in MF1. `functions` are
    /// the application's own, by their names: each a `MessageFunction`, or
    /// a callable that only formats.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `locale` is no language tag, and a `TypeError`
    /// where a function is neither.
    pub fn __construct(
        locale: &str,
        isolate: Option<bool>,
        functions: Option<&ZendHashTable>,
    ) -> Result<Self, PhpException> {
        let mut named = BTreeMap::new();
        for (name, function) in functions.into_iter().flat_map(ZendHashTable::iter) {
            named.insert(name.to_string(), function::of(function)?);
        }
        // The locale is read here, as every message is written for it: the
        // tag of the plural rules is the tag a message is written for.
        bridge::PluralRules::cardinal(locale).map_err(|failure| refused(&failure))?;
        Ok(Self {
            locale: locale.to_owned(),
            isolate,
            functions: named,
        })
    }

    /// `message`, written with `arguments`, its values by name.
    ///
    /// # Errors
    ///
    /// A `TypeError` or a `ValueError` where a value is none a message takes,
    /// and whatever the functions threw.
    #[php(sensitive(arguments))]
    pub fn format(
        &self,
        message: &Message,
        arguments: Option<&ZendHashTable>,
    ) -> Result<Formatted, PhpException> {
        let mut given = Map::new();
        for (name, value) in arguments.into_iter().flat_map(ZendHashTable::iter) {
            given.insert(name.to_string(), self::given(value)?);
        }
        let mut request = json!({
            "locale": self.locale,
            "arguments": given,
            "functions": self.functions.keys().collect::<Vec<_>>(),
        });
        if let (Some(isolate), Json::Object(fields)) = (self.isolate, &mut request) {
            fields.insert("isolate".to_owned(), json!(isolate));
        }
        let mut step = message.0.format(&request.to_string());
        loop {
            match step {
                // A request the extension wrote, of a locale it read and of
                // values it checked, is one the bridge writes. So the
                // `Error` is made before it is known to be needed, as a
                // closure for it would be code no message runs.
                Step::Done(done) => {
                    let unwritten = failure::failed(UNWRITTEN, REFUSED);
                    let answer = done.or(Err(unwritten))?;
                    return Formatted::read(&answer);
                }
                Step::Asks(task) => {
                    let answer = self.answer(task.question())?;
                    step = task.answer(&answer);
                }
            }
        }
    }
}

impl Formatter {
    /// The answer to `question`, a call of one of the application's
    /// functions, as the function gives it.
    ///
    /// # Errors
    ///
    /// Whatever the function throws that is no `FunctionError`, and a
    /// `TypeError` or a `ValueError` where what it answers is none of what a
    /// function answers.
    fn answer(&self, question: &str) -> Result<String, PhpException> {
        let question = bridged::read(question)?;
        let name = question.get("name").and_then(Json::as_str).unwrap_or("");
        // The bridge asks only of the names the request lists, so the
        // `Error` is made before it is known to be needed, as a closure for
        // it would be code no question runs.
        let unasked = failure::failed(UNWRITTEN, UNASKED);
        let function = self.functions.get(name).ok_or(unasked)?;
        function::answer(function, &question)
    }
}

/// The strings of `list`: a list, or an array whose keys are all integers,
/// read in its order, so that what `array_filter` leaves is one. An array
/// with a string key, such as `['number' => '1']`, is a map, as it is in
/// every other language, and is refused rather than read as its values.
fn texts(list: &ZendHashTable) -> Result<Vec<String>, PhpException> {
    let texts = list.values().map(|text| text.str().map(str::to_owned));
    let texts = list
        .has_numerical_keys()
        .then(|| texts.collect::<Option<_>>());
    texts
        .flatten()
        .ok_or_else(|| failure::type_error("a list of strings was expected"))
}

/// A message that was written: its text, its parts and what was wrong.
#[php_class]
#[php(name = "Lunarlight\\MessageFormat\\Formatted")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Formatted {
    text: String,
    parts: Json,
    errors: Json,
}

impl Formatted {
    /// What the bridge answered, `{ "text", "parts", "errors" }`.
    fn read(answer: &str) -> Result<Self, PhpException> {
        let mut answer = bridged::read(answer)?;
        let mut take = |name: &str| answer.get_mut(name).map(Json::take).unwrap_or_default();
        let (text, parts, errors) = (take("text"), take("parts"), take("errors"));
        Ok(Self {
            text: text.as_str().unwrap_or_default().to_owned(),
            parts,
            errors,
        })
    }
}

#[php_impl]
impl Formatted {
    /// Its text: all its parts together.
    pub fn __to_string(&self) -> String {
        self.text.clone()
    }

    /// Its parts. Text is a string, and every other part an array with one
    /// of `value`, `isolate`, `fallback`, `open`, `close` and `standalone`,
    /// and where there are any its `id`, `direction` and `options`.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the arrays.
    pub fn parts(&self) -> Result<Zval, PhpException> {
        bridged::php(&self.parts)
    }

    /// What was wrong: `['kind' => …, 'start' => …, 'end' => …]` each.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the arrays.
    pub fn errors(&self) -> Result<Zval, PhpException> {
        bridged::php(&self.errors)
    }
}

/// The categories of plural rules, in the order CLDR writes them.
const CATEGORIES: [&str; 6] = ["zero", "one", "two", "few", "many", "other"];

/// The plural rules of a locale, cardinal (`1 file`) or ordinal (`1st`).
#[php_class]
#[php(name = "Lunarlight\\MessageFormat\\PluralRules")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct PluralRules(bridge::PluralRules);

#[php_impl]
impl PluralRules {
    /// The rules by which `locale` counts.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `locale` is no language tag.
    pub fn cardinal(locale: &str) -> Result<Self, PhpException> {
        bridge::PluralRules::cardinal(locale)
            .map(Self)
            .map_err(|failure| refused(&failure))
    }

    /// The rules by which `locale` orders.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `locale` is no language tag.
    pub fn ordinal(locale: &str) -> Result<Self, PhpException> {
        bridge::PluralRules::ordinal(locale)
            .map(Self)
            .map_err(|failure| refused(&failure))
    }

    /// The category of `number`, such as `one` or `other`. A string is read
    /// as MF2 writes a number, so `1.0` is not `1`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `number` is none.
    #[php(sensitive(number))]
    pub fn category(&self, number: &Zval) -> Result<&'static str, PhpException> {
        let text = match Given::of(number)? {
            Given::Number(text) | Given::Text(text) => text,
            Given::List(_) => return Err(failure::type_error("a number was expected")),
        };
        self.0
            .category(&text)
            .map_err(|_| value_error(format!("{text} is not a number")))
    }

    /// Its categories, each with the rule that chooses it, by name, in the
    /// order CLDR writes them.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the array.
    pub fn categories(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let rules = bridged::read(&self.0.categories())?;
        let mut categories = ZendHashTable::new();
        for category in CATEGORIES {
            if let Some(rule) = rules.get(category).and_then(Json::as_str) {
                categories.insert(category, rule)?;
            }
        }
        Ok(categories)
    }

    /// CLDR's samples of the numbers each category is for, by name, in the
    /// order CLDR writes the categories, so that an editor can show them
    /// beside the field of each: `one` in Russian is for 1, 21, 31 and more.
    ///
    /// # Errors
    ///
    /// None in practice: the bridge answers the samples it writes.
    pub fn samples(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let samples = bridged::read(&self.0.samples())?;
        let mut ordered = ZendHashTable::new();
        for category in CATEGORIES {
            if let Some(samples) = samples.get(category) {
                ordered.insert(category, samples::Samples::read(samples)?)?;
            }
        }
        Ok(ordered)
    }
}
