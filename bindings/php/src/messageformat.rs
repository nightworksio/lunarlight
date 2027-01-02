//! `Lunarlight\MessageFormat\…`: reading, checking and writing translated
//! messages, over the crate.
//!
//! The classes follow the engine's own API, in the shape the extension gives
//! every component: a `Message` is read once and then asked about, a `Formatter`
//! writes it for a locale, and what the engine answers in a struct is an
//! array with the names of the struct's fields. A place is the first byte of the message in
//! UTF-8, and the one after the last, as in the vectors.
//!
//! An application's own functions are given by their names, each a
//! `MessageFunction` or a callable (`function`). A number is a `Number`, so
//! that `1.0` stays `1.0` on its way through PHP. The crate calls each
//! function as it calls one of its own, and the function answers it; what a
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

mod answer;
mod function;
mod gettext;
mod pseudo;
mod samples;
mod unreadable;

use std::collections::BTreeMap;
use std::ops::Range;

use ext_php_rs::boxed::ZBox;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendClassObject, ZendHashTable, Zval};
use lunarlight_locale::Tag;
use lunarlight_messageformat::{Arguments, Finding, FormattedPart, MessageError, Syntax, Value};

use crate::failure::{self, value_error};
use crate::identity::Classes;
use crate::number::whole;

pub(crate) use function::startup;
pub(crate) use unreadable::Unreadable;

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .identity_class::<Number>()
        .identity_class::<function::FunctionError>()
        .identity_class::<Message>()
        .identity_class::<Formatter>()
        .identity_class::<Formatted>()
        .identity_class::<PluralRules>()
        .identity_class::<gettext::PluralForms>()
        .identity_class::<Unreadable>()
        .identity_class::<gettext::Unevaluable>()
        .identity_class::<pseudo::Pseudo>()
        .identity_class::<pseudo::PseudoRefused>()
        .identity_class::<samples::Samples>()
        .identity_class::<samples::Sample>()
}

/// The syntax a message is read in unless another is named.
const MF2: &str = "mf2";

/// The syntax named `name`: `mf1` or `mf2`.
///
/// # Errors
///
/// A `ValueError` for another, in the words every language refuses it in.
fn syntax(name: &str) -> Result<Syntax, PhpException> {
    match name {
        "mf1" => Ok(Syntax::One),
        "mf2" => Ok(Syntax::Two),
        other => Err(value_error(format!(
            "{other} is no syntax; it is mf1 or mf2"
        ))),
    }
}

/// The locale `text` writes.
///
/// # Errors
///
/// A `ValueError` where it is no language tag, in the words of the crate's
/// `TagError`.
fn locale(text: &str) -> Result<Tag, PhpException> {
    text.parse()
        .map_err(|refused: lunarlight_locale::TagError| value_error(refused.to_string()))
}

/// A number as MF2 writes it, without the rounding of a float.
#[php_class]
#[php(name = "Lunarlight\\MessageFormat\\Number")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone)]
pub struct Number(lunarlight_messageformat::Number);

