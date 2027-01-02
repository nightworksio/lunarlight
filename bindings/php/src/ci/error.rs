//! `Lunarlight\Ci\IdTokenError` and its `IdTokenReason`.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_ci::IdTokenError as Refusal;
use lunarlight_said::Says;

use super::Ci;
use crate::entries::runtime_exception;
use crate::failure;
use crate::http::{BaseFault, HttpError, Kind, answered_number, answered_said};
use crate::number::whole;
#[cfg(feature = "problem")]
use crate::problem::made::explained_if_made;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem};
use crate::thrown::{Made, thrown_by_factories};

/// Why the run's ID token is not had, by the name each has in every
/// language.
#[php_enum]
#[php(name = "Lunarlight\\Ci\\IdTokenReason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IdTokenReason {
    /// No CI known here runs this job.
    #[default]
    #[php(value = "no_ci")]
    NoCi,
    /// The CI hands a job no ID token in a way that is read.
    #[php(value = "unsupported")]
    Unsupported,
    /// The CI leaves a name to the job, and none is given: the variable that
    /// holds the token, or the service connection it is for.
    #[php(value = "unnamed")]
    Unnamed,
    /// No variable that holds the token is set.
    #[php(value = "not_set")]
    NotSet,
    /// The CI hands this job no request for a token.
    #[php(value = "not_granted")]
    NotGranted,
    /// The token a request is sent with cannot be written in a header.
    #[php(value = "bad_token")]
    BadToken,
    /// The address for ID tokens is refused, as `$fault` says.
    #[php(value = "address")]
    Address,
    /// The CI answered with a status that is no success.
    #[php(value = "refused")]
    Refused,
    /// The CI answered with more than is read.
    #[php(value = "too_long")]
    TooLong,
    /// The CI answered with no token.
    #[php(value = "unanswered")]
    Unanswered,
    /// The token is no JWT of a length that is read.
    #[php(value = "unreadable")]
    Unreadable,
    /// The token is not meant for the audience asked.
    #[php(value = "audience")]
    Audience,
    /// Nothing answered the request.
    #[php(value = "unreachable")]
    Unreachable,
}

/// Why the run's ID token is not had. It holds no token and no address: a
/// variable is named, and never its value.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Ci\\IdTokenError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct IdTokenError {
    reason: IdTokenReason,
    /// None where PHP made it with no constructor, which it never does of a
    /// final class of an extension.
    refusal: Option<Refusal>,
}

#[php_impl]
impl IdTokenError {
    /// What is wrong.
    #[php(getter)]
    pub fn get_reason(&self) -> IdTokenReason {
        self.reason
    }

    /// The CI the job runs in, where it is known.
    #[php(getter)]
    pub fn get_ci(&self) -> Option<Ci> {
        self.refusal.as_ref()?.ci().and_then(Ci::of)
    }

    /// The status the CI answered with, where it refused.
    #[php(getter)]
    pub fn get_status(&self) -> Option<i64> {
        answered_number(self.refusal.as_ref()?.status())
    }

    /// The most bytes of an answer too long that were read.
    #[php(getter)]
    pub fn get_most(&self) -> Option<i64> {
        self.refusal.as_ref()?.most().map(whole)
    }

    /// What is wrong with the address for ID tokens, where that is why.
    #[php(getter)]
    pub fn get_fault(&self) -> Option<BaseFault> {
        BaseFault::of(self.refusal.as_ref()?.fault()?.kind())
    }

    /// What the CI said of its refusal, with anything that reads as a
    /// credential withheld.
    pub fn answered(&self) -> Option<String> {
        answered_said(self.refusal.as_ref()?.said())
    }

    /// What is wrong.
    pub fn reason(&self) -> IdTokenReason {
        self.reason
    }

    /// What is wrong, in `snake_case`: the name of the reason, the same in
    /// every language.
    pub fn kind(&self) -> &'static str {
        self.reason.into()
    }
}

impl IdTokenError {
    /// The crate's refusal as an exception, with what the client said of an
    /// answer that never came before it. One of a kind PHP has no case for yet
    /// is an `Error` that names it, which no build of the extension's own crate
    /// makes.
    ///
    /// # Errors
    ///
    /// That `Error`, and memory for the exception before it.
    pub(super) fn made(refusal: Refusal) -> Result<Made<Self>, PhpException> {
        let unknown = refusal.kind();
        let reason = IdTokenReason::try_from(refusal.kind())
            .or(Err(unknown))
            .map_err(failure::uncased)?;
        let before = refusal.unanswered_by().cloned();
        let previous = before.map(HttpError::object).transpose()?;
        let message = refusal.to_string();
        // The error has a `said` of its own, what the answer said; this is
        // what the error says, in no language.
        let said = Some(Says::said(&refusal).into_owned());
        let refusal = Some(refusal);
        Ok(Made {
            fields: Self { reason, refusal },
            message,
            said,
            previous,
        })
    }

    /// The same, to be thrown.
    pub(super) fn thrown(refusal: Refusal) -> PhpException {
        Self::made(refusal).map_or_else(std::convert::identity, Made::thrown)
    }
}

/// A refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for IdTokenError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        explained_if_made(self.refusal.as_ref(), code)
    }
}
