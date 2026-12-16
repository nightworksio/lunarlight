//! `Lunarlight\Http\HttpError`: nothing answered a request, and
//! `UnansweredKind`, how far it got before it went unanswered.
//!
//! A client's own account of a failure quotes the URL it failed on, so the
//! error holds both without their credentials, as the crate makes it: its
//! URL and its reason are plain values, and a dump shows them withheld.
//! An application's sender makes one where its client says nothing came
//! back, with the same factory the extension uses.

use ext_php_rs::builders::FunctionBuilder;
use ext_php_rs::convert::IntoZval as _;
use ext_php_rs::flags::{ClassFlags, DataType};
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ExecuteData;

use super::refusal::{Kind, kinds};
use super::{held, url_of};
use crate::cases;
use crate::entries::runtime_exception;
#[cfg(feature = "problem")]
use crate::problem::{Explain, PhpInterfaceExplain};
use crate::thrown::{Made, made_by_factories};

kinds!(
    /// How far a request got before it went unanswered.
    UnansweredKind = "Lunarlight\\Http\\UnansweredKind", default Unsendable, [
        /// It was not sent, as no client sends it as it is written.
        Unsendable = "Unsendable": "unsendable",
        /// It was not sent, as it may not reach the host its URL names.
        Refused = "Refused": "refused",
        /// No connection to the host was made.
        Unconnected = "Unconnected": "unconnected",
        /// The connection broke off before an answer was read.
        Broken = "Broken": "broken",
        /// The host took the connection and did not answer in time.
        TimedOut = "TimedOut": "timed_out",
    ]
);

impl UnansweredKind {
    /// The crate's kind this case is.
    pub(crate) const fn read(self) -> lunarlight_http::UnansweredKind {
        match self {
            Self::Unsendable => lunarlight_http::UnansweredKind::Unsendable,
            Self::Refused => lunarlight_http::UnansweredKind::Refused,
            Self::Unconnected => lunarlight_http::UnansweredKind::Unconnected,
            Self::Broken => lunarlight_http::UnansweredKind::Broken,
            Self::TimedOut => lunarlight_http::UnansweredKind::TimedOut,
        }
    }
}

/// Nothing answered: how far the request got, the URL that was tried and
/// the client's account of why, each without its credentials, and how many
/// times it was tried. A status code, a refusal among them, is a
/// `Response` and never this.
#[php_class]
#[php(name = "Lunarlight\\Http\\HttpError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct HttpError(Option<lunarlight_http::HttpError>);

#[php_impl]
impl HttpError {
    /// The request to `url` went unanswered as `unanswered` says, for the
    /// `reason` the client gives, after `attempts` in all. Each secret of
    /// `url` is taken out of the URL, and out of the reason as the URL
    /// spells it; what else reads as a credential is withheld.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `url` is neither a text, a `Secret` nor a
    /// `SecretText`, and a `ValueError` where `attempts` is below zero.
    #[php(sensitive(url, reason), defaults(attempts = 1))]
    pub fn of(
        unanswered: UnansweredKind,
        url: &Zval,
        reason: &str,
        attempts: i64,
    ) -> PhpResult<Zval> {
        let made = lunarlight_http::HttpError::new(unanswered.read(), &url_of(url)?, reason);
        Self::object(made.after(crate::number::count(attempts, "attempts")?))
    }

