//! The constructor of a class only the extension makes.
//!
//! Such a class has no constructor of PHP's to call: its objects come from
//! a factory or from another object's method. A class with no constructor
//! at all is one `new` makes empty, so each is given a private one, which
//! PHP refuses from outside the class as it refuses any private
//! constructor, and which throws where reflection reaches it.

use ext_php_rs::builders::{ClassBuilder, FunctionBuilder};
use ext_php_rs::exception::PhpException;
use ext_php_rs::flags::MethodFlags;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ExecuteData;

/// Adds the constructor of a class only the extension makes: a private one,
/// so PHP refuses `new` from outside it, as it refuses any private
/// constructor.
pub(crate) fn made_by_factories(class: ClassBuilder) -> ClassBuilder {
    class.method(
        FunctionBuilder::new("__construct", unmade),
        MethodFlags::Private,
    )
}

/// Adds the constructor of an exception only the extension makes, as
/// [`made_by_factories`] adds it, and `said()`, which answers what the
/// exception said in no language.
pub(crate) fn thrown_by_factories(class: ClassBuilder) -> ClassBuilder {
    super::saying(made_by_factories(class))
}

/// The private constructor, which only reflection reaches.
extern "C" fn unmade(_: &mut ExecuteData, _: &mut Zval) {
    crate::fault::caught(|| {
        unmade_object().throw();
    });
}

#[cfg(any(
    feature = "activitypub",
    feature = "config",
    feature = "gateway",
    feature = "ical",
    feature = "mail",
    feature = "oauth",
    feature = "schedule",
    feature = "token",
    feature = "toml",
    feature = "webpush",
    feature = "yaml"
))]
/// What the private constructor of a class whose fields have no default
/// answers, where reflection reaches it: the refusal PHP's `new` meets in
/// every class only the extension makes.
///
/// # Errors
///
/// Always.
pub(crate) fn never_made<T>() -> Result<T, PhpException> {
    Err(unmade_object())
}

/// That an object of a class only the extension makes was not made by
/// it: what PHP's `new` meets, and what a private constructor answers
/// where reflection reaches it.
#[cold]
pub(crate) fn unmade_object() -> PhpException {
    crate::failure::failed("the object is not made", "only the extension makes one")
}
