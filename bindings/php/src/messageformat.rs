//! `Lunarlight\Native\MessageFormat\…`: reading, checking and writing
//! translated messages, over the bridge's `messageformat`.
//!
//! The classes follow the engine's own API, in the shape the extension gives
//! every component: a `Message` is read once and then asked about, a `Formatter`
//! writes it for a locale, and what the engine answers in a struct is an
//! array with the names of the struct's fields. A place is the first byte of the message in
//! UTF-8, and the one after the last, as in the vectors.
//!
//! An application's own functions are one callable, given the name of the
//! function and what it is called with. It answers `null` where it has no
//! function of that name, the name of an error where the function refuses,
//! and else what the function resolved to, as the engine's `Resolved` holds
//! it. A number is a `Number`, so that `1.0` stays `1.0` on its way through
//! PHP. The engine asks each call through the bridge's question loop, and
//! the callable answers it; what the callable throws, or answers that is
//! none of these, is thrown from `format`, and the callable is asked
//! nothing more.

mod gettext;

use std::convert::identity;

use ext_php_rs::boxed::ZBox;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendCallable, ZendClassObject, ZendHashTable, Zval};
use lunarlight_bridge::messageformat as bridge;
use lunarlight_bridge::{Failure, Step};
use serde_json::{Map, Value as Json, json};

use crate::failure::{refused, value_error};
use crate::{bridged, failure};

pub(crate) use gettext::UNEVALUABLE;

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .class::<Number>()
        .class::<Message>()
        .class::<Formatter>()
        .class::<Formatted>()
        .class::<PluralRules>()
        .class::<gettext::PluralForms>()
}

/// The syntax a message is read in unless another is named.
const MF2: &str = "mf2";

/// What a message the bridge does not write is refused with.
const UNWRITTEN: &str = "the message cannot be written";

/// Why: a function was asked for where none was given.
const UNASKED: &str = "a function was asked for where none was given";

/// Why: the bridge refused a request the extension wrote.
const REFUSED: &str = "the bridge refused the request it was handed";

/// A number as MF2 writes it, without the rounding of a float.
#[php_class]
#[php(name = "Lunarlight\\Native\\MessageFormat\\Number")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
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
    pub fn __construct(text: &str) -> PhpResult<Self> {
        bridge::number(text)
            .map(Self)
            .map_err(|_| value_error(format!("{text} is not a number")))
    }

    /// The number, as it is written.
    pub fn __to_string(&self) -> String {
        self.0.clone()
    }
}

