//! `Lunarlight\MessageFormat\MessageFunction` and `FunctionError`:
//! an application's own function, as a message calls it, and what it throws
//! where it cannot answer.
//!
//! A function is a `MessageFunction`, whose `format` resolves a value and
//! whose `select` is asked of a value it said it selects by, or a callable,
//! which only formats. Each is given what the crate calls it with, in PHP:
//! an input is `['value' => …, 'options' => […]]`, the value a `Number`
//! where it is a number, and each option an input itself. What it answers
//! is read back into what the crate takes, and a `FunctionError` it throws
//! is the error it fails by. Anything else it throws stays thrown, and is
//! thrown from `format`: no function is asked anything more once one has.

use std::cell::RefCell;

use ext_php_rs::args::Arg;
use ext_php_rs::builders::{ClassBuilder, FunctionBuilder};
use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::{ClassFlags, DataType, MethodFlags};
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendCallable, ZendClassObject, ZendHashTable, ZendObject, Zval};
use ext_php_rs::zend::{ExecuteData, ExecutorGlobals, ce};
use lunarlight_locale::Tag;
use lunarlight_messageformat::{
    Call, Direction, FunctionErrorKind, Input, MessageFunction, Options, Resolved, Selection,
};

use crate::failure::{type_error, value_error};
use crate::thrown::{self, Made};
use crate::{calling, failure, interface};

/// The name of the interface a function that selects implements.
const MESSAGE_FUNCTION: &str = "Lunarlight\\MessageFormat\\MessageFunction";

/// Why: what a function answered is neither text nor a resolved value.
const UNANSWERED: &str = "a function answers text or what it resolved to";

/// Why: a resolved value has neither its text nor the error that stops it.
const UNWRITTEN: &str = "a function resolves to a text or the error that stops it";

/// Why: an option is not an input.
const NO_OPTION: &str = "an option is a value and its options";

/// Why: what a selector answered is not a selection.
const UNSELECTED: &str = "a function selects with the keys it matches and those it finds bad";

/// The fields of what a function resolved to, of an option of it, and of
/// a selection.
const RESOLVED: [&str; 6] = ["value", "text", "options", "direction", "selects", "errors"];
const OPTION: [&str; 2] = ["value", "options"];
const SELECTION: [&str; 2] = ["matches", "bad"];

/// Declares `MessageFunction`, a function of an application's own that a
/// message calls by its name: `format(array $call): string|array` resolves
/// a value, and `select(array $value, array $keys, string $locale): array`
/// answers the keys a value it resolved and said it selects by matches in
/// the locale the message is written for, best first, and those it finds
/// bad. Both are given values a message was given, so each is a
/// `SensitiveParameter`.
///
/// # Errors
///
/// Where PHP refuses the interface, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    let format = FunctionBuilder::new_abstract("format")
        .arg(Arg::new("call", DataType::Array).sensitive())
        .returns(DataType::Mixed, false, false);
    let select = FunctionBuilder::new_abstract("select")
        .arg(Arg::new("value", DataType::Array).sensitive())
        .arg(Arg::new("keys", DataType::Array))
        .arg(Arg::new("locale", DataType::String))
        .returns(DataType::Array, false, false);
    interface::declare(MESSAGE_FUNCTION, &[], vec![format, select])
}

/// What a function of an application's own throws where it cannot answer,
/// by one of MF2's five kinds of a function's error, such as `bad_operand`:
/// the message is written with the error, as it is for a function of the
/// engine's own.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\MessageFormat\\FunctionError")]
#[php(extends(ce = ce::exception, stub = "\\Exception"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = constructor)]
#[derive(Default)]
pub struct FunctionError {
    kind: String,
}

#[php_impl]
impl FunctionError {
    /// The kind, in `snake_case`: the name it has in every language.
    #[php(getter)]
    pub fn get_reason(&self) -> String {
        self.kind.clone()
    }

    /// The same name, which every refusal answers as its kind.
    pub fn kind(&self) -> String {
        self.kind.clone()
    }
}

/// Adds `FunctionError`'s constructor to its class, and `said()`.
fn constructor(class: ClassBuilder) -> ClassBuilder {
    thrown::saying(class.method(
        FunctionBuilder::new("__construct", construct).arg(parameter()),
        MethodFlags::Public,
    ))
}

