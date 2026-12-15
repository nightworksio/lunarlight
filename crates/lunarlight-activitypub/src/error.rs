//! Why a document, a delivery or an answer was refused.

use std::fmt;

use lunarlight_http::TooLong;
use lunarlight_signature::cavage::{Refused, SignatureError};
use lunarlight_signature::digest::Unnamed;

/// What went wrong.
///
/// None of them holds what was refused. A document holds whatever its
/// server wrote, and a delivery's headers may carry a credential, so an
/// error says what kind of thing was wrong, and the status where a server
/// answered one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Kind {
    /// A document is longer than is read, or a server's answer longer than
    /// its request reads.
    TooLarge,
    /// A document nests deeper than is read.
    TooDeep,
    /// A document is not JSON, or not UTF-8.
    NotJson,
    /// An object of a document has a key more than once. Readers differ on
    /// which of the two they keep, so a document that holds one could be
    /// read as one thing here and as another by the next reader.
    Repeated,
    /// A document is not a JSON object.
    NotObject,
    /// A document does not name the Activity Streams context.
    Context,
    /// A member that is read is missing.
    Missing,
    /// A member that is read is not of the type it must be.
    Shape,
    /// An id, an inbox or a URL is not one the [`Ids`](crate::Ids) take.
    BadId,
    /// A document is not the one it was fetched as, or names another actor
    /// as a key's owner than the one it is.
    Misnamed,
    /// A document that must be an actor's is of another type.
    NotActor,
    /// A document lists no key under the id asked for, or with no PEM.
    NoKey,
    /// A key's PEM is not a public key that is read.
    BadKey,
    /// The actor a key names as its owner does not list the key.
    Unconfirmed,
    /// An actor names no inbox on its own origin.
    NoInbox,
    /// A server answered a document as another media type than
    /// `ActivityPub`'s.
    NotActivityJson,
    /// A server answered with a status that is not a success.
    Status,
    /// A delivery's `Host` is not the host the inbox serves.
    Misdirected,
    /// A delivery's signature names an algorithm no actor's key is used
    /// with, or a key is of a kind no delivery is signed with.
    Algorithm,
    /// A delivery's `Digest` or `Content-Digest` does not name its body, as
    /// the reason says.
    Digest(Unnamed),
    /// A delivery's signature is not the key's.
    Forged,
    /// An activity names another actor than the owner of the key that
    /// signed it, or has its own id on another origin than that actor.
    Impersonated,
    /// A delivery's signature is refused by the draft it is written by, or
    /// could not be made or checked: [`Error::signature`] says why.
    Signature,
    /// A `WebFinger` resource is neither an account nor a URL that is read.
    BadResource,
    /// A `WebFinger` answer names no `ActivityPub` actor.
    NoActor,
    /// A `NodeInfo` discovery document lists no schema that is read.
    NoSchema,
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TooLarge => "too_large",
            Self::TooDeep => "too_deep",
            Self::NotJson => "not_json",
            Self::Repeated => "repeated",
            Self::NotObject => "not_object",
            Self::Context => "context",
            Self::Missing => "missing",
            Self::Shape => "shape",
            Self::BadId => "bad_id",
            Self::Misnamed => "misnamed",
            Self::NotActor => "not_actor",
            Self::NoKey => "no_key",
            Self::BadKey => "bad_key",
            Self::Unconfirmed => "unconfirmed",
            Self::NoInbox => "no_inbox",
            Self::NotActivityJson => "not_activity_json",
            Self::Status => "status",
            Self::Misdirected => "misdirected",
            Self::Algorithm => "algorithm",
            Self::Digest(Unnamed::Mismatch { .. }) => "digest_mismatch",
            Self::Digest(Unnamed::Unknown) => "digest_unknown",
            Self::Digest(Unnamed::TooLong { .. }) => "digest_too_long",
            Self::Digest(_) => "digest_malformed",
            Self::Forged => "forged",
            Self::Impersonated => "impersonated",
            Self::Signature => "signature",
            Self::BadResource => "bad_resource",
            Self::NoActor => "no_actor",
            Self::NoSchema => "no_schema",
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge => f.write_str("the document is longer than is read"),
            Self::TooDeep => f.write_str("the document nests deeper than is read"),
            Self::NotJson => f.write_str("the document is not JSON"),
            Self::Repeated => f.write_str("the document has an object with a key more than once"),
            Self::NotObject => f.write_str("the document is not a JSON object"),
            Self::Context => f.write_str("the document does not name the Activity Streams context"),
            Self::Missing => f.write_str("the document lacks a member that is read"),
            Self::Shape => f.write_str("the document has a member that is not of the type it must be"),
            Self::BadId => f.write_str(
                "the id is not an HTTPS URL naming a host, written as a URL parser writes it",
            ),
            Self::Misnamed => f.write_str(
                "the document is not the one it was fetched as, or names another actor as the key's owner",
            ),
            Self::NotActor => f.write_str("the document is not an actor's"),
            Self::NoKey => f.write_str("the document holds no key under the id asked for"),
            Self::BadKey => f.write_str("the key's PEM is not a public key that is read"),
            Self::Unconfirmed => {
                f.write_str("the actor the key names as its owner does not list the key")
            }
            Self::NoInbox => f.write_str("the actor names no inbox on its own origin"),
            Self::NotActivityJson => {
                f.write_str("the server did not answer the document as ActivityPub JSON")
            }
            Self::Status => f.write_str("the server did not answer with a success"),
            Self::Misdirected => f.write_str("the delivery was signed for another host"),
            Self::Algorithm => f.write_str(
                "the signature names an algorithm no actor's key is used with, or the key is of a kind no delivery is signed with",
            ),
            Self::Digest(unnamed) => write!(f, "the delivery's digest does not name its body: {unnamed}"),
            Self::Forged => f.write_str("the delivery's signature is not the key's"),
            Self::Impersonated => f.write_str(
                "the activity names an actor other than the owner of the key that signed it, or has its id on another origin",
            ),
            Self::Signature => f.write_str("the delivery's signature is refused"),
            Self::BadResource => {
                f.write_str("the resource is neither an account nor a URL that is read")
            }
            Self::NoActor => f.write_str("the WebFinger answer names no ActivityPub actor"),
            Self::NoSchema => f.write_str("the NodeInfo discovery lists no schema that is read"),
        }
    }
}

