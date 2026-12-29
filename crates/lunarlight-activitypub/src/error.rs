//! Why a document, a delivery or an answer was refused.

use std::fmt;

use lunarlight_http::TooLong;
use lunarlight_said::{Message, Said, Says};
use lunarlight_signature::digest::Unnamed;
use lunarlight_signature::{cavage, message};

use crate::messages;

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
    /// A delivery's signature names no key, so no key can be fetched to
    /// check it.
    Keyless,
    /// An activity names another actor than the owner of the key that
    /// signed it, or has its own id on another origin than that actor.
    Impersonated,
    /// A delivery's signature is refused by RFC 9421 or the draft it is
    /// written by, or could not be made or checked: [`Error::signature`]
    /// says why.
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
            Self::Keyless => "keyless",
            Self::Impersonated => "impersonated",
            Self::Signature => "signature",
            Self::BadResource => "bad_resource",
            Self::NoActor => "no_actor",
            Self::NoSchema => "no_schema",
        }
    }
}

impl Kind {
    fn message(&self) -> Message<'_> {
        match self {
            Self::TooLarge => messages::kind_too_large(),
            Self::TooDeep => messages::kind_too_deep(),
            Self::NotJson => messages::kind_not_json(),
            Self::Repeated => messages::kind_repeated(),
            Self::NotObject => messages::kind_not_object(),
            Self::Context => messages::kind_context(),
            Self::Missing => messages::kind_missing(),
            Self::Shape => messages::kind_shape(),
            Self::BadId => messages::kind_bad_id(),
            Self::Misnamed => messages::kind_misnamed(),
            Self::NotActor => messages::kind_not_actor(),
            Self::NoKey => messages::kind_no_key(),
            Self::BadKey => messages::kind_bad_key(),
            Self::Unconfirmed => messages::kind_unconfirmed(),
            Self::NoInbox => messages::kind_no_inbox(),
            Self::NotActivityJson => messages::kind_not_activity_json(),
            Self::Status => messages::kind_status(),
            Self::Misdirected => messages::kind_misdirected(),
            Self::Algorithm => messages::kind_algorithm(),
            Self::Digest(unnamed) => messages::kind_digest(unnamed),
            Self::Forged => messages::kind_forged(),
            Self::Keyless => messages::kind_keyless(),
            Self::Impersonated => messages::kind_impersonated(),
            Self::Signature => messages::kind_signature(),
            Self::BadResource => messages::kind_bad_resource(),
            Self::NoActor => messages::kind_no_actor(),
            Self::NoSchema => messages::kind_no_schema(),
        }
    }
}

lunarlight_said::says!(Kind);

/// Why a delivery's signature was refused, or could not be made or
/// checked, as `lunarlight-signature` says it of the scheme it is written
/// by.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refusal {
    /// By the draft RFC 9421 came of, a `Signature` header alone.
    Draft(cavage::SignatureError),
    /// By RFC 9421, before the signature's bytes are checked.
    Shown(message::Refused),
    /// By RFC 9421, as the signature was made or checked.
    Message(message::SignatureError),
}

impl Refusal {
    /// The kind the refusal names, in `snake_case`, such as `stale`,
    /// `uncovered` or `unsigned`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Draft(error) => error.kind(),
            Self::Shown(refused) => refused.kind(),
            Self::Message(error) => error.kind(),
        }
    }

    /// The refusal, as the error of its scheme.
    fn error(&self) -> &(dyn std::error::Error + 'static) {
        match self {
            Self::Draft(error) => error,
            Self::Shown(refused) => refused,
            Self::Message(error) => error,
        }
    }
}

/// The refusal as its scheme words it.
impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.error(), f)
    }
}

impl Says for Refusal {
    fn said(&self) -> Said<'_> {
        match self {
            Self::Draft(error) => error.said(),
            Self::Shown(refused) => refused.said(),
            Self::Message(error) => error.said(),
        }
    }
}

impl std::error::Error for Refusal {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(self.error())
    }
}

/// Why something was refused: its [`Kind`], with the status a server
/// answered, or the signature's own refusal, where either is the reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    kind: Kind,
    status: Option<u16>,
    long: Option<TooLong>,
    signature: Option<Refusal>,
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
        TooLong::most_of(self.long)
    }

    /// Why the signature was refused, or could not be made or checked,
    /// where that is the reason.
    #[must_use]
    pub const fn signature(&self) -> Option<&Refusal> {
        self.signature.as_ref()
    }
}

/// A signature refused, or not made or checked, for `refusal`.
impl From<Refusal> for Error {
    fn from(refusal: Refusal) -> Self {
        Self {
            signature: Some(refusal),
            ..Self::new(Kind::Signature)
        }
    }
}

impl From<Kind> for Error {
    fn from(kind: Kind) -> Self {
        Self::new(kind)
    }
}

/// A signature that does not hold is a forged delivery, which its kind
/// says whole; any other reason is the signature's.
impl From<cavage::SignatureError> for Error {
    fn from(error: cavage::SignatureError) -> Self {
        match error {
            cavage::SignatureError::Forged => Self::new(Kind::Forged),
            error => Refusal::Draft(error).into(),
        }
    }
}