/// The parameter of `FunctionError`'s constructor.
fn parameter() -> Arg<'static> {
    Arg::new("reason", DataType::String)
}

/// `new FunctionError(string $reason)`, which says its kind.
extern "C" fn construct(call: &mut ExecuteData, _: &mut Zval) {
    crate::fault::caught(|| {
        let mut kind = parameter();
        if call.parser().arg(&mut kind).parse().is_err() {
            return;
        }
        let given = kind
            .zval()
            .map(|kind| kind.dereference())
            .and_then(Zval::str);
        let made = given
            .ok_or_else(|| type_error("the kind of a function's error is a string"))
            .and_then(|given| {
                self::kind(given)?;
                Ok(Made::new(
                    FunctionError {
                        kind: given.to_owned(),
                    },
                    given,
                ))
            });
        thrown::construct(call, made);
    });
}

/// `name`, where it is a kind of error a function gives.
///
/// # Errors
///
/// A `ValueError` where it is none.
fn kind(name: &str) -> Result<FunctionErrorKind, PhpException> {
    FunctionErrorKind::named(name)
        .ok_or_else(|| value_error(format!("{name} is no kind of error a function gives")))
}

/// `function`, a function of an application's own, to be kept.
///
/// # Errors
///
/// A `TypeError` where it is neither a `MessageFunction` nor a callable.
pub(super) fn of(function: &Zval) -> Result<Zval, PhpException> {
    if selector(function).is_some() || function.is_callable() {
        Ok(function.shallow_clone())
    } else {
        Err(type_error("a function is a MessageFunction or a callable"))
    }
}

/// `function`, where it is a `MessageFunction`.
fn selector(function: &Zval) -> Option<&ZendObject> {
    let interface = interface::declared(MESSAGE_FUNCTION)?;
    function
        .object()
        .filter(|object| object.instance_of(interface))
}

/// What the functions of one message were asked: what the first that
/// failed threw, after which none is asked anything more.
#[derive(Default)]
pub(super) struct Asked(RefCell<Option<PhpException>>);

impl Asked {
    /// What `ask` answers, or the kind of error the function failed by;
    /// where one threw, or threw before, what the crate is answered in its
    /// place, and what is thrown from `format` once it returns.
    fn ask<T>(
        &self,
        ask: impl FnOnce() -> Result<Result<T, FunctionErrorKind>, PhpException>,
    ) -> Result<T, FunctionErrorKind> {
        // What no answer would be, which the message is written with before
        // what was thrown is thrown in its place.
        let standing = Err(FunctionErrorKind::UnsupportedOperation);
        if self.0.borrow().is_some() {
            return standing;
        }
        ask().unwrap_or_else(|thrown| {
            *self.0.borrow_mut() = Some(thrown);
            standing
        })
    }

    /// What a function threw, where one did.
    ///
    /// # Errors
    ///
    /// That.
    pub(super) fn thrown(&self) -> Result<(), PhpException> {
        self.0.borrow_mut().take().map_or(Ok(()), Err)
    }
}

/// One of the application's functions, by its name, which the crate calls
/// as one of its own.
pub(super) struct Hosted<'a> {
    name: &'a str,
    function: &'a Zval,
    asked: &'a Asked,
}

impl<'a> Hosted<'a> {
    /// `function`, named `name`, whose failures `asked` keeps.
    pub(super) fn new(name: &'a str, function: &'a Zval, asked: &'a Asked) -> Self {
        Self {
            name,
            function,
            asked,
        }
    }

