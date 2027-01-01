//! The extension's exceptions, as `Lunarlight\Webhook\Refused`,
//! `Lunarlight\Locale\TagError` and `Lunarlight\Redact\TooMany`.
//!
//! Each is a `#[php_class]` that extends the SPL exception its refusal
//! extends in every language, so a `catch` of that class catches it, and
//! its fields are read-only properties served by getters. ext-php-rs gives
//! its objects the file, the line and the trace of where they are made.
//!
//! ext-php-rs cannot declare a readonly typed property, and a constructor
//! of its own cannot reach the object it makes, which an exception's
//! message is written into. So a class that PHP may construct has a
//! constructor written by hand, added through `#[php(modifier)]`: it reads
//! its arguments, keeps the fields, and writes the message and the
//! throwable before it in `Exception`'s scope, as `Exception::__construct`
//! writes them. The extension makes its own refusals the same way. A
//! messageformat `FunctionError` is one an application makes and the
//! extension reads, so a build of messageformat alone throws none.
//!
//! Each also answers `said()`: what its crate said of it in no language,
//! by the id of the crate's message and its public arguments, so that an
//! application says it in a language of its own.

use std::ptr;

use ext_php_rs::class::RegisteredClass;
use ext_php_rs::convert::IntoZval;
use ext_php_rs::exception::PhpException;
use ext_php_rs::types::{ZendObject, Zval};
use ext_php_rs::zend::ce;
use lunarlight_said::Said;

use crate::property;

#[cfg(thrown_unmade)]
mod unmade;
#[cfg(thrown_made_by_factories)]
pub(crate) use unmade::made_by_factories;
#[cfg(thrown_unmade)]
pub(crate) use unmade::thrown_by_factories;
// What reads an object only the extension makes: `schedule`, `yaml`, and
// `secret` with every component that turns it on.
#[cfg(thrown_never_made)]
pub(crate) use unmade::never_made;
// What tells that an object only the extension makes was not made by it:
// `yaml`, `secret` with every component that turns it on, and the
// explanation of an error PHP made with no constructor.
#[cfg(any(
    feature = "secret",
    feature = "yaml",
    all(
        feature = "problem",
        any(
            feature = "activitypub",
            feature = "ci",
            feature = "codeowners",
            feature = "config",
            feature = "gateway",
            feature = "ical",
            feature = "mail",
            feature = "messageformat",
            feature = "oauth",
            feature = "openid",
            feature = "statement",
            feature = "token",
            feature = "toml",
            feature = "webpush"
        )
    )
))]
pub(crate) use unmade::unmade_object;

mod saying;
pub(crate) use saying::saying;
#[cfg(thrown_constructed)]
mod constructed;
#[cfg(thrown_constructed)]
pub(crate) use constructed::construct;
#[cfg(all(debug_assertions, thrown_constructed))]
pub(crate) use constructed::no_object;

/// An exception: its fields, its message, what it said in no language,
/// and the throwable before it.
pub(crate) struct Made<T> {
    pub(crate) fields: T,
    pub(crate) message: String,
    /// What its crate said of it, which `said()` answers: none where it is
    /// said in words alone.
    pub(crate) said: Option<Said<'static>>,
    pub(crate) previous: Option<Zval>,
}

impl<T: RegisteredClass> Made<T> {
    /// `fields`, saying `message`, with nothing before it.
    pub(crate) fn new(fields: T, message: impl Into<String>) -> Self {
        Self {
            fields,
            message: message.into(),
            said: None,
            previous: None,
        }
    }
}

#[cfg(thrown_made)]
impl<T: RegisteredClass> Made<T> {
    /// The exception, as an object of its class.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the message.
    pub(crate) fn object(
        self,
    ) -> Result<ext_php_rs::boxed::ZBox<ext_php_rs::types::ZendClassObject<T>>, PhpException> {
        let mut object = ext_php_rs::types::ZendClassObject::new(self.fields);
        let (exception, said) = (object.get_mut_zend_obj(), self.said.as_ref());
        written(exception, &self.message, said, self.previous)?;
        Ok(object)
    }

    /// The exception, to be thrown.
    pub(crate) fn thrown(self) -> PhpException {
        let object = self
            .object()
            .and_then(|object| object.into_zval(false).map_err(PhpException::from));
        object.map_or_else(std::convert::identity, |object| {
            PhpException::new(String::new(), 0, ce::exception()).with_object(object)
        })
    }
}

#[cfg(feature = "openid")]
/// The throwable `value` holds, as the one before an exception.
///
/// # Errors
///
/// A `TypeError` where it holds something else.
pub(crate) fn throwable(value: &Zval, name: &str) -> Result<Zval, PhpException> {
    value
        .object()
        .filter(|object| object.instance_of(ce::throwable()))
        .map(|_| value.shallow_clone())
        .ok_or_else(|| crate::cases::invalid(name))
}

/// Writes `message` and `previous` into `exception`, as
/// `Exception::__construct` writes them, and what was `said`, which
/// `said()` answers.
fn written(
    exception: &mut ZendObject,
    message: &str,
    said: Option<&Said<'static>>,
    previous: Option<Zval>,
) -> Result<(), PhpException> {
    // `Exception` declares both, `previous` as its own private property.
    let scope = ptr::from_ref(ce::exception()).cast_mut();
    let mut message = message.into_zval(false)?;
    property::written(exception, scope, "message", &mut message);
    if let Some(mut previous) = previous {
        property::written(exception, scope, "previous", &mut previous);
    }
    if let Some(said) = said {
        saying::written(exception, said)?;
    }
    Ok(())
}
