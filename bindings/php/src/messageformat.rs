//! `Lunarlight\Native\MessageFormat\…`: reading, checking and writing
//! translated messages, over `lunarlight-messageformat`.
//!
//! There is no Composer package of this component, so these classes follow
//! the engine's own API, in the shape the other packages give theirs: a
//! `Message` is read once and then asked about, a `Formatter` writes it for a
//! locale, and what the engine answers in a struct is an array with the
//! names of the struct's fields. A place is the first byte of the message in
//! UTF-8, and the one after the last, as in the vectors.
//!
//! An application's own functions are one callable, given the name of the
//! function and what it is called with. It answers `null` where it has no
//! function of that name, the name of an error where the function refuses,
//! and else what the function resolved to, as the engine's `Resolved` holds
//! it. A number is a `Number`, so that `1.0` stays `1.0` on its way through
//! PHP. Whatever the callable throws is thrown from `format` once the
//! message is written.

use std::cell::RefCell;
mod gettext;

use std::collections::BTreeMap;

use ext_php_rs::boxed::ZBox;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendCallable, ZendClassObject, ZendHashTable, Zval};
use ext_php_rs::zend::ce;
use lunarlight_locale::Tag;
use lunarlight_messageformat::{
    Arguments, Call, Direction, ErrorKind, Finding, FormattedPart, Functions, MarkupKind,
    MessageError, Resolved, Syntax, Value,
};
use serde_json::{Value as Json, json};

use crate::{failure, json};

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

/// The kinds of error an application's function may answer with. A syntax
/// error is the reader's alone.
const KINDS: [ErrorKind; 15] = [
    ErrorKind::TooLong,
    ErrorKind::TooDeep,
    ErrorKind::VariantKeyMismatch,
    ErrorKind::MissingFallbackVariant,
    ErrorKind::MissingSelectorAnnotation,
    ErrorKind::DuplicateDeclaration,
    ErrorKind::DuplicateOptionName,
    ErrorKind::DuplicateVariant,
    ErrorKind::UnresolvedVariable,
    ErrorKind::UnknownFunction,
    ErrorKind::BadSelector,
    ErrorKind::BadOperand,
    ErrorKind::BadOption,
    ErrorKind::BadVariantKey,
    ErrorKind::UnsupportedOperation,
];

/// The kind of error named `name`.
fn kind(name: &str) -> Result<ErrorKind, PhpException> {
    KINDS
        .into_iter()
        .find(|kind| kind.name() == name)
        .ok_or_else(|| value_error(format!("{name} is no kind of error a function gives")))
}

fn value_error(message: String) -> PhpException {
    PhpException::new(message, 0, ce::value_error())
}

/// The locale `text` writes.
fn locale(text: &str) -> PhpResult<Tag> {
    text.parse()
        .map_err(|error: lunarlight_locale::TagError| value_error(error.to_string()))
}

/// The syntax a message is read in unless another is named.
const MF2: &str = "mf2";

/// The syntax named `name`: `mf1` or `mf2`.
fn syntax(name: &str) -> PhpResult<Syntax> {
    match name {
        "mf1" => Ok(Syntax::One),
        "mf2" => Ok(Syntax::Two),
        other => Err(value_error(format!(
            "{other} is no syntax; it is mf1 or mf2"
        ))),
    }
}

/// A number as MF2 writes it, without the rounding of a float.
#[php_class]
#[php(name = "Lunarlight\\Native\\MessageFormat\\Number")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
#[derive(Clone)]
pub struct Number(lunarlight_messageformat::Number);

#[php_impl]
impl Number {
    /// The number `text` writes, as in `-1.5` or `1e6`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `text` is no number, or not one this small.
    pub fn __construct(text: &str) -> PhpResult<Self> {
        text.parse()
            .map(Self)
            .map_err(|_| value_error(format!("{text} is not a number")))
    }

    /// The number, as it is written.
    pub fn __to_string(&self) -> String {
        self.0.to_string()
    }
}

