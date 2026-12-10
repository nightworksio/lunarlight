//! Why a relying party was not built, a ceremony not begun, or what an
//! authenticator handed back refused.

use std::fmt;

use lunarlight_crypto::{CryptoError, KeyError};

/// What was wrong.
///
/// A ceremony is refused by the first check it fails, in the order the
/// kinds are declared in below, from [`Kind::Ceremony`] on, so every
/// implementation names the same one. The kinds are for the caller's logs:
/// a person is shown one refusal whatever the kind, since one that tells a
/// wrong origin from a wrong challenge from a wrong signature answers the
/// questions of whoever probes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The configuration's JSON is not an object of the names a
    /// configuration has, each of its type.
    Configuration,
    /// The relying party's id is not a domain written in lower case.
    RpId,
    /// No origin is given, or one is not an origin a page or an app
    /// writes, or is given twice.
    Origins,
    /// A top origin is not an origin a page writes, or is given twice.
    TopOrigins,
    /// No algorithm is given, or one is given twice or is not one a
    /// passkey signs with here.
    Algorithms,
    /// No format is given, or one is given twice or is not one read here.
    Formats,
    /// A challenge is asked to stand for less than
    /// [`FEWEST_LIFETIME`](crate::FEWEST_LIFETIME) seconds or more than
    /// [`MOST_LIFETIME`](crate::MOST_LIFETIME).
    Lifetime,
    /// The relying party's name, or the user's, is empty or longer than
    /// [`MOST_NAME_BYTES`](crate::MOST_NAME_BYTES), or the user's handle is
    /// not 1 to [`MOST_USER_BYTES`](crate::MOST_USER_BYTES) bytes.
    User,
    /// More than [`MOST_LISTED`](crate::MOST_LISTED) passkeys are listed.
    Listed,
    /// The host gave no random bytes for the challenge.
    Random,
    /// A stored passkey's record cannot be read.
    Record,
    /// What the browser handed back is not the JSON of a passkey's
    /// response of this ceremony, or is longer than
    /// [`MOST_RESPONSE_BYTES`](crate::MOST_RESPONSE_BYTES).
    Response,
    /// The pending ceremony cannot be read, or is of the other ceremony.
    Ceremony,
    /// The challenge was issued longer ago than it stands for.
    Expired,
    /// The passkey is not one the ceremony allowed, or not the one whose
    /// record is given.
    NotAllowed,
    /// The user handle is missing where no passkey was named, or is not
    /// the record's.
    UserHandle,
    /// The client data is not a JSON object of at most
    /// [`MOST_CLIENT_DATA_BYTES`](crate::MOST_CLIENT_DATA_BYTES) with each
    /// member of its type.
    ClientData,
    /// The client data is of another ceremony.
    Type,
    /// The client data's challenge is not the ceremony's.
    Challenge,
    /// The page or the app is not one of the configured origins.
    Origin,
    /// The ceremony ran in a frame of another origin, which the relying
    /// party does not allow.
    CrossOrigin,
    /// The page the frame ran in is not one of the configured top origins.
    TopOrigin,
    /// The attestation object is not a CBOR map of `fmt`, `attStmt` and
    /// `authData`, each of its type, and nothing else.
    AttestationObject,
    /// The authenticator data is not written as its flags say.
    AuthenticatorData,
    /// The authenticator data is for another relying party's id.
    RpIdHash,
    /// The authenticator did not see the user present.
    UserPresent,
    /// The authenticator did not verify the user, which the relying party
    /// requires.
    UserVerified,
    /// The passkey says it is backed up and cannot be.
    BackupState,
    /// The passkey can be backed up where the relying party refuses one
    /// that can, or says otherwise of it than it did when it was
    /// registered.
    BackupEligible,
    /// The passkey's id is longer than [`MOST_ID_BYTES`](crate::MOST_ID_BYTES)
    /// or is not the one the response names.
    Id,
    /// The passkey's algorithm is not one the relying party takes.
    Algorithm,
    /// The passkey's public key cannot be read, or is too short to trust.
    PublicKey,
    /// The attestation's format is not one read here.
    UnsupportedFormat,
    /// The attestation's format is not one the relying party allows.
    FormatNotAllowed,
    /// The attestation statement is not written as its format writes one.
    AttestationStatement,
    /// The attestation statement names another algorithm than the
    /// passkey's.
    AttestationAlgorithm,
    /// The attestation is by a certificate that reaches none of the
    /// relying party's roots.
    NoRoot,
    /// The attestation's signature does not hold.
    AttestationSignature,
    /// The assertion's signature does not hold.
    Signature,
    /// The signature counter did not go up, as a passkey that was copied
    /// would let it.
    Counter,
    /// The verifier would not check the signature, as [`Error::crypto`]
    /// says.
    Unverifiable,
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Configuration => "configuration",
            Self::RpId => "rp_id",
            Self::Origins => "origins",
            Self::TopOrigins => "top_origins",
            Self::Algorithms => "algorithms",
            Self::Formats => "formats",
            Self::Lifetime => "lifetime",
            Self::User => "user",
            Self::Listed => "listed",
            Self::Random => "random",
            Self::Record => "record",
            Self::Response => "response",
            Self::Ceremony => "ceremony",
            Self::Expired => "expired",
            Self::NotAllowed => "not_allowed",
            Self::UserHandle => "user_handle",
            Self::ClientData => "client_data",
            Self::Type => "type",
            Self::Challenge => "challenge",
            Self::Origin => "origin",
            Self::CrossOrigin => "cross_origin",
            Self::TopOrigin => "top_origin",
            Self::AttestationObject => "attestation_object",
            Self::AuthenticatorData => "authenticator_data",
            Self::RpIdHash => "rp_id_hash",
            Self::UserPresent => "user_present",
            Self::UserVerified => "user_verified",
            Self::BackupState => "backup_state",
            Self::BackupEligible => "backup_eligible",
            Self::Id => "id",
            Self::Algorithm => "algorithm",
            Self::PublicKey => "public_key",
            Self::UnsupportedFormat => "unsupported_format",
            Self::FormatNotAllowed => "format_not_allowed",
            Self::AttestationStatement => "attestation_statement",
            Self::AttestationAlgorithm => "attestation_algorithm",
            Self::NoRoot => "no_root",
            Self::AttestationSignature => "attestation_signature",
            Self::Signature => "signature",
            Self::Counter => "counter",
            Self::Unverifiable => "unverifiable",
        }
    }

    /// What is wrong, as a sentence without its full stop.
    const fn says(self) -> &'static str {
        match self {
            Self::Configuration => {
                "the configuration is not a JSON object of the names a configuration has, each of its type"
            }
            Self::RpId => "the relying party's id is not a domain written in lower case",
            Self::Origins => {
                "the origins are none, or one is not an https origin, http on localhost or an Android app's, or is given twice"
            }
            Self::TopOrigins => {
                "a top origin is not an https origin or http on localhost, or is given twice"
            }
            Self::Algorithms => {
                "the algorithms are none, or one is given twice or is not one a passkey signs with here"
            }
            Self::Formats => {
                "the formats are none, or one is given twice or is not an attestation format read here"
            }
            Self::Lifetime => {
                "a challenge stands for 30 seconds at the least and 10 minutes at most"
            }
            Self::User => {
                "a name is empty or longer than 1024 bytes, or the user's handle is not 1 to 64 bytes"
            }
            Self::Listed => "more than 64 passkeys are listed",
            Self::Random => "the host gave no random bytes for the challenge",
            Self::Record => "the passkey's stored record cannot be read",
            Self::Response => {
                "the response is not the JSON of a passkey's response to this ceremony"
            }
            Self::Ceremony => "the pending ceremony cannot be read, or is of the other ceremony",
            Self::Expired => "the challenge was issued longer ago than it stands for",
            Self::NotAllowed => "the passkey is not one this ceremony allowed",
            Self::UserHandle => "the user handle is missing, or is not the passkey's user's",
            Self::ClientData => "the client data is not a JSON object with each member of its type",
            Self::Type => "the client data is of another ceremony",
            Self::Challenge => "the client data's challenge is not the ceremony's",
            Self::Origin => "the page or the app is not one of the configured origins",
            Self::CrossOrigin => "the ceremony ran in a frame of another origin",
            Self::TopOrigin => "the page the frame ran in is not one of the configured top origins",
            Self::AttestationObject => {
                "the attestation object is not a CBOR map of fmt, attStmt and authData alone"
            }
            Self::AuthenticatorData => "the authenticator data is not written as its flags say",
            Self::RpIdHash => "the authenticator data is for another relying party",
            Self::UserPresent => "the authenticator did not see the user present",
            Self::UserVerified => "the authenticator did not verify the user",
            Self::BackupState => "the passkey says it is backed up and cannot be",
            Self::BackupEligible => {
                "the passkey can be backed up where that is refused, or says otherwise of it than it did"
            }
            Self::Id => {
                "the passkey's id is longer than 1023 bytes or not the one the response names"
            }
            Self::Algorithm => "the passkey's algorithm is not one the relying party takes",
            Self::PublicKey => "the passkey's public key cannot be read or is too short to trust",
            Self::UnsupportedFormat => "the attestation's format is not one read here",
            Self::FormatNotAllowed => {
                "the attestation's format is not one the relying party allows"
            }
            Self::AttestationStatement => {
                "the attestation statement is not written as its format writes one"
            }
            Self::AttestationAlgorithm => {
                "the attestation statement names another algorithm than the passkey's"
            }
            Self::NoRoot => {
                "the attestation's certificate reaches none of the relying party's roots"
            }
            Self::AttestationSignature => "the attestation's signature does not hold",
            Self::Signature => "the signature does not hold",
            Self::Counter => "the signature counter did not go up",
            Self::Unverifiable => "the verifier would not check the signature",
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.says())
    }
}