/// Why something was refused: its [`Kind`], with the status a server
/// answered, or the signature's own refusal, where either is the reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    kind: Kind,
    status: Option<u16>,
    long: Option<TooLong>,
    signature: Option<SignatureError>,
}

impl Error {
    /// An error of `kind` alone.
    pub(crate) const fn new(kind: Kind) -> Self {
        Self {
            kind,
            status: None,
            long: None,
            signature: None,
        }
    }

    /// The server answered `status`, which is not a success.
    pub(crate) fn answered(status: u16) -> Self {
        Self {
            status: Some(status),
            ..Self::new(Kind::Status)
        }
    }

    /// What went wrong.
    #[must_use]
    pub const fn reason(&self) -> Kind {
        self.kind
    }

    /// What went wrong, in `snake_case`, the same in every language: the
    /// [`name`](Kind::name) of the [`reason`](Self::reason), and for a
    /// signature that is refused, the kind its own refusal names, such as
    /// `stale`, `uncovered` or `unsigned`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match &self.signature {
            Some(signature) => signature.kind(),
            None => self.kind.name(),
        }
    }

    /// The status the server answered, where that is the reason.
    #[must_use]
    pub const fn status(&self) -> Option<u16> {
        self.status
    }

    /// The most bytes of a server's answer that were read, where it was
    /// longer: the limit that held as the client read it, which may be less
    /// than the request asked for where an egress policy reads less.
    #[must_use]
    pub const fn most(&self) -> Option<usize> {
        match self.long {
            Some(long) => long.most(),
            None => None,
        }
    }

    /// Why the signature was refused, or could not be made or checked,
    /// where that is the reason.
    #[must_use]
    pub const fn signature(&self) -> Option<&SignatureError> {
        self.signature.as_ref()
    }
}

impl From<Kind> for Error {
    fn from(kind: Kind) -> Self {
        Self::new(kind)
    }
}

