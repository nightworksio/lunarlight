//! A crate's refusal, thrown as the exception of the reason PHP names it
//! by.
//!
//! Each such exception holds its reason as a case of an enum of PHP's and
//! the crate's refusal beside it, and its class is the only thing that
//! differs from one component to the next, so they are made here.

use ext_php_rs::class::RegisteredClass;
use ext_php_rs::exception::PhpException;
#[cfg(feature = "webpush")]
use ext_php_rs::types::Zval;

use crate::failure;
use crate::thrown::Made;

/// A crate's refusal, as the extension throws one: what it says, in its
/// words and by the id of its message, and the name of its kind, the same
/// in every language.
pub(crate) trait Refusal: lunarlight_said::Says {
    /// The name of its kind, which a case of PHP's reasons has too.
    fn kind(&self) -> &'static str;
}

#[cfg(feature = "codeowners")]
impl Refusal for lunarlight_codeowners::Error {
    fn kind(&self) -> &'static str {
        Self::kind(*self)
    }
}

#[cfg(feature = "csv")]
impl Refusal for lunarlight_csv::Error {
    fn kind(&self) -> &'static str {
        Self::kind(self)
    }
}

#[cfg(feature = "ical")]
impl Refusal for lunarlight_ical::Error {
    fn kind(&self) -> &'static str {
        Self::kind(self)
    }
}

#[cfg(feature = "merge")]
impl Refusal for lunarlight_merge::Error {
    fn kind(&self) -> &'static str {
        Self::kind(self)
    }
}

#[cfg(feature = "webpush")]
impl Refusal for lunarlight_webpush::Error {
    fn kind(&self) -> &'static str {
        Self::kind(self)
    }
}

/// `error`, to be thrown: the exception of the fields `held` makes of its
/// reason, saying what it says. One of a kind PHP has no case for yet is an
/// `Error` that names it, which no build of the extension's own crate
/// makes: it is made before it is known to be needed, as a closure for it
/// would be code no refusal runs.
#[cfg(any(
    feature = "codeowners",
    feature = "csv",
    feature = "ical",
    feature = "merge"
))]
pub(crate) fn refused<T: RegisteredClass, R: TryFrom<&'static str>>(
    error: &impl Refusal,
    held: impl FnOnce(R) -> T,
) -> PhpException {
    let kind = error.kind();
    let unknown = failure::uncased(kind);
    let made = R::try_from(kind)
        .ok()
        .map(|reason| Made::of(held(reason), error));
    made.map_or(unknown, Made::thrown)
}

/// `error`, to be thrown as `refused` throws one, with `previous` before
/// it: what a port PHP handed over threw. The fields `held` makes of its
/// reason hold the crate's refusal too, which they are explained by.
#[cfg(feature = "webpush")]
pub(crate) fn refused_after<T: RegisteredClass, R: TryFrom<&'static str>, E: Refusal>(
    error: E,
    previous: Option<Zval>,
    held: impl FnOnce(R, E) -> T,
) -> PhpException {
    let kind = error.kind();
    let unknown = failure::uncased(kind);
    let made = R::try_from(kind).ok().map(|reason| Made {
        message: error.to_string(),
        said: Some(lunarlight_said::Says::said(&error).into_owned()),
        fields: held(reason, error),
        previous,
    });
    made.map_or(unknown, Made::thrown)
}