#[php_impl]
impl Number {
    /// The number `text` writes, as in `-1.5` or `1e6`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `text` is no number, or not one this small.
    #[php(sensitive(text))]
    pub fn __construct(text: &str) -> Result<Self, PhpException> {
        text.parse()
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

    /// The number, as it is written: `1e3` is `1000`, and `1.0` stays
    /// `1.0`.
    pub fn __to_string(&self) -> String {
        self.0.to_string()
    }
}

/// The number `number` writes, an integer or a float, as the crate reads
/// its text: a float as the shortest number that is it. Infinity is no
/// number here.
fn number(
    number: impl std::fmt::Display,
) -> Result<lunarlight_messageformat::Number, PhpException> {
    let text = number.to_string();
    text.parse()
        .map_err(|_| value_error(format!("{text} is not a number a message is given")))
}

/// `value` as a message is given it: an `int`, a `float` or a `Number` is a
/// number, a string is text, and a list of strings is a list.
///
/// # Errors
///
/// A `TypeError` where it is none of those, and a `ValueError` for a float
/// that is no number.
fn given(value: &Zval) -> Result<Value, PhpException> {
    if let Some(whole) = value.long() {
        return number(whole).map(Value::Number);
    }
    if let Some(float) = value.double() {
        return number(float).map(Value::Number);
    }
    if let Some(text) = value.str() {
        return Ok(Value::Text(text.to_owned()));
    }
    if let Some(number) = value.extract::<ClassRef<Number>>() {
        return Ok(Value::Number(number.0.clone()));
    }
    if let Some(list) = value.array() {
        return texts(list).map(Value::List);
    }
    Err(failure::type_error(
        "a value of a message is an int, a float, a string, a Number or a list of strings",
    ))
}

/// A value the crate handed out, in PHP: a number is a `Number`, text a
/// string, and a list a list of strings.
fn written(value: &Value) -> Result<Zval, PhpException> {
    match value {
        Value::Number(number) => ZendClassObject::new(Number(number.clone()))
            .into_zval(false)
            .map_err(PhpException::from),
        Value::Text(text) => text.as_str().into_zval(false).map_err(PhpException::from),
        Value::List(texts) => texts.clone().into_zval(false).map_err(PhpException::from),
    }
}

/// `errors` as PHP's arrays of their kind, their line and their place.
fn errors(errors: &[MessageError]) -> Result<ZBox<ZendHashTable>, PhpException> {
    let mut list = ZendHashTable::new();
    for error in errors {
        list.push(place(error.kind(), error.place().line(), &error.span())?)?;
    }
    Ok(list)
}

/// `['kind' => …, 'line' => …, 'start' => …, 'end' => …]`.
fn place(
    kind: &str,
    line: usize,
    span: &Range<usize>,
) -> Result<ZBox<ZendHashTable>, PhpException> {
    let mut place = ZendHashTable::new();
    place.insert("kind", kind)?;
    place.insert("line", whole(line))?;
    place.insert("start", whole(span.start))?;
    place.insert("end", whole(span.end))?;
    Ok(place)
}

/// `findings` as PHP's arrays of their kind, the name they are about, their
/// place, and the name it most likely meant, or `null`.
fn findings(findings: &[Finding]) -> Result<Zval, PhpException> {
    let mut list = ZendHashTable::new();
    for finding in findings {
        let mut found = ZendHashTable::new();
        found.insert("kind", finding.kind.name())?;
        found.insert("name", finding.name.as_str())?;
        found.insert("start", whole(finding.span.start))?;
        found.insert("end", whole(finding.span.end))?;
        found.insert("meant", finding.meant)?;
        list.push(found)?;
    }
    list.into_zval(false).map_err(PhpException::from)
}

/// A message that was read, and has nothing wrong with it.
#[php_class]
#[php(name = "Lunarlight\\MessageFormat\\Message")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Message(lunarlight_messageformat::Message);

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
        lunarlight_messageformat::Message::parse(text, self::syntax(syntax)?)
            .map(Self)
            .map_err(Unreadable::message)
    }

    /// Its arguments, by name: `['kinds' => […], 'start' => …, 'end' => …]`,
    /// the kinds of value it takes them for and the first place of each.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the arrays.
    pub fn arguments(&self) -> Result<Zval, PhpException> {
        let mut arguments = ZendHashTable::new();
        for argument in self.0.arguments() {
            let kinds: Vec<&str> = argument.kinds.iter().map(|kind| kind.name()).collect();
            let mut place = ZendHashTable::new();
            place.insert("kinds", kinds)?;
            place.insert("start", whole(argument.span.start))?;
            place.insert("end", whole(argument.span.end))?;
            arguments.insert(argument.name.as_str(), place)?;
        }
        arguments.into_zval(false).map_err(PhpException::from)
    }

    /// What someone should look at in it, written for `locale`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `locale` is no language tag.
    pub fn check(&self, locale: &str) -> Result<Zval, PhpException> {
        findings(&self.0.check(&self::locale(locale)?))
    }

    /// What someone should look at in it, as a translation of `source`.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the arrays.
    pub fn compare(&self, source: &Message) -> Result<Zval, PhpException> {
        findings(&self.0.compare(&source.0))
    }
}

/// Writes messages for a locale.
#[php_class]
#[php(name = "Lunarlight\\MessageFormat\\Formatter")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Formatter {
    locale: Tag,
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
        // The locale is read here, as every message is written for it.
        Ok(Self {
            locale: self::locale(locale)?,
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
        let mut given = Arguments::new();
        for (name, value) in arguments.into_iter().flat_map(ZendHashTable::iter) {
            given = given.with(&name.to_string(), self::given(value)?);
        }
        let asked = function::Asked::default();
        let hosted: Vec<function::Hosted<'_>> = self
            .functions
            .iter()
            .map(|(name, function)| function::Hosted::new(name, function, &asked))
            .collect();
        let mut engine = lunarlight_messageformat::Formatter::new(self.locale.clone());
        for function in &hosted {
            engine = engine.with(function.name(), function);
        }
        if let Some(isolate) = self.isolate {
            engine = engine.isolating(isolate);
        }
        let formatted = engine.format(&message.0, &given);
        asked.thrown()?;
        Ok(Formatted {
            text: formatted.to_string(),
            parts: formatted.parts,
            errors: formatted.errors,
        })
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
    parts: Vec<FormattedPart>,
    errors: Vec<MessageError>,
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
        let mut parts = ZendHashTable::new();
        for part in &self.parts {
            parts.push(self::part(part)?)?;
        }
        parts.into_zval(false).map_err(PhpException::from)
    }

    /// What was wrong: `['kind' => …, 'line' => …, 'start' => …, 'end' =>
    /// …]` each, its line the one its first byte is on, from 1.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the arrays.
    pub fn errors(&self) -> Result<Zval, PhpException> {
        errors(&self.errors)?
            .into_zval(false)
            .map_err(PhpException::from)
    }
}