impl From<SignatureError> for Error {
    fn from(error: SignatureError) -> Self {
        Self {
            signature: Some(error),
            ..Self::new(Kind::Signature)
        }
    }
}

impl From<Refused> for Error {
    fn from(refused: Refused) -> Self {
        SignatureError::Refused(refused).into()
    }
}

/// An answer longer than is read, named by the limit that held.
impl From<TooLong> for Error {
    fn from(long: TooLong) -> Self {
        Self {
            long: Some(long),
            ..Self::new(Kind::TooLarge)
        }
    }
}

/// The reason, then the most bytes read of an answer too long, the status
/// or the signature's refusal where there is one.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(signature) = &self.signature {
            return write!(f, "{}: {signature}", self.kind);
        }
        fmt::Display::fmt(&self.kind, f)?;
        if let Some(long) = self.long {
            write!(f, "{}", long.clause())?;
        }
        if let Some(status) = self.status {
            write!(f, " ({status})")?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.signature
            .as_ref()
            .map(|signature| signature as &(dyn std::error::Error + 'static))
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error as _;

    use lunarlight_signature::digest::Hash;

    use super::*;

    #[test]
    fn every_kind_has_a_name_and_reads_as_a_sentence() {
        let kinds = [
            (Kind::TooLarge, "too_large"),
            (Kind::TooDeep, "too_deep"),
            (Kind::NotJson, "not_json"),
            (Kind::Repeated, "repeated"),
            (Kind::NotObject, "not_object"),
            (Kind::Context, "context"),
            (Kind::Missing, "missing"),
            (Kind::Shape, "shape"),
            (Kind::BadId, "bad_id"),
            (Kind::Misnamed, "misnamed"),
            (Kind::NotActor, "not_actor"),
            (Kind::NoKey, "no_key"),
            (Kind::BadKey, "bad_key"),
            (Kind::Unconfirmed, "unconfirmed"),
            (Kind::NoInbox, "no_inbox"),
            (Kind::NotActivityJson, "not_activity_json"),
            (Kind::Status, "status"),
            (Kind::Misdirected, "misdirected"),
            (Kind::Algorithm, "algorithm"),
            (
                Kind::Digest(Unnamed::Mismatch { hash: Hash::Sha256 }),
                "digest_mismatch",
            ),
            (Kind::Digest(Unnamed::Unknown), "digest_unknown"),
            (
                Kind::Digest(Unnamed::TooLong { most: 1 }),
                "digest_too_long",
            ),
            (Kind::Digest(Unnamed::Malformed), "digest_malformed"),
            (Kind::Forged, "forged"),
            (Kind::Impersonated, "impersonated"),
            (Kind::Signature, "signature"),
            (Kind::BadResource, "bad_resource"),
            (Kind::NoActor, "no_actor"),
            (Kind::NoSchema, "no_schema"),
        ];
        let mut sentences = Vec::new();
        for (kind, name) in kinds {
            assert_eq!(kind.name(), name);
            let error = Error::from(kind);
            assert_eq!(error.kind(), name);
            assert_eq!(error.reason(), kind);
            assert_eq!(error.status(), None);
            assert!(error.signature().is_none());
            assert!(error.source().is_none());
            let sentence = error.to_string();
            assert!(sentence.starts_with("the "), "{sentence}");
            assert!(!sentences.contains(&sentence), "{sentence}");
            sentences.push(sentence);
        }
    }

    #[test]
    fn a_status_is_shown_and_a_signature_s_refusal_names_the_kind() {
        let answered = Error::answered(410);
        assert_eq!(answered.kind(), "status");
        assert_eq!(answered.status(), Some(410));
        assert_eq!(
            answered.to_string(),
            "the server did not answer with a success (410)"
        );
        let refused = Error::from(Refused::Stale);
        assert_eq!(refused.reason(), Kind::Signature);
        assert_eq!(refused.kind(), "stale");
        assert!(refused.source().is_some());
        assert_eq!(
            refused.signature(),
            Some(&SignatureError::Refused(Refused::Stale))
        );
        assert!(refused.to_string().starts_with(
            "the delivery's signature is refused: the signature was made too long ago"
        ));
    }
}
