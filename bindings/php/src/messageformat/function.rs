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
use ext_php_rs::types::{ZendClassObject, ZendHashTable, ZendObject, Zval};
use ext_php_rs::zend::{ExecuteData, ExecutorGlobals, ce};
use lunarlight_locale::Tag;
use lunarlight_messageformat::{
    Call, FunctionErrorKind, Input, MessageFunction, Options, Resolved, Selection,
};

use crate::failure::{type_error, value_error};
use crate::thrown::{self, Made};
use crate::{calling, failure, interface};

/// The name of the interface a function that selects implements.
const MESSAGE_FUNCTION: &str = "Lunarlight\\MessageFormat\\MessageFunction";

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
pub(super) fn kind(name: &str) -> Result<FunctionErrorKind, PhpException> {
    FunctionErrorKind::named(name)
        .ok_or_else(|| value_error(format!("{name} is no kind of error a function gives")))
}

/// `function`, a function of an application's own, to be kept.
///
/// # Errors
///
/// A `TypeError` where it is neither a `MessageFunction` nor a callable.
pub(super) fn of(function: &Zval) -> Result<Zval, PhpException> {
    // Under a reference it is the application's to change while it is
    // called, so what is kept is the function itself, and it is kept before
    // an autoloader is asked for it.
    let kept = function.dereference().shallow_clone();
    if selector(&kept).is_some() || calling::callable(&kept).is_ok() {
        Ok(kept)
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
            Some(object) => calling::method(object, "format", &[&asked]),
            None => calling::callable(self.function)
                .and_then(|callable| calling::call(&callable, &[&asked])),
        };
        match called(answered)? {
            Ok(resolved) => Ok(Ok(super::answer::resolved(&resolved)?)),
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
        let (value, keys) = (input(value)?, Keys(keys));
        let locale = locale.as_str();
        let answered = calling::method(object, "select", &[&value, &keys, &locale]);
        match called(answered)? {
            Ok(selected) => Ok(Ok(super::answer::selection(&selected)?)),
            Err(kind) => Ok(Err(kind)),
        }
    }
}

/// Keys as a list of PHP's, made where PHP is handed it: each is read where
/// it is, so that the list holds no memory but PHP's.
#[derive(Clone, Copy)]
struct Keys<'a>(&'a [String]);

impl IntoZval for Keys<'_> {
    const TYPE: DataType = DataType::Array;
    const NULLABLE: bool = false;

    fn set_zval(self, value: &mut Zval, _: bool) -> ext_php_rs::error::Result<()> {
        let mut list = ZendHashTable::new();
        for key in self.0 {
            list.push(key.as_str())?;
        }
        value.set_hashtable(list);
        Ok(())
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