/// `part` in PHP: text as itself, and every other part an array of what it
/// is, then its `direction` or its `options`, then its `id`, where it has
/// them.
fn part(part: &FormattedPart) -> Result<Zval, PhpException> {
    let mut written = ZendHashTable::new();
    let id = match part {
        FormattedPart::Text(text) => {
            return text.as_str().into_zval(false).map_err(PhpException::from);
        }
        FormattedPart::Isolate(mark) => {
            written.insert("isolate", mark.to_string())?;
            None
        }
        FormattedPart::Fallback(source) => {
            written.insert("fallback", source.as_str())?;
            None
        }
        FormattedPart::Value {
            text,
            id,
            direction,
        } => {
            written.insert("value", text.as_str())?;
            if let Some(direction) = direction {
                written.insert("direction", direction.name())?;
            }
            id.as_deref()
        }
        FormattedPart::Markup {
            kind,
            name,
            id,
            options,
        } => {
            written.insert(kind.name(), name.as_str())?;
            if !options.is_empty() {
                let mut held = ZendHashTable::new();
                for (option, value) in options {
                    held.insert(option.as_str(), value.as_str())?;
                }
                written.insert("options", held)?;
            }
            id.as_deref()
        }
    };
    if let Some(id) = id {
        written.insert("id", id)?;
    }
    written.into_zval(false).map_err(PhpException::from)
}

/// The categories of plural rules, in the order CLDR writes them.
const CATEGORIES: [&str; 6] = ["zero", "one", "two", "few", "many", "other"];

/// The plural rules of a locale, cardinal (`1 file`) or ordinal (`1st`).
#[php_class]
#[php(name = "Lunarlight\\MessageFormat\\PluralRules")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct PluralRules(lunarlight_messageformat::PluralRules);

#[php_impl]
impl PluralRules {
    /// The rules by which `locale` counts.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `locale` is no language tag.
    pub fn cardinal(locale: &str) -> Result<Self, PhpException> {
        let locale = self::locale(locale)?;
        Ok(Self(lunarlight_messageformat::PluralRules::cardinal(
            &locale,
        )))
    }

    /// The rules by which `locale` orders.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `locale` is no language tag.
    pub fn ordinal(locale: &str) -> Result<Self, PhpException> {
        let locale = self::locale(locale)?;
        Ok(Self(lunarlight_messageformat::PluralRules::ordinal(
            &locale,
        )))
    }

    /// The category of `number`, such as `one` or `other`. A string is read
    /// as MF2 writes a number, so `1.0` is not `1`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `number` is none.
    #[php(sensitive(number))]
    pub fn category(&self, number: &Zval) -> Result<&'static str, PhpException> {
        let number = match given(number)? {
            Value::Number(number) => number,
            Value::Text(text) => text
                .parse()
                .map_err(|_| value_error(format!("{text} is not a number")))?,
            Value::List(_) => return Err(failure::type_error("a number was expected")),
        };
        Ok(self.0.category(&number).name())
    }

    /// Its categories, each with the rule that chooses it, by name, in the
    /// order CLDR writes them.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the array.
    pub fn categories(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let rules: BTreeMap<&str, &str> = self
            .0
            .categories()
            .map(|(category, rule)| (category.name(), rule))
            .collect();
        let mut categories = ZendHashTable::new();
        for category in CATEGORIES {
            if let Some(rule) = rules.get(category) {
                categories.insert(category, *rule)?;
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
    /// None in practice: memory for the array.
    pub fn samples(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut samples: BTreeMap<&str, lunarlight_messageformat::Samples> = self
            .0
            .samples()
            .map(|(category, samples)| (category.name(), samples))
            .collect();
        let mut ordered = ZendHashTable::new();
        for category in CATEGORIES {
            if let Some(samples) = samples.remove(category) {
                ordered.insert(category, samples::Samples::of(&samples)?)?;
            }
        }
        Ok(ordered)
    }
}
