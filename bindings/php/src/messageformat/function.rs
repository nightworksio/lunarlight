//! `Lunarlight\MessageFormat\MessageFunction` and `FunctionError`:
//! an application's own function, as a message calls it, and what it throws
//! where it cannot answer.
//!
//! A function is a `MessageFunction`, whose `format` resolves a value and
//! whose `select` is asked of a value it said it selects by, or a callable,
//! which only formats. Each is given what the bridge asks it, in PHP: an
//! input is `['value' => …, 'options' => […]]`, the value a `Number` where
//! it is a number, and each option an input itself. What it answers is read
//! back into what the bridge takes, and a `FunctionError` it throws is the
//! error it fails by. Anything else it throws stays thrown, and is thrown
//! from `format`.

use ext_php_rs::args::Arg;
use ext_php_rs::builders::{ClassBuilder, FunctionBuilder};
use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::{ClassFlags, DataType, MethodFlags};
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendCallable, ZendClassObject, ZendHashTable, ZendObject, Zval};
use ext_php_rs::zend::{ExecuteData, ExecutorGlobals, ce};
use lunarlight_bridge::messageformat as bridge;
use serde_json::{Map, Value as Json, json};

use crate::failure::{type_error, value_error};
use crate::thrown::{self, Made};
use crate::{bridged, failure, interface};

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
            .and_then(self::kind)
            .map(|kind| {
                Made::new(
                    FunctionError {
                        kind: kind.to_owned(),
                    },
                    kind,
                )
            });
        thrown::construct(call, made);
    });
}

