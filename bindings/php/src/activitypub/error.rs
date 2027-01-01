//! `Lunarlight\ActivityPub\ActivityPubError` and its `Reason`. It holds no
//! part of a document, a key, a signature or a header.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_activitypub::Error;
use lunarlight_said::Says as _;

use crate::entries::invalid_argument_exception;
use crate::failure;
use crate::http::answered_number;
use crate::number::whole;
#[cfg(feature = "problem")]
use crate::problem::made::explained_if_made;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem};
use crate::thrown::{Made, thrown_by_factories};

/// Why a document, a delivery or an answer was refused, by the name each
/// has in every language.
#[php_enum]
#[php(name = "Lunarlight\\ActivityPub\\Reason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reason {
    /// A document is longer than is read, or a server's answer longer than
    /// its request reads, as `$most` says.
    #[default]
    #[php(value = "too_large")]
    TooLarge,
    /// A document nests deeper than is read.
    #[php(value = "too_deep")]
    TooDeep,
    /// A document is not JSON, or not UTF-8.
    #[php(value = "not_json")]
    NotJson,
    /// An object of a document has a key more than once, which two readers
    /// could each read as another.
    #[php(value = "repeated")]
    Repeated,
    /// A document is not a JSON object.
    #[php(value = "not_object")]
    NotObject,
    /// A document does not name the Activity Streams context.
    #[php(value = "context")]
    Context,
    /// A member that is read is missing.
    #[php(value = "missing")]
    Missing,
    /// A member that is read is not of the type it must be.
    #[php(value = "shape")]
    Shape,
    /// An id, an inbox or a URL is not one the `Ids` take.
    #[php(value = "bad_id")]
    BadId,
    /// A document is not the one it was fetched as, or names another actor
    /// as a key's owner than the one it is.
    #[php(value = "misnamed")]
    Misnamed,
    /// A document that must be an actor's is of another type.
    #[php(value = "not_actor")]
    NotActor,
    /// A document lists no key under the id asked for, or with no PEM.
    #[php(value = "no_key")]
    NoKey,
    /// A key's PEM is not a public key that is read.
    #[php(value = "bad_key")]
    BadKey,
    /// The actor a key names as its owner does not list the key.
    #[php(value = "unconfirmed")]
    Unconfirmed,
    /// An actor names no inbox on its own origin.
    #[php(value = "no_inbox")]
    NoInbox,
    /// A server answered a document as another media type than
    /// `ActivityPub`'s.
    #[php(value = "not_activity_json")]
    NotActivityJson,
    /// A server answered with a status that is not a success, as `$status`
    /// says.
    #[php(value = "status")]
    Status,
    /// A delivery's `Host` is not the host the inbox serves.
    #[php(value = "misdirected")]
    Misdirected,
    /// A delivery's signature names an algorithm no actor's key is used
    /// with, or a key is of a kind no delivery is signed with.
    #[php(value = "algorithm")]
    Algorithm,
    /// A delivery's digest names another body.
    #[php(value = "digest_mismatch")]
    DigestMismatch,
    /// A delivery's digest names no algorithm that is checked.
    #[php(value = "digest_unknown")]
    DigestUnknown,
    /// A delivery's digest is longer than `Inbox::MOST_DIGEST` bytes.
    #[php(value = "digest_too_long")]
    DigestTooLong,
    /// A delivery's digest cannot be read.
    #[php(value = "digest_malformed")]
    DigestMalformed,
    /// A delivery's signature is not the key's.
    #[php(value = "forged")]
    Forged,
    /// A delivery's signature names no key, so no key can be fetched to
    /// check it.
    #[php(value = "keyless")]
    Keyless,
    /// An activity names another actor than the owner of the key that
    /// signed it, or has its own id on another origin than that actor.
    #[php(value = "impersonated")]
    Impersonated,
    /// A delivery's signature is refused by RFC 9421 or the draft it is
    /// written by, or could not be made or checked, as `kind()` names it.
    #[php(value = "signature")]
    Signature,
    /// A `WebFinger` resource is neither an account nor a URL that is read.
    #[php(value = "bad_resource")]
    BadResource,
    /// A `WebFinger` answer names no `ActivityPub` actor.
    #[php(value = "no_actor")]
    NoActor,
    /// A `NodeInfo` discovery document lists no schema that is read.
    #[php(value = "no_schema")]
    NoSchema,
}

/// Why a document, a delivery or an answer was refused: its reason, with
/// the status a server answered or the most bytes of an answer read, where
/// either is the reason.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\ActivityPub\\ActivityPubError")]
#[php(extends(ce = invalid_argument_exception, stub = "\\InvalidArgumentException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct ActivityPubError {
    reason: Reason,
    kind: &'static str,
    /// None where PHP made it with no constructor, which it never does of a
    /// final class of an extension.
    refusal: Option<Error>,
}

#[php_impl]
impl ActivityPubError {
    /// What went wrong.
    #[php(getter)]
    pub fn get_reason(&self) -> Reason {
        self.reason
    }

    /// The status the server answered, where that is the reason.
    #[php(getter)]
    pub fn get_status(&self) -> Option<i64> {
        answered_number(self.refusal.as_ref()?.status())
    }

    /// The most bytes of a server's answer that were read, where it was
    /// longer: the limit that held as the client read it.
    #[php(getter)]
    pub fn get_most(&self) -> Option<i64> {
        self.refusal.as_ref()?.most().map(whole)
    }

    /// What went wrong.
    pub fn reason(&self) -> Reason {
        self.reason
    }

    /// What went wrong, in `snake_case`, the same in every language: the
    /// name of the reason, and for a signature that is refused, the kind
    /// its own refusal names, such as `stale`, `uncovered` or `unsigned`.
    pub fn kind(&self) -> &'static str {
        self.kind
    }
}

impl ActivityPubError {
    /// The crate's refusal, to be thrown, with `previous` before it: what the
    /// source of random bytes threw. A future of the ports that waits is
    /// `None`: the native ports answer at once, so it is an `Error` no call
    /// makes.
    pub(super) fn after(refusal: Option<Error>, previous: Option<Zval>) -> PhpException {
        refusal
            .map(|refusal| Self::made(refusal, previous))
            .ok_or(("it is not done", "a port did not answer at once"))
            .unwrap_or_else(failure::unmet)
    }

    /// The same, with nothing before it.
    pub(super) fn thrown(refusal: Error) -> PhpException {
        Self::made(refusal, None)
    }

    /// The crate's refusal as an exception. One of a kind PHP has no case for
    /// yet is an `Error` that names it, which no build of the extension's own
    /// crate makes.
    fn made(refusal: Error, previous: Option<Zval>) -> PhpException {
        let name = refusal.reason().name();
        let made = Reason::try_from(name).ok().map(|reason| Made {
            message: refusal.to_string(),
            said: Some(refusal.said().into_owned()),
            fields: Self {
                reason,
                kind: refusal.kind(),
                refusal: Some(refusal),
            },
            previous,
        });
        made.map(Made::thrown)
            .ok_or(name)
            .unwrap_or_else(failure::uncased)
    }
}

/// A refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for ActivityPubError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        explained_if_made(self.refusal.as_ref(), code)
    }
}