    /// Its name.
    pub(super) const fn name(&self) -> &'a str {
        self.name
    }

    /// What the function resolves `call` to.
    fn resolve(&self, call: &Call) -> Result<Result<Resolved, FunctionErrorKind>, PhpException> {
        let mut asked = ZendHashTable::new();
        asked.insert("locale", call.locale.as_str())?;
        let operand = match call.operand {
            Some(operand) => input(operand)?,
            None => Zval::null(),
        };
        asked.insert("operand", operand)?;
        asked.insert("options", inputs(&call.options)?)?;
        let variable: Vec<&str> = call.variable.iter().map(String::as_str).collect();
        asked.insert("variable", variable)?;
        let answered = match selector(self.function) {
            Some(object) => calling::method(object, "format", vec![&asked]),
            None => ZendCallable::new(self.function)
                .and_then(|callable| calling::call(&callable, vec![&asked])),
        };
        match called(answered)? {
            Ok(resolved) => Ok(Ok(self::resolved(&resolved)?)),
            Err(kind) => Ok(Err(kind)),
        }
    }

    /// The keys among `keys` that `value` matches in `locale`, as the
    /// function chooses them.
    fn choose(
        &self,
        value: &Input,
        keys: &[String],
        locale: &Tag,
    ) -> Result<Result<Selection, FunctionErrorKind>, PhpException> {
        let object = selector(self.function)
            .ok_or_else(|| type_error("a function that selects is a MessageFunction"))?;
        let (value, keys) = (input(value)?, keys.to_vec());
        let locale = locale.as_str();
        match called(calling::method(
            object,
            "select",
            vec![&value, &keys, &locale],
        ))? {
            Ok(selected) => Ok(Ok(selection(&selected)?)),
            Err(kind) => Ok(Err(kind)),
        }
    }
}

impl MessageFunction for Hosted<'_> {
    fn format(&self, call: &Call) -> Result<Resolved, FunctionErrorKind> {
        self.asked.ask(|| self.resolve(call))
    }

    fn select(
        &self,
        value: &Input,
        keys: &[String],
        locale: &Tag,
    ) -> Result<Selection, FunctionErrorKind> {
        self.asked.ask(|| self.choose(value, keys, locale))
    }
}

/// What a call answered, or the kind of the `FunctionError` it threw, which
/// is taken: the message is written with it.
///
/// # Errors
///
/// Where it threw anything else, which stays thrown.
fn called(
    answered: ext_php_rs::error::Result<Zval>,
) -> Result<Result<Zval, FunctionErrorKind>, PhpException> {
    let refused = ExecutorGlobals::get()
        .exception()
        .and_then(ZendClassObject::<FunctionError>::from_zend_obj)
        .and_then(|refused| {
            refused
                .try_borrow()
                .ok()
                .map(|refused| refused.kind.clone())
        });
    if let Some(refused) = refused {
        drop(ExecutorGlobals::take_exception());
        // A `FunctionError` is made of a kind there is, so it is found.
        return kind(&refused).map(Err);
    }
    // What else the function threw is pending, and the engine throws it as
    // it is once the call returns, in place of anything thrown here. A
    // method that threw answers no value, which is refused as it is read,
    // so a throw is not looked for twice.
    answered.map(Ok).map_err(|_| failure::thrown())
}

/// An input the crate handed out, in PHP: `['value' => …, 'options' =>
/// […]]`, its value a `Number` where it is a number.
fn input(input: &Input) -> Result<Zval, PhpException> {
    let mut written = ZendHashTable::new();
    written.insert("value", super::written(&input.value)?)?;
    written.insert("options", inputs(&input.options)?)?;
    written.into_zval(false).map_err(PhpException::from)
}

/// Options the crate handed out, by name, each an input in PHP.
fn inputs(options: &Options) -> Result<Zval, PhpException> {
    let mut written = ZendHashTable::new();
    for (name, option) in options {
        written.insert(name.as_str(), input(option)?)?;
    }
    written.into_zval(false).map_err(PhpException::from)
}

/// Refuses a field of `answer` that is none of `known`, so that a field
/// written wrong is not taken for one left out.
fn only(answer: &ZendHashTable, known: &[&str], of: &str) -> Result<(), PhpException> {
    let mut names = answer.iter().map(|(name, _)| name.to_string());
    match names.find(|name| !known.contains(&name.as_str())) {
        Some(other) => Err(type_error(format!("{other} is no field of {of}"))),
        None => Ok(()),
    }
}