/// The text of the number `number`, a float, as the engine reads a float:
/// the shortest number that is it. Infinity is no number here.
fn float(number: f64) -> PhpResult<String> {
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
    fn of(value: &Zval) -> PhpResult<Self> {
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
fn given(value: &Zval) -> PhpResult<Json> {
    Given::of(value).map(Given::json)
}

/// A value the bridge handed out, in PHP: a number, which it hands out as
/// `{ "number" }`, is a `Number`, and text and a list are as JSON reads
/// them.
fn written(value: &Json) -> PhpResult<Zval> {
    match value.get("number").and_then(Json::as_str) {
        Some(number) => ZendClassObject::new(Number(number.to_owned()))
            .into_zval(false)
            .map_err(PhpException::from),
        None => bridged::php(value),
    }
}

/// A message that was read, and has nothing wrong with it.
#[php_class]
#[php(name = "Lunarlight\\Native\\MessageFormat\\Message")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Message(bridge::Message);

#[php_impl]
impl Message {
    /// The message `text` writes, in `syntax`: `mf1` or `mf2`.
    ///
    /// # Errors
    ///
    /// An `Unreadable`, with every error, where the message has one, and a
    /// `ValueError` for another syntax.
    #[php(defaults(syntax = MF2))]
    #[php(sensitive(text))]
    pub fn parse(text: &str, syntax: &str) -> PhpResult<Self> {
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
    pub fn arguments(&self) -> PhpResult<Zval> {
        bridged::answer(&self.0.arguments())
    }

    /// What someone should look at in it, written for `locale`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `locale` is no language tag.
    pub fn check(&self, locale: &str) -> PhpResult<Zval> {
        bridged::answer(&self.0.check(locale).map_err(|failure| refused(&failure))?)
    }

    /// What someone should look at in it, as a translation of `source`.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the arrays.
    pub fn compare(&self, source: &Message) -> PhpResult<Zval> {
        bridged::answer(&self.0.compare(&source.0))
    }
}

/// A message that cannot be read. Its message names the first error, and
/// its `errors` every one, each `['kind' => …, 'start' => …, 'end' => …]`.
pub(crate) const UNREADABLE: failure::Exception = failure::Exception {
    name: "Lunarlight\\Native\\MessageFormat\\Unreadable",
    fields: &["errors"],
};

/// The `Unreadable` of `failure`, with the errors under `errors` in its
/// detail, or the `ValueError` of one that names no error: a syntax there
/// is not.
fn unreadable(failure: &Failure) -> PhpException {
    let Some(errors) = failure.detail.get("errors") else {
        return refused(failure);
    };
    bridged::php(errors).map_or_else(identity, |errors| {
        UNREADABLE.thrown(&failure.message, vec![errors])
    })
}

/// Writes messages for a locale.
#[php_class]
#[php(name = "Lunarlight\\Native\\MessageFormat\\Formatter")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Formatter {
    locale: String,
    isolate: Option<bool>,
    functions: Option<Zval>,
}

#[php_impl]
impl Formatter {
    /// A formatter for `locale`. With `isolate`, the characters are written
    /// that keep the direction of a value from moving the text around it;
    /// where it is `null` they are, in MF2 and not in MF1. `functions`
    /// answers for the application's own functions.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `locale` is no language tag, and a `TypeError`
    /// where `functions` cannot be called.
    pub fn __construct(
        locale: &str,
        isolate: Option<bool>,
        functions: Option<&Zval>,
    ) -> PhpResult<Self> {
        let functions = functions.filter(|functions| !functions.is_null());
        if functions.is_some_and(|functions| !functions.is_callable()) {
            return Err(failure::type_error("the functions are a callable"));
        }
        // The locale is read here, as every message is written for it: the
        // tag of the plural rules is the tag a message is written for.
        bridge::PluralRules::cardinal(locale).map_err(|failure| refused(&failure))?;
        Ok(Self {
            locale: locale.to_owned(),
            isolate,
            functions: functions.map(Zval::shallow_clone),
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
    ) -> PhpResult<Formatted> {
        let mut given = Map::new();
        for (name, value) in arguments.into_iter().flat_map(ZendHashTable::iter) {
            given.insert(name.to_string(), self::given(value)?);
        }
        let mut request = json!({
            "locale": self.locale,
            "arguments": given,
            "functions": self.functions.is_some(),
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
    /// functions, as the callable gives it.
    ///
    /// # Errors
    ///
    /// Whatever the callable throws, and a `TypeError` or a `ValueError`
    /// where what it answers is none of what a function answers.
    fn answer(&self, question: &str) -> PhpResult<String> {
        // The bridge asks only where the request says there are functions,
        // so the `Error` is made before it is known to be needed, as a
        // closure for it would be code no question runs.
        let unasked = failure::failed(UNWRITTEN, UNASKED);
        let callable = self.functions.as_ref().ok_or(unasked)?;
        let question = bridged::read(question)?;
        let name = question.get("name").and_then(Json::as_str).unwrap_or("");
        let mut asked = ZendHashTable::new();
        for field in ["locale", "operand", "options", "variable"] {
            let value = question.get(field).unwrap_or(&Json::Null);
            let value = match (field, value) {
                ("operand", Json::Object(resolved)) => self::resolved(resolved)?,
                _ => bridged::php(value)?,
            };
            asked.insert(field, value)?;
        }
        let answer = ZendCallable::new(callable)
            .map_err(PhpException::from)?
            .try_call(vec![&name, &asked])
            .map_err(|_| failure::thrown())?;
        if answer.is_null() {
            return Ok(json!({ "ok": null }).to_string());
        }
        if let Some(error) = answer.str() {
            return Ok(json!({ "error": kind(error)? }).to_string());
        }
        let answer = answer.array().ok_or_else(|| {
            failure::type_error("a function answers null, an error or what it resolved to")
        })?;
        Ok(json!({ "ok": read(answer)? }).to_string())
    }
}

/// `name`, where it is a kind of error a function gives.
fn kind(name: &str) -> PhpResult<&str> {
    if bridge::is_function_error(name) {
        Ok(name)
    } else {
        Err(value_error(format!(
            "{name} is no kind of error a function gives"
        )))
    }
}

/// What a function resolved to, as the bridge hands it to the next, in
/// PHP: its value is a `Number` where it is a number.
fn resolved(resolved: &Map<String, Json>) -> PhpResult<Zval> {
    let mut written = ZendHashTable::new();
    for (name, value) in resolved {
        let value = if name == "value" {
            self::written(value)?
        } else {
            bridged::php(value)?
        };
        written.insert(name.as_str(), value)?;
    }
    written.into_zval(false).map_err(PhpException::from)
}

/// What a function resolved to, from what it answered, as the bridge reads
/// it: `value` and `text` at least, and `text_error` in place of `text`
/// where it cannot be written. It is read in one order, `value`, `options`,
/// then `text` or `text_error`, so the first thing wrong with it is the one
/// refused, whichever call it is.
fn read(answer: &ZendHashTable) -> PhpResult<Json> {
    let field = |name: &str| answer.get(name).filter(|value| !value.is_null());
    let value =
        field("value").ok_or_else(|| failure::type_error("a function resolves to a value"))?;
    let mut options = Map::new();
    for (name, option) in field("options")
        .and_then(Zval::array)
        .into_iter()
        .flat_map(ZendHashTable::iter)
    {
        let option = option
            .str()
            .ok_or_else(|| failure::type_error("an option is text"))?;
        options.insert(name.to_string(), json!(option));
    }
    let mut resolved = Map::new();
    match (
        field("text").and_then(Zval::str),
        field("text_error").and_then(Zval::str),
    ) {
        (Some(text), _) => resolved.insert("text".to_owned(), json!(text)),
        (None, Some(error)) => resolved.insert("text_error".to_owned(), json!(kind(error)?)),
        (None, None) => {
            return Err(failure::type_error(
                "a function resolves to a text or a text_error",
            ));
        }
    };
    if let Some(keys) = field("chooses").and_then(Zval::array) {
        resolved.insert("chooses".to_owned(), json!(texts(keys)?));
    }
    match field("direction").and_then(Zval::str) {
        Some(direction @ ("ltr" | "rtl")) => {
            resolved.insert("direction".to_owned(), json!(direction));
        }
        Some(other) => {
            return Err(value_error(format!(
                "{other} is no direction; it is ltr or rtl"
            )));
        }
        None => {}
    }
    if let Some(kinds) = field("errors").and_then(Zval::array) {
        let kinds = texts(kinds)?;
        for name in &kinds {
            kind(name)?;
        }
        resolved.insert("errors".to_owned(), json!(kinds));
    }
    resolved.insert("value".to_owned(), given(value)?);
    resolved.insert("options".to_owned(), Json::Object(options));
    Ok(Json::Object(resolved))
}

/// The strings of `list`.
fn texts(list: &ZendHashTable) -> PhpResult<Vec<String>> {
    let texts = list.values().map(|text| text.str().map(str::to_owned));
    texts
        .collect::<Option<_>>()
        .ok_or_else(|| failure::type_error("a list of strings was expected"))
}

/// A message that was written: its text, its parts and what was wrong.
#[php_class]
#[php(name = "Lunarlight\\Native\\MessageFormat\\Formatted")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Formatted {
    text: String,
    parts: Json,
    errors: Json,
}

impl Formatted {
    /// What the bridge answered, `{ "text", "parts", "errors" }`.
    fn read(answer: &str) -> PhpResult<Self> {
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
    pub fn parts(&self) -> PhpResult<Zval> {
        bridged::php(&self.parts)
    }

    /// What was wrong: `['kind' => …, 'start' => …, 'end' => …]` each.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the arrays.
    pub fn errors(&self) -> PhpResult<Zval> {
        bridged::php(&self.errors)
    }
}

/// The categories of plural rules, in the order CLDR writes them.
const CATEGORIES: [&str; 6] = ["zero", "one", "two", "few", "many", "other"];

/// The plural rules of a locale, cardinal (`1 file`) or ordinal (`1st`).
#[php_class]
#[php(name = "Lunarlight\\Native\\MessageFormat\\PluralRules")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct PluralRules(bridge::PluralRules);

#[php_impl]
impl PluralRules {
    /// The rules by which `locale` counts.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `locale` is no language tag.
    pub fn cardinal(locale: &str) -> PhpResult<Self> {
        bridge::PluralRules::cardinal(locale)
            .map(Self)
            .map_err(|failure| refused(&failure))
    }

    /// The rules by which `locale` orders.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `locale` is no language tag.
    pub fn ordinal(locale: &str) -> PhpResult<Self> {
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
    pub fn category(&self, number: &Zval) -> PhpResult<&'static str> {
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
    pub fn categories(&self) -> PhpResult<ZBox<ZendHashTable>> {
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
    /// order CLDR writes the categories: `integers` and `decimals`, each as
    /// CLDR writes them, a number or a range `first~last`, and
    /// `more_integers` and `more_decimals`, whether CLDR's list goes on.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the arrays.
    pub fn samples(&self) -> PhpResult<ZBox<ZendHashTable>> {
        let samples = bridged::read(&self.0.samples())?;
        let mut ordered = ZendHashTable::new();
        for category in CATEGORIES {
            if let Some(samples) = samples.get(category) {
                ordered.insert(category, bridged::php(samples)?)?;
            }
        }
        Ok(ordered)
    }
}