/// `value` as a message is given it: an `int`, a `float` or a `Number` is a
/// number, a string is text, and a list of strings is a list.
fn given(value: &Zval) -> PhpResult<Value> {
    if let Some(number) = value.long() {
        return Ok(number.into());
    }
    if let Some(number) = value.double() {
        return lunarlight_messageformat::Number::try_from(number)
            .map(Value::Number)
            .map_err(|_| value_error(format!("{number} is not a number a message is given")));
    }
    if let Some(text) = value.str() {
        return Ok(text.into());
    }
    if let Some(number) = value.extract::<ClassRef<Number>>() {
        return Ok(Value::Number(number.0.clone()));
    }
    if let Some(list) = value.array() {
        let texts = list.values().map(|text| text.str().map(str::to_owned));
        let texts: Option<Vec<_>> = texts.collect();
        return texts
            .map(Value::List)
            .ok_or_else(|| failure::type_error("a list of strings was expected"));
    }
    Err(failure::type_error(
        "a value of a message is an int, a float, a string, a Number or a list of strings",
    ))
}

/// `value` in PHP: text is a string, a number a `Number` and a list a list.
fn written(value: &Value) -> PhpResult<Zval> {
    match value {
        Value::Text(text) => text.as_str().into_zval(false),
        Value::Number(number) => ZendClassObject::new(Number(number.clone())).into_zval(false),
        Value::List(texts) => texts.clone().into_zval(false),
    }
    .map_err(PhpException::from)
}

/// `errors` as arrays of their kind and their place.
fn errors(errors: &[MessageError]) -> Json {
    let errors = errors.iter().map(|error| {
        json!({ "kind": error.kind.name(), "start": error.span.start, "end": error.span.end })
    });
    errors.collect()
}

/// `findings` as arrays of their kind, the name they are about and their
/// place.
fn findings(findings: &[Finding]) -> PhpResult<Zval> {
    let findings = findings.iter().map(|finding| {
        json!({
            "kind": finding.kind.name(),
            "name": finding.name,
            "start": finding.span.start,
            "end": finding.span.end,
        })
    });
    json::php(&findings.collect())
}

/// A message that was read, and has nothing wrong with it.
#[php_class]
#[php(name = "Lunarlight\\Native\\MessageFormat\\Message")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Message(lunarlight_messageformat::Message);

#[php_impl]
impl Message {
    /// The message `text` writes, in `syntax`: `mf1` or `mf2`.
    ///
    /// # Errors
    ///
    /// An `Unreadable`, with every error, where the message has one, and a
    /// `ValueError` for another syntax.
    #[php(defaults(syntax = MF2))]
    pub fn parse(text: &str, syntax: &str) -> PhpResult<Self> {
        lunarlight_messageformat::Message::parse(text, self::syntax(syntax)?)
            .map(Self)
            .map_err(|found| unreadable(&found))
    }

    /// Its arguments, by name: `['kinds' => […], 'start' => …, 'end' => …]`,
    /// the kinds of value it takes them for and the first place of each.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the arrays.
    pub fn arguments(&self) -> PhpResult<Zval> {
        let arguments = self.0.arguments().into_iter().map(|argument| {
            let kinds: Vec<_> = argument.kinds.iter().map(|kind| kind.name()).collect();
            let place = json!({
                "kinds": kinds,
                "start": argument.span.start,
                "end": argument.span.end,
            });
            (argument.name, place)
        });
        json::php(&Json::Object(arguments.collect()))
    }

    /// What someone should look at in it, written for `locale`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `locale` is no language tag.
    pub fn check(&self, locale: &str) -> PhpResult<Zval> {
        findings(&self.0.check(&self::locale(locale)?))
    }

    /// What someone should look at in it, as a translation of `source`.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the arrays.
    pub fn compare(&self, source: &Message) -> PhpResult<Zval> {
        findings(&self.0.compare(&source.0))
    }
}

/// A message that cannot be read. Its message names the first error, and
/// its `errors` every one, each `['kind' => …, 'start' => …, 'end' => …]`.
pub(crate) const UNREADABLE: failure::Exception = failure::Exception {
    name: "Lunarlight\\Native\\MessageFormat\\Unreadable",
    fields: &["errors"],
};

fn unreadable(found: &[MessageError]) -> PhpException {
    let first = found.first().map(ToString::to_string).unwrap_or_default();
    match json::php(&errors(found)) {
        Ok(errors) => UNREADABLE.thrown(&first, vec![errors]),
        Err(failed) => failed,
    }
}

