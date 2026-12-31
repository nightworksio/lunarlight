//! `said()`, a method of every exception of the extension: what it said in
//! no language, by the id of its crate's message and its arguments, for a
//! reader that says it in a language of its own.
//!
//! The method is added to a class through its modifier, as a constructor
//! written by hand is. What it answers is written when the exception is
//! made, into a protected property each such class declares, so that a
//! class an application extends keeps it too. It is the array
//! `Said::json()` writes: a private argument is `null`, whatever it is, so
//! nothing a person may not see is kept, or printed where the exception
//! is.

use std::ptr;

use ext_php_rs::builders::{ClassBuilder, ClassProperty, FunctionBuilder};
use ext_php_rs::class::RegisteredClass;
use ext_php_rs::convert::IntoZval;
use ext_php_rs::exception::PhpException;
use ext_php_rs::flags::{DataType, MethodFlags, PropertyFlags};
use ext_php_rs::types::{ZendHashTable, ZendObject, Zval};
use ext_php_rs::zend::ExecuteData;
use lunarlight_said::{Argument, Field, Marking, Said};

use super::Made;
use crate::property;

/// The property what was said is kept in. It is not named `said`, which
/// several exceptions answer as a getter of their own: what a service or a
/// platform said.
const KEPT: &str = "told";

/// Adds `said()` to an exception's class, and the property it reads.
pub(crate) fn saying(class: ClassBuilder) -> ClassBuilder {
    let kept = ClassProperty {
        name: KEPT.to_owned(),
        flags: PropertyFlags::Protected,
        default: Some(Box::new(|| Ok::<_, ext_php_rs::error::Error>(Zval::new()))),
        docs: &[],
        ty: Some(DataType::Array),
        nullable: true,
        readonly: false,
        default_stub: Some("null".to_owned()),
    };
    class.property(kept).method(
        FunctionBuilder::new("said", said).returns(DataType::Array, false, true),
        MethodFlags::Public,
    )
}

/// Writes what `said` holds into `exception`, which `said()` answers.
///
/// # Errors
///
/// None in practice: memory for the arrays.
pub(super) fn written(exception: &mut ZendObject, said: &Said<'_>) -> Result<(), PhpException> {
    // The property is protected, so it is written as the code of the
    // exception's own class, which is of the family that declares it.
    let scope = ptr::from_ref(exception.get_class_entry()).cast_mut();
    let mut kept = array(said)?;
    property::written(exception, scope, KEPT, &mut kept);
    Ok(())
}

/// `said()`: what the exception it is called on said, or `null` where it
/// said it in words alone.
extern "C" fn said(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        if call.parser().parse().is_err() {
            return;
        }
        // A method of an extension runs as the code of the class that
        // declares it, so the protected property is read as its own.
        let kept = call.get_self().and_then(|this| {
            this.get_property::<&Zval>(KEPT)
                .ok()
                .map(Zval::shallow_clone)
        });
        *answered = kept.unwrap_or_default();
    });
}

/// `said` as PHP holds it: `['id' => …, 'arguments' => [name => value]]`,
/// each value as `Said::json()` writes it.
fn array(said: &Said<'_>) -> Result<Zval, PhpException> {
    let mut arguments = ZendHashTable::new();
    for given in said.arguments() {
        let value = match given.marking() {
            Marking::Public => value(given.argument())?,
            Marking::Private => Zval::new(),
        };
        arguments.insert(given.name(), value)?;
    }
    let mut written = ZendHashTable::new();
    written.insert("id", said.id())?;
    written.insert("arguments", arguments)?;
    Ok(written.into_zval(false)?)
}

/// A public argument: a message as an array like its own, a value withheld
/// as `null`, and any other as the field it is.
fn value(argument: &Argument<'_>) -> Result<Zval, PhpException> {
    if let Argument::Said(said) = argument {
        return array(said);
    }
    let value = match Field::of(argument) {
        Some(Field::Text(text)) => text.into_zval(false)?,
        Some(Field::Whole(number)) => number.into_zval(false)?,
        Some(Field::Texts(texts)) => texts.into_zval(false)?,
        None => Zval::new(),
    };
    Ok(value)
}

/// The exceptions that say what a crate's error said, by its message's id.
impl<T: RegisteredClass> Made<T> {
    /// `fields`, saying what `error` says: a crate's refusal, in its own
    /// words and by the id of its message.
    #[cfg(any(
        feature = "cbor",
        feature = "codeowners",
        feature = "config",
        feature = "crawl",
        feature = "crypto",
        feature = "csv",
        feature = "glob",
        feature = "ical",
        feature = "ident",
        feature = "ip",
        feature = "json",
        feature = "jsonld",
        feature = "merge",
        feature = "schedule",
        feature = "secret",
        feature = "sse",
        feature = "toml",
        feature = "units",
        feature = "yaml"
    ))]
    pub(crate) fn of(fields: T, error: &impl lunarlight_said::Says) -> Self {
        Self {
            said: Some(error.said().into_owned()),
            ..Self::new(fields, error.to_string())
        }
    }

    /// `error` held by the object `hold` makes of it, saying what `error`
    /// says: a crate's refusal, in its own words and by the id of its
    /// message.
    #[cfg(feature = "http")]
    pub(crate) fn told<E: lunarlight_said::Says>(
        error: E,
        hold: impl FnOnce(Option<E>) -> T,
    ) -> Self {
        let message = error.to_string();
        let said = Some(error.said().into_owned());
        Self {
            said,
            ..Self::new(hold(Some(error)), message)
        }
    }
}