/// Why a relying party was not built, a ceremony not begun, or a response
/// refused: its [`Kind`], with the key's or the verifier's own reason where
/// one of them refused.
///
/// It holds nothing of what was handed over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    kind: Kind,
    cause: Option<Cause>,
}

/// Whose refusal an error passes on.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Cause {
    /// The passkey's key could not be read.
    Key(KeyError),
    /// The verifier would not check a signature.
    Crypto(CryptoError),
}

impl Error {
    /// An error of `kind` alone.
    pub(crate) const fn new(kind: Kind) -> Self {
        Self { kind, cause: None }
    }

    /// The passkey's public key could not be read, as `error` says.
    pub(crate) const fn key(error: KeyError) -> Self {
        Self {
            kind: Kind::PublicKey,
            cause: Some(Cause::Key(error)),
        }
    }

    /// The verifier would not check a signature, as `error` says.
    pub(crate) const fn unverifiable(error: CryptoError) -> Self {
        Self {
            kind: Kind::Unverifiable,
            cause: Some(Cause::Crypto(error)),
        }
    }

    /// What was wrong.
    #[must_use]
    pub const fn reason(&self) -> Kind {
        self.kind
    }

    /// What was wrong, in `snake_case`: the [`name`](Kind::name) of the
    /// [`reason`](Self::reason), the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// Why the passkey's public key could not be read, where that is the
    /// reason.
    #[must_use]
    pub const fn key_error(&self) -> Option<&KeyError> {
        match &self.cause {
            Some(Cause::Key(error)) => Some(error),
            _ => None,
        }
    }

    /// Why the verifier would not check a signature, where that is the
    /// reason.
    #[must_use]
    pub const fn crypto(&self) -> Option<&CryptoError> {
        if let Some(Cause::Crypto(error)) = &self.cause {
            Some(error)
        } else {
            None
        }
    }

    /// The refusal it passes on, as an error of its own.
    fn cause(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &self.cause {
            Some(Cause::Key(error)) => Some(error),
            Some(Cause::Crypto(error)) => Some(error),
            None => None,
        }
    }
}

impl From<Kind> for Error {
    fn from(kind: Kind) -> Self {
        Self::new(kind)
    }
}

/// The reason, then the key's or the verifier's own account of it.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.kind, f)?;
        match self.cause() {
            Some(cause) => write!(f, ": {cause}"),
            None => Ok(()),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause()
    }
}

#[cfg(test)]
mod tests;