/// Writes messages for a locale.
#[php_class]
#[php(name = "Lunarlight\\Native\\MessageFormat\\Formatter")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Formatter {
    locale: Tag,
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
        Ok(Self {
            locale: self::locale(locale)?,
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
    pub fn format(
        &self,
        message: &Message,
        arguments: Option<&ZendHashTable>,
    ) -> PhpResult<Formatted> {
        let mut given = Arguments::new();
        for (name, value) in arguments.into_iter().flat_map(ZendHashTable::iter) {
            given = given.with(&name.to_string(), self::given(value)?);
        }
        let mut engine = lunarlight_messageformat::Formatter::new(self.locale.clone());
        if let Some(isolate) = self.isolate {
            engine = engine.isolating(isolate);
        }
        let Some(callable) = &self.functions else {
            return Ok(Formatted(engine.format(&message.0, &given)));
        };
        let functions = Bridge {
            callable: ZendCallable::new(callable).map_err(PhpException::from)?,
            thrown: RefCell::new(None),
        };
        let formatted = engine.with(&functions).format(&message.0, &given);
        match functions.thrown.into_inner() {
            Some(thrown) => Err(thrown),
            None => Ok(Formatted(formatted)),
        }
    }
}

/// The application's functions, through its callable. What it throws is
/// kept, and the call is an unsupported operation to the engine.
struct Bridge<'c> {
    callable: ZendCallable<'c>,
    thrown: RefCell<Option<PhpException>>,
}

impl Functions for Bridge<'_> {
    fn call(&self, name: &str, call: &Call) -> Option<Result<Resolved, ErrorKind>> {
        match self.answer(name, call) {
            Ok(answer) => answer,
            Err(thrown) => {
                self.thrown.borrow_mut().get_or_insert(thrown);
                Some(Err(ErrorKind::UnsupportedOperation))
            }
        }
    }
}

impl Bridge<'_> {
    fn answer(&self, name: &str, call: &Call) -> PhpResult<Option<Result<Resolved, ErrorKind>>> {
        if self.thrown.borrow().is_some() {
            return Ok(Some(Err(ErrorKind::UnsupportedOperation)));
        }
        let mut asked = ZendHashTable::new();
        asked.insert("locale", call.locale.to_string())?;
        let operand = match call.operand {
            Some(operand) => resolved(operand)?,
            None => Zval::null(),
        };
        asked.insert("operand", operand)?;
        asked.insert("options", options(&call.options)?)?;
        asked.insert(
            "variable",
            call.variable.iter().cloned().collect::<Vec<_>>(),
        )?;
        let answer = self
            .callable
            .try_call(vec![&name, &asked])
            .map_err(|_| failure::thrown())?;
        if answer.is_null() {
            return Ok(None);
        }
        if let Some(error) = answer.str() {
            return Ok(Some(Err(kind(error)?)));
        }
        let answer = answer.array().ok_or_else(|| {
            failure::type_error("a function answers null, an error or what it resolved to")
        })?;
        Ok(Some(Ok(read(answer)?)))
    }
}

/// `options` as an array of text by name.
fn options(options: &BTreeMap<String, String>) -> PhpResult<ZBox<ZendHashTable>> {
    let mut written = ZendHashTable::new();
    for (name, value) in options {
        written.insert(name.as_str(), value.as_str())?;
    }
    Ok(written)
}

/// `resolved` as the functions are given it.
fn resolved(resolved: &Resolved) -> PhpResult<Zval> {
    let mut written = ZendHashTable::new();
    written.insert("value", self::written(&resolved.value)?)?;
    written.insert("options", options(&resolved.options)?)?;
    match &resolved.text {
        Ok(text) => {
            written.insert("text", text.as_str())?;
            written.insert("text_error", Zval::null())?;
        }
        Err(kind) => {
            written.insert("text", Zval::null())?;
            written.insert("text_error", kind.name())?;
        }
    }
    let chooses = match &resolved.chooses {
        Some(keys) => keys.clone().into_zval(false)?,
        None => Zval::null(),
    };
    written.insert("chooses", chooses)?;
    let direction = resolved.direction.map(|direction| match direction {
        Direction::Ltr => "ltr",
        Direction::Rtl => "rtl",
    });
    written.insert("direction", direction)?;
    let kinds: Vec<_> = resolved.errors.iter().map(|kind| kind.name()).collect();
    written.insert("errors", kinds)?;
    written.into_zval(false).map_err(PhpException::from)
}