impl From<cavage::Refused> for Error {
    fn from(refused: cavage::Refused) -> Self {
        cavage::SignatureError::Refused(refused).into()
    }
}

/// As the draft's: a signature that does not hold is a forged delivery.
impl From<message::SignatureError> for Error {
    fn from(error: message::SignatureError) -> Self {
        match error {
            message::SignatureError::Forged => Self::new(Kind::Forged),
            error => Refusal::Message(error).into(),
        }
    }
}

impl From<message::Refused> for Error {
    fn from(refused: message::Refused) -> Self {
        Refusal::Shown(refused).into()
    }
}

impl From<message::BaseError> for Error {
    fn from(error: message::BaseError) -> Self {
        message::SignatureError::Base(error).into()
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
impl Error {
    fn message(&self) -> Message<'_> {
        if let Some(signature) = &self.signature {
            return lunarlight_said::joined::because(&self.kind, signature);
        }
        let said = match self.most() {
            Some(most) => messages::part_limit(&self.kind, most),
            None => self.kind.message(),
        };
        match self.status {
            Some(status) => messages::part_status(&said, status).into_owned(),
            None => said,
        }
    }
}

lunarlight_said::says!(Error);

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.signature.as_ref().map(Refusal::error)
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error as _;

    use lunarlight_crypto::Algorithm;
    use lunarlight_signature::cavage::{Refused, SignatureError};
    use lunarlight_signature::digest::Hash;
    use lunarlight_signature::message::BaseError;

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
            (Kind::Keyless, "keyless"),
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
            let id = match kind {
                Kind::Digest(_) => "digest",
                _ => name,
            };
            assert_eq!(error.said().id(), format!("activitypub.kind.{id}"));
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
        assert_eq!(
            answered.said().json(),
            r#"{"id":"activitypub.part.status","arguments":{"what":{"id":"activitypub.kind.status","arguments":{}},"status":410}}"#
        );
        let refused = Error::from(Refused::Stale);
        assert_eq!(refused.reason(), Kind::Signature);
        assert_eq!(refused.kind(), "stale");
        assert!(refused.source().is_some());
        assert_eq!(
            refused.signature(),
            Some(&Refusal::Draft(SignatureError::Refused(Refused::Stale)))
        );
        assert!(refused.to_string().starts_with(
            "the delivery's signature is refused: the signature was made too long ago"
        ));
        assert_eq!(
            refused.said().json(),
            r#"{"id":"said.joined.because","arguments":{"what":{"id":"activitypub.kind.signature","arguments":{}},"reason":{"id":"signature.draft.stale","arguments":{}}}}"#
        );
    }

    #[test]
    fn a_signature_that_does_not_hold_is_a_forged_delivery() {
        let forged = Error::from(SignatureError::Forged);
        assert_eq!(forged.reason(), Kind::Forged);
        assert_eq!(forged.kind(), "forged");
        assert_eq!(forged.signature(), None);
        assert!(forged.source().is_none());
        assert_eq!(forged, Error::from(Kind::Forged));
        assert_eq!(
            Error::from(message::SignatureError::Forged),
            Error::from(Kind::Forged)
        );
    }

    #[test]
    fn each_scheme_s_refusal_names_its_kind_and_says_itself() {
        let refusals = [
            (
                Error::from(Refused::Stale),
                "stale",
                "signature.draft.stale",
            ),
            (
                Error::from(message::Refused::Lasting),
                "lasting",
                "signature.shown.lasting",
            ),
            (
                Error::from(BaseError::Missing {
                    component: "@path".to_owned(),
                }),
                "missing",
                "signature.base.missing",
            ),
            (
                Error::from(message::SignatureError::Algorithm {
                    used: Algorithm::Ed25519,
                }),
                "algorithm",
                "signature.algorithm.parameter",
            ),
        ];
        for (error, kind, id) in refusals {
            assert_eq!(error.reason(), Kind::Signature);
            assert_eq!(error.kind(), kind);
            let refusal = error.signature().unwrap();
            assert_eq!(refusal.kind(), kind);
            assert_eq!(refusal.said().id(), id);
            let words = refusal.to_string();
            assert!(
                error.to_string().ends_with(&format!(": {words}")),
                "{error}"
            );
            assert_eq!(error.source().map(ToString::to_string), Some(words.clone()));
            assert_eq!(refusal.source().map(ToString::to_string), Some(words));
        }
    }

    #[test]
    fn an_answer_too_long_says_the_limit_that_held_where_one_did() {
        let long = "the document is longer than is read";
        for (most, sentence) in [
            (1, format!("{long}, which is 1 byte")),
            (9, format!("{long}, which is 9 bytes")),
            (usize::MAX, long.to_owned()),
        ] {
            let error = Error::from(TooLong::new(most));
            assert_eq!(error.to_string(), sentence);
        }
    }
}