/// What a function resolved to, from what it answered: text alone, or
/// `value` and `text` at least. It is read in one order, the names of its
/// fields, `value`, `options`, `text`, `direction`, `selects`, `errors`,
/// then whether the value is one a message takes, so the first thing wrong
/// with it is the one refused, whichever call it is. A `direction` that is
/// null is none, and any other field that is null is refused, as one of
/// another type is.
fn resolved(answer: &Zval) -> Result<Resolved, PhpException> {
    if let Some(text) = answer.str() {
        return Ok(Resolved::from(text.to_owned()));
    }
    let answer = answer.array().ok_or_else(|| type_error(UNANSWERED))?;
    only(answer, &RESOLVED, "what a function resolved to")?;
    let value = answer.get("value").filter(|value| !value.is_null());
    let value = value.ok_or_else(|| type_error("a function resolves to a value"))?;
    let options = answer.get("options").map(self::options).transpose()?;
    let text = answer.get("text").ok_or_else(|| type_error(UNWRITTEN))?;
    let text = self::text(text)?;
    let direction = answer.get("direction").filter(|value| !value.is_null());
    let direction = direction.map(self::direction).transpose()?;
    let selects = answer.get("selects").map(|selects| {
        selects
            .bool()
            .ok_or_else(|| type_error("whether a value selects is true or false"))
    });
    let selects = selects.transpose()?.unwrap_or_default();
    let mut errors = Vec::new();
    if let Some(kinds) = answer.get("errors") {
        for name in &keys(kinds)? {
            errors.push(kind(name)?);
        }
    }
    Ok(Resolved {
        value: super::given(value)?,
        options: options.unwrap_or_default(),
        text,
        direction,
        selects,
        errors,
    })
}

/// The direction of a resolved value: `ltr` or `rtl`.
fn direction(direction: &Zval) -> Result<Direction, PhpException> {
    match direction.str() {
        Some("ltr") => Ok(Direction::Ltr),
        Some("rtl") => Ok(Direction::Rtl),
        Some(other) => Err(value_error(format!(
            "{other} is no direction; it is ltr or rtl"
        ))),
        None => Err(type_error("a direction is ltr or rtl")),
    }
}

/// How a resolved value is written: its text, or `['error' => …]`, the
/// kind of the error that stops it.
fn text(text: &Zval) -> Result<Result<String, FunctionErrorKind>, PhpException> {
    if let Some(text) = text.str() {
        return Ok(Ok(text.to_owned()));
    }
    let stopped = text.array().filter(|stopped| stopped.len() == 1);
    let error = stopped
        .and_then(|stopped| stopped.get("error"))
        .and_then(Zval::str);
    let error = error.ok_or_else(|| type_error(UNWRITTEN))?;
    Ok(Err(kind(error)?))
}

/// The options of a resolved value, by name, each an input: its options
/// read before its value.
fn options(options: &Zval) -> Result<Options, PhpException> {
    let options = options
        .array()
        .ok_or_else(|| type_error("the options are an array of values"))?;
    let mut read = Options::new();
    for (name, option) in options {
        let option = option.array().ok_or_else(|| type_error(NO_OPTION))?;
        only(option, &OPTION, "an option")?;
        let value = option.get("value").filter(|value| !value.is_null());
        let value = value.ok_or_else(|| type_error(NO_OPTION))?;
        let options = option.get("options").map(self::options).transpose()?;
        let input = Input {
            value: super::given(value)?,
            options: options.unwrap_or_default(),
        };
        read.insert(name.to_string(), input);
    }
    Ok(read)
}

/// What a selector answered: the keys it matches, best first, and those it
/// finds bad, neither of them null.
fn selection(answer: &Zval) -> Result<Selection, PhpException> {
    // `select` is declared to answer an array, so PHP refuses anything
    // else before it gets here; an array without its matches is refused
    // in the same words.
    let unselected = || type_error(UNSELECTED);
    let answer = answer.array().ok_or_else(unselected)?;
    only(answer, &SELECTION, "a selection")?;
    let matches = answer.get("matches").ok_or_else(unselected)?;
    let matches = keys(matches)?;
    let bad = answer.get("bad").map(keys).transpose()?.unwrap_or_default();
    Ok(Selection { matches, bad })
}

/// The strings of `list`, a list of keys or of kinds.
fn keys(list: &Zval) -> Result<Vec<String>, PhpException> {
    let none = || type_error("a list of strings was expected");
    super::texts(list.array().ok_or_else(none)?)
}