/// What a function resolved to, from what it answered: `value` and `text`
/// at least, and `text_error` in place of `text` where it cannot be written.
fn read(answer: &ZendHashTable) -> PhpResult<Resolved> {
    let field = |name: &str| answer.get(name).filter(|value| !value.is_null());
    let value =
        field("value").ok_or_else(|| failure::type_error("a function resolves to a value"))?;
    let mut options = BTreeMap::new();
    for (name, option) in field("options")
        .and_then(Zval::array)
        .into_iter()
        .flat_map(ZendHashTable::iter)
    {
        let option = option
            .str()
            .ok_or_else(|| failure::type_error("an option is text"))?;
        options.insert(name.to_string(), option.to_owned());
    }
    let text = match (
        field("text").and_then(Zval::str),
        field("text_error").and_then(Zval::str),
    ) {
        (Some(text), _) => Ok(text.to_owned()),
        (None, Some(error)) => Err(kind(error)?),
        (None, None) => {
            return Err(failure::type_error(
                "a function resolves to a text or a text_error",
            ));
        }
    };
    let chooses = match field("chooses").and_then(Zval::array) {
        Some(keys) => Some(texts(keys)?),
        None => None,
    };
    let direction = match field("direction").and_then(Zval::str) {
        Some("ltr") => Some(Direction::Ltr),
        Some("rtl") => Some(Direction::Rtl),
        Some(other) => {
            return Err(value_error(format!(
                "{other} is no direction; it is ltr or rtl"
            )));
        }
        None => None,
    };
    let errors = match field("errors").and_then(Zval::array) {
        Some(kinds) => texts(kinds)?
            .iter()
            .map(|name| kind(name))
            .collect::<PhpResult<_>>()?,
        None => Vec::new(),
    };
    Ok(Resolved {
        value: given(value)?,
        options,
        text,
        chooses,
        direction,
        errors,
    })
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
pub struct Formatted(lunarlight_messageformat::Formatted);

#[php_impl]
impl Formatted {
    /// Its text: all its parts together.
    pub fn __to_string(&self) -> String {
        self.0.to_string()
    }

    /// Its parts. Text is a string, and every other part an array with one
    /// of `value`, `isolate`, `fallback`, `open`, `close` and `standalone`,
    /// and where there are any its `id`, `direction` and `options`.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the arrays.
    pub fn parts(&self) -> PhpResult<Zval> {
        json::php(&self.0.parts.iter().map(part).collect())
    }

    /// What was wrong: `['kind' => …, 'start' => …, 'end' => …]` each.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the arrays.
    pub fn errors(&self) -> PhpResult<Zval> {
        json::php(&errors(&self.0.errors))
    }
}

/// `part` as `parts` gives it.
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
                let direction = if *direction == Direction::Rtl {
                    "rtl"
                } else {
                    "ltr"
                };
                fields.insert("direction".to_owned(), json!(direction));
            }
            (written, id)
        }
        FormattedPart::Markup {
            kind,
            name,
            id,
            options,
        } => {
            let kind = match kind {
                MarkupKind::Open => "open",
                MarkupKind::Close => "close",
                MarkupKind::Standalone => "standalone",
            };
            let mut written = json!({ kind: name });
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
#[php_class]
#[php(name = "Lunarlight\\Native\\MessageFormat\\PluralRules")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct PluralRules(lunarlight_messageformat::PluralRules);

#[php_impl]
impl PluralRules {
    /// The rules by which `locale` counts.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `locale` is no language tag.
    pub fn cardinal(locale: &str) -> PhpResult<Self> {
        Ok(Self(lunarlight_messageformat::PluralRules::cardinal(
            &self::locale(locale)?,
        )))
    }

    /// The rules by which `locale` orders.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `locale` is no language tag.
    pub fn ordinal(locale: &str) -> PhpResult<Self> {
        Ok(Self(lunarlight_messageformat::PluralRules::ordinal(
            &self::locale(locale)?,
        )))
    }

    /// The category of `number`, such as `one` or `other`. A string is read
    /// as MF2 writes a number, so `1.0` is not `1`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `number` is none.
    pub fn category(&self, number: &Zval) -> PhpResult<&'static str> {
        let number = match given(number)? {
            Value::Number(number) => number,
            Value::Text(text) => text
                .parse()
                .map_err(|_| value_error(format!("{text} is not a number")))?,
            Value::List(_) => return Err(failure::type_error("a number was expected")),
        };
        Ok(self.0.category(&number).name())
    }

    /// Its categories, each with the rule that chooses it, by name.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the array.
    pub fn categories(&self) -> PhpResult<ZBox<ZendHashTable>> {
        let mut categories = ZendHashTable::new();
        for (category, rule) in self.0.categories() {
            categories.insert(category.name(), rule)?;
        }
        Ok(categories)
    }
}