    /// How far the request got.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_unanswered(&self) -> PhpResult<UnansweredKind> {
        let kind = held(self.0.as_ref())?.kind();
        Ok(UnansweredKind::of(kind).unwrap_or_default())
    }

    /// The URL that was tried, without its credentials.
    ///
    /// # Errors
    ///
    /// As `unanswered`.
    #[php(getter)]
    pub fn get_url(&self) -> PhpResult<String> {
        super::text_from(self.0.as_ref(), lunarlight_http::HttpError::url)
    }

    /// The client's own account of why, without any credential it quoted.
    ///
    /// # Errors
    ///
    /// As `unanswered`.
    #[php(getter)]
    pub fn get_reason(&self) -> PhpResult<String> {
        super::text_from(self.0.as_ref(), lunarlight_http::HttpError::reason)
    }

    /// How many times it was tried, the first among them.
    ///
    /// # Errors
    ///
    /// As `unanswered`.
    #[php(getter)]
    pub fn get_attempts(&self) -> PhpResult<i64> {
        Ok(i64::from(held(self.0.as_ref())?.attempts()))
    }

    /// Whether a connection was made before it failed.
    ///
    /// # Errors
    ///
    /// As `unanswered`.
    #[php(getter)]
    pub fn get_connected(&self) -> PhpResult<bool> {
        Ok(held(self.0.as_ref())?.connected())
    }

    /// How far the request got, in `snake_case`: the same in every
    /// language.
    ///
    /// # Errors
    ///
    /// As `unanswered`.
    pub fn kind(&self) -> PhpResult<&'static str> {
        Ok(held(self.0.as_ref())?.kind())
    }

    /// The same failure, after `attempts` in all: for what asks again
    /// before it gives up.
    ///
    /// # Errors
    ///
    /// As `unanswered`, and a `ValueError` where `attempts` is below zero.
    pub fn after(&self, attempts: i64) -> PhpResult<Zval> {
        let again = held(self.0.as_ref())?.clone();
        Self::object(again.after(crate::number::count(attempts, "attempts")?))
    }
}

impl HttpError {
    /// `error` as the exception PHP is handed, saying what the crate says.
    ///
    /// # Errors
    ///
    /// Memory for the object.
    pub(crate) fn object(error: lunarlight_http::HttpError) -> PhpResult<Zval> {
        let message = error.to_string();
        Ok(Made::new(Self(Some(error)), message)
            .object()?
            .into_zval(false)?)
    }

    /// `error`, to be thrown.
    pub(crate) fn thrown(error: lunarlight_http::HttpError) -> PhpException {
        let message = error.to_string();
        Made::new(Self(Some(error)), message).thrown()
    }
}

/// The error turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for HttpError {
    fn explain(&self, code: &crate::problem::Code) -> crate::problem::Problem {
        self.0.as_ref().map_or_else(
            || super::unmade(code),
            |error| crate::problem::explained(error, code),
        )
    }
}

/// Registers `UnansweredKind`, whose cases say what may be done next.
///
/// # Errors
///
/// Where PHP refuses the enum, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    let method =
        |name, handler| FunctionBuilder::new(name, handler).returns(DataType::Bool, false, false);
    cases::register::<UnansweredKind>(vec![
        method("unsent", unsent),
        method("refusedBeforeSending", refused_before_sending),
        method("connected", connected),
    ])
}

/// What `ask` says of the case a method of `UnansweredKind` was called on.
fn asked(
    call: &mut ExecuteData,
    answered: &mut Zval,
    ask: fn(lunarlight_http::UnansweredKind) -> bool,
) {
    crate::fault::caught(|| {
        if call.parser().parse().is_err() {
            return;
        }
        let said = cases::this::<UnansweredKind>(call).map(|kind| ask(kind.read()));
        cases::answer(answered, said);
    });
}

/// `UnansweredKind::unsent()`: whether the request provably never left,
/// so one that must not be made twice may be made again.
extern "C" fn unsent(call: &mut ExecuteData, answered: &mut Zval) {
    asked(call, answered, lunarlight_http::UnansweredKind::unsent);
}

/// `UnansweredKind::refusedBeforeSending()`: whether it was refused before
/// it left, which asking again does not answer.
extern "C" fn refused_before_sending(call: &mut ExecuteData, answered: &mut Zval) {
    asked(
        call,
        answered,
        lunarlight_http::UnansweredKind::refused_before_sending,
    );
}

/// `UnansweredKind::connected()`: whether a connection was made before it
/// failed.
extern "C" fn connected(call: &mut ExecuteData, answered: &mut Zval) {
    asked(call, answered, lunarlight_http::UnansweredKind::connected);
}