/// `name`, where it is a kind of error a function gives.
///
/// # Errors
///
/// A `ValueError` where it is none.
fn kind(name: &str) -> Result<&str, PhpException> {
    if bridge::is_function_error(name) {
        Ok(name)
    } else {
        Err(value_error(format!(
            "{name} is no kind of error a function gives"
        )))
    }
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

/// The answer to `question`, a call of `function`, as the bridge reads it.
///
/// # Errors
///
/// Whatever the function throws that is no `FunctionError`, and a
/// `TypeError` or a `ValueError` where what it answers is none of what it
/// may answer.
pub(super) fn answer(function: &Zval, question: &Json) -> Result<String, PhpException> {
    let field = |name: &str| question.get(name).unwrap_or(&Json::Null);
    let answer = if field("call") == "select" {
        let object = selector(function)
            .ok_or_else(|| type_error("a function that selects is a MessageFunction"))?;
        let (value, keys) = (input(field("value"))?, bridged::php(field("keys"))?);
        let locale = field("locale").as_str().unwrap_or_default();
        match called(object.try_call_method("select", vec![&value, &keys, &locale]))? {
            Ok(selected) => Ok(selection(&selected)?),
            Err(kind) => Err(kind),
        }
    } else {
        let mut call = ZendHashTable::new();
        call.insert("locale", bridged::php(field("locale"))?)?;
        let operand = field("operand");
        let operand = if operand.is_null() {
            Zval::null()
        } else {
            input(operand)?
        };
        call.insert("operand", operand)?;
        call.insert("options", inputs(field("options"))?)?;
        call.insert("variable", bridged::php(field("variable"))?)?;
        let answered = match selector(function) {
            Some(object) => object.try_call_method("format", vec![&call]),
            None => ZendCallable::new(function).and_then(|callable| callable.try_call(vec![&call])),
        };
        match called(answered)? {
            Ok(resolved) => Ok(self::resolved(&resolved)?),
            Err(kind) => Err(kind),
        }
    };
    Ok(answer
        .map_or_else(|kind| json!({ "error": kind }), |ok| json!({ "ok": ok }))
        .to_string())
}

/// What a call answered, or the kind of the `FunctionError` it threw, which
/// is taken: the message is written with it.
///
/// # Errors
///
/// Where it threw anything else, which stays thrown.
fn called(answered: ext_php_rs::error::Result<Zval>) -> Result<Result<Zval, String>, PhpException> {
    let refused = ExecutorGlobals::get()
        .exception()
        .and_then(ZendClassObject::<FunctionError>::from_zend_obj)
        .and_then(|refused| {
            refused
                .try_borrow()
                .ok()
                .map(|refused| refused.kind.clone())
        });
    if let Some(kind) = refused {
        drop(ExecutorGlobals::take_exception());
        return Ok(Err(kind));
    }
    // What else the function threw is pending, and the engine throws it as
    // it is once the call returns, in place of anything thrown here. A
    // method that threw answers no value, which is refused as it is read,
    // so a throw is not looked for twice.
    answered.map(Ok).map_err(|_| failure::thrown())
}

/// An input the bridge handed out, in PHP: `['value' => …, 'options' =>
/// […]]`, its value a `Number` where it is a number.
fn input(input: &Json) -> Result<Zval, PhpException> {
    let mut written = ZendHashTable::new();
    written.insert("value", super::written(&input["value"])?)?;
    written.insert("options", inputs(&input["options"])?)?;
    written.into_zval(false).map_err(PhpException::from)
}

/// Options the bridge handed out, by name, each an input in PHP.
fn inputs(options: &Json) -> Result<Zval, PhpException> {
    let mut written = ZendHashTable::new();
    for (name, option) in options.as_object().into_iter().flatten() {
        written.insert(name.as_str(), input(option)?)?;
    }
    written.into_zval(false).map_err(PhpException::from)
}

/// Refuses a field of `answer` that is none of `known`, as the bridge
/// refuses one, so that a field written wrong is not taken for one left
/// out.
fn only(answer: &ZendHashTable, known: &[&str], of: &str) -> Result<(), PhpException> {
    let mut names = answer.iter().map(|(name, _)| name.to_string());
    match names.find(|name| !known.contains(&name.as_str())) {
        Some(other) => Err(type_error(format!("{other} is no field of {of}"))),
        None => Ok(()),
    }
}

/// What a function resolved to, from what it answered, as the bridge reads
/// it: text alone, or `value` and `text` at least. It is read in one order,
/// the names of its fields, `value`, `options`, `text`, `direction`,
/// `selects`, `errors`, then whether the value is one a message takes, so
/// the first thing wrong with it is the one refused, whichever call it is.
/// A `direction` that is null is none, and any other field that is null is
/// refused, as one of another type is.
fn resolved(answer: &Zval) -> Result<Json, PhpException> {
    if let Some(text) = answer.str() {
        return Ok(json!(text));
    }
    let answer = answer.array().ok_or_else(|| type_error(UNANSWERED))?;
    only(answer, &RESOLVED, "what a function resolved to")?;
    let value = answer.get("value").filter(|value| !value.is_null());
    let value = value.ok_or_else(|| type_error("a function resolves to a value"))?;
    let mut resolved = Map::new();
    if let Some(options) = answer.get("options") {
        resolved.insert("options".to_owned(), self::options(options)?);
    }
    let text = answer.get("text").ok_or_else(|| type_error(UNWRITTEN))?;
    resolved.insert("text".to_owned(), self::text(text)?);
    if let Some(direction) = answer.get("direction").filter(|value| !value.is_null()) {
        resolved.insert("direction".to_owned(), self::direction(direction)?);
    }
    if let Some(selects) = answer.get("selects") {
        let selects = selects
            .bool()
            .ok_or_else(|| type_error("whether a value selects is true or false"))?;
        resolved.insert("selects".to_owned(), json!(selects));
    }
    if let Some(kinds) = answer.get("errors") {
        let kinds = keys(kinds)?;
        for name in &kinds {
            kind(name)?;
        }
        resolved.insert("errors".to_owned(), json!(kinds));
    }
    resolved.insert("value".to_owned(), super::given(value)?);
    Ok(Json::Object(resolved))
}

/// The direction of a resolved value: `ltr` or `rtl`.
fn direction(direction: &Zval) -> Result<Json, PhpException> {
    match direction.str() {
        Some(direction @ ("ltr" | "rtl")) => Ok(json!(direction)),
        Some(other) => Err(value_error(format!(
            "{other} is no direction; it is ltr or rtl"
        ))),
        None => Err(type_error("a direction is ltr or rtl")),
    }
}

/// How a resolved value is written: its text, or `['error' => …]`, the
/// kind of the error that stops it.
fn text(text: &Zval) -> Result<Json, PhpException> {
    if let Some(text) = text.str() {
        return Ok(json!(text));
    }
    let stopped = text.array().filter(|stopped| stopped.len() == 1);
    let error = stopped
        .and_then(|stopped| stopped.get("error"))
        .and_then(Zval::str);
    let error = error.ok_or_else(|| type_error(UNWRITTEN))?;
    Ok(json!({ "error": kind(error)? }))
}

/// The options of a resolved value, by name, each an input as the bridge
/// reads one.
fn options(options: &Zval) -> Result<Json, PhpException> {
    let options = options
        .array()
        .ok_or_else(|| type_error("the options are an array of values"))?;
    let mut read = Map::new();
    for (name, option) in options {
        let option = option.array().ok_or_else(|| type_error(NO_OPTION))?;
        only(option, &OPTION, "an option")?;
        let value = option.get("value").filter(|value| !value.is_null());
        let value = value.ok_or_else(|| type_error(NO_OPTION))?;
        let mut input = Map::new();
        if let Some(options) = option.get("options") {
            input.insert("options".to_owned(), self::options(options)?);
        }
        input.insert("value".to_owned(), super::given(value)?);
        read.insert(name.to_string(), Json::Object(input));
    }
    Ok(Json::Object(read))
}

/// What a selector answered, as the bridge reads it: the keys it matches,
/// best first, and those it finds bad, neither of them null.
fn selection(answer: &Zval) -> Result<Json, PhpException> {
    // `select` is declared to answer an array, so PHP refuses anything
    // else before it gets here; an array without its matches is refused
    // in the same words.
    let unselected = || type_error(UNSELECTED);
    let answer = answer.array().ok_or_else(unselected)?;
    only(answer, &SELECTION, "a selection")?;
    let matches = answer.get("matches").ok_or_else(unselected)?;
    let matches = keys(matches)?;
    let bad = answer.get("bad").map(keys).transpose()?.unwrap_or_default();
    Ok(json!({ "matches": matches, "bad": bad }))
}

/// The strings of `list`, a list of keys or of kinds.
fn keys(list: &Zval) -> Result<Vec<String>, PhpException> {
    let none = || type_error("a list of strings was expected");
    super::texts(list.array().ok_or_else(none)?)
}
