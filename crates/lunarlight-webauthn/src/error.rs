//! Why a relying party was not built, a ceremony not begun, or what an
//! authenticator handed back refused.

use std::fmt;

use lunarlight_crypto::x509::{ChainError, X509Error};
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
    /// No App ID is given to App Attest, or one is not a Team ID, a dot
    /// and a bundle ID within
    /// [`MOST_APP_ID_BYTES`](crate::MOST_APP_ID_BYTES), or is given twice.
    AppId,
    /// No Android app is given to a key attestation check, or one's
    /// package name is not one, it names no signing certificate or one
    /// twice, or two are of one package.
    AndroidApps,
    /// No origin is given, or one is not an origin a page or an app
    /// writes, or is given twice.
    Origins,
    /// A top origin is not an origin a page writes, or is given twice.
    TopOrigins,
    /// No algorithm is given, or one is given twice or is not one a
    /// passkey signs with here.
    Algorithms,
    /// No format is given but `compound`, or one is given twice or is not
    /// one read here.
    Formats,
    /// A root is not a certificate read here or is given twice, roots are
    /// given for a format that is not allowed or reads no chain itself,
    /// `none` and `compound`, or a format
    /// that has only chains is allowed with no roots while a chain that
    /// reaches none is refused.
    Roots,
    /// Google's status list is not an object whose `entries` names each
    /// certificate by its serial number, or is given where `android-key`
    /// is not allowed.
    StatusList,
    /// The models a relying party takes are not a list
    /// [`Models::to_json`](crate::Models::to_json) writes, are none, or are
    /// given beside what they stand in place of: roots of a format, the
    /// format `none`, or a chain that reaches no root taken.
    Models,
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
    /// An app's stored App Attest key cannot be read.
    AppKey,
    /// What the browser handed back is not the JSON of a passkey's
    /// response of this ceremony, or is longer than
    /// [`MOST_RESPONSE_BYTES`](crate::MOST_RESPONSE_BYTES).
    Response,
    /// The pending ceremony cannot be read, or is of the other ceremony.
    Ceremony,
    /// The challenge was issued longer ago than it stands for, or further
    /// ahead of the moment it is checked at than
    /// [`MOST_SKEW`](crate::MOST_SKEW).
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
    /// An App Attest assertion is not a CBOR map of `signature` and
    /// `authenticatorData`, each bytes, and nothing else.
    Assertion,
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
    /// The attestation's format, or that of a statement of a `compound`
    /// one, is not one read here.
    UnsupportedFormat,
    /// The attestation's format, or that of a statement of a `compound`
    /// one, is not one the relying party allows.
    FormatNotAllowed,
    /// The attestation statement is not written as its format writes one:
    /// a `compound` one holds 2 to
    /// [`MOST_STATEMENTS`](crate::MOST_STATEMENTS) statements, each of a
    /// format other than `compound`.
    AttestationStatement,
    /// A certificate of the attestation cannot be read, as
    /// [`Error::certificate_error`] says.
    Certificate,
    /// The attestation's own certificate is not what its format requires
    /// of one.
    AttestationCertificate,
    /// The attestation's certificate names another authenticator's model
    /// than the authenticator data does.
    Aaguid,
    /// The App Attest key is of an environment, production or
    /// development, that is not taken.
    Environment,
    /// The attestation statement names an algorithm that is not the
    /// passkey's where it must be, does not fit the key that signed it, or
    /// is not one its format signs with.
    AttestationAlgorithm,
    /// The TPM's description of the key it holds cannot be read.
    PubArea,
    /// The key the attestation vouches for is not the passkey's.
    AttestedKey,
    /// The key App Attest certified is not a P-256 key whose SHA-256 is
    /// the key id the app named, or the authenticator data names another.
    KeyId,
    /// What the TPM signed cannot be read, or is not of this key and this
    /// ceremony.
    CertInfo,
    /// The certificate Apple made for the passkey is of another ceremony.
    Nonce,
    /// The Android key's description cannot be read, is of another
    /// ceremony or challenge, or is of a key any app may use, that the
    /// keystore did not make, or, for a passkey, that was not made to sign.
    KeyDescription,
    /// The Android key is kept in software, which the relying party does
    /// not take.
    Software,
    /// The Android key is kept, or was attested, below the security level
    /// the key attestation check takes.
    SecurityLevel,
    /// The Android key's phone is not one its secure hardware says booted
    /// with its bootloader locked and verified boot checking every stage,
    /// which a key attestation check takes alone unless it is told to
    /// trust such a phone.
    RootOfTrust,
    /// The Android key was made for no app the key attestation check
    /// takes, by its package and the certificates it is signed with.
    AndroidApp,
    /// The attestation's signature does not hold.
    AttestationSignature,
    /// A certificate of the Android key's chain is one Google's status
    /// list names, revoked or suspended.
    Revoked,
    /// The day the next issue of the metadata the models were read from was
    /// due is over, so what was reported since is not known.
    ModelsExpired,
    /// The authenticator's model is not among those the relying party
    /// takes, or nothing but the passkey itself vouches for which it is.
    Model,
    /// The authenticator's model was reported revoked or compromised, or as
    /// whatever else the relying party refuses one for.
    ModelStatus,
    /// The attestation's certificates are not a chain, as
    /// [`Error::chain_error`] says.
    Chain,
    /// The attestation's chain reaches none of the relying party's roots, or
    /// none of its model's where the relying party takes models.
    NoRoot,
    /// The assertion's signature does not hold.
    Signature,
    /// The signature counter did not go up, as a passkey or an app's key
    /// that was copied would let it, or an App Attest key's attestation
    /// counts a signature already.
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
            Self::AppId => "app_id",
            Self::AndroidApps => "android_apps",
            Self::Origins => "origins",
            Self::TopOrigins => "top_origins",
            Self::Algorithms => "algorithms",
            Self::Formats => "formats",
            Self::Roots => "roots",
            Self::StatusList => "status_list",
            Self::Models => "models",
            Self::Lifetime => "lifetime",
            Self::User => "user",
            Self::Listed => "listed",
            Self::Random => "random",
            Self::Record => "record",
            Self::AppKey => "app_key",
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
            Self::Assertion => "assertion",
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
            Self::Certificate => "certificate",
            Self::AttestationCertificate => "attestation_certificate",
            Self::Aaguid => "aaguid",
            Self::Environment => "environment",
            Self::AttestationAlgorithm => "attestation_algorithm",
            Self::PubArea => "pub_area",
            Self::AttestedKey => "attested_key",
            Self::KeyId => "key_id",
            Self::CertInfo => "cert_info",
            Self::Nonce => "nonce",
            Self::KeyDescription => "key_description",
            Self::Software => "software",
            Self::SecurityLevel => "security_level",
            Self::RootOfTrust => "root_of_trust",
            Self::AndroidApp => "android_app",
            Self::AttestationSignature => "attestation_signature",
            Self::Revoked => "revoked",
            Self::ModelsExpired => "models_expired",
            Self::Model => "model",
            Self::ModelStatus => "model_status",
            Self::Chain => "chain",
            Self::NoRoot => "no_root",
            Self::Signature => "signature",
            Self::Counter => "counter",
            Self::Unverifiable => "unverifiable",
        }
    }

    /// What is wrong, as a sentence without its full stop: of a response
    /// here, and of a relying party not built or a ceremony not begun by
    /// [`Kind::unbuilt`].
    const fn says(self) -> &'static str {
        match self {
            Self::Configuration
            | Self::RpId
            | Self::AppId
            | Self::AndroidApps
            | Self::Origins
            | Self::TopOrigins
            | Self::Algorithms
            | Self::Formats
            | Self::Roots
            | Self::StatusList
            | Self::Models
            | Self::Lifetime
            | Self::User
            | Self::Listed
            | Self::Random
            | Self::Record
            | Self::AppKey => self.unbuilt(),
            Self::Response => {
                "the response is not the JSON of a passkey's response to this ceremony"
            }
            Self::Ceremony => "the pending ceremony cannot be read, or is of the other ceremony",
            Self::Expired => {
                "the challenge was issued longer ago than it stands for, or ahead of the time it is checked at"
            }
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
            Self::Assertion => {
                "the assertion is not a CBOR map of signature and authenticatorData alone"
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
            Self::Certificate => "a certificate of the attestation cannot be read",
            Self::AttestationCertificate => {
                "the attestation's certificate is not what its format requires"
            }
            Self::Aaguid => {
                "the attestation's certificate names another model than the authenticator data"
            }
            Self::Environment => "the app's key is of an App Attest environment not taken",
            Self::AttestationAlgorithm => {
                "the attestation statement's algorithm is not the passkey's, its key's or its format's"
            }
            Self::PubArea => "the TPM's description of the key cannot be read",
            Self::AttestedKey => "the key the attestation vouches for is not the passkey's",
            Self::KeyId => "the key Apple certified is not the one the app named",
            Self::CertInfo => "what the TPM signed is not of this key and this ceremony",
            Self::Nonce => "the certificate Apple made for the passkey is of another ceremony",
            Self::KeyDescription => {
                "the Android key's description is unreadable, of another challenge, or of a key not made as it must be"
            }
            Self::Software => "the Android key is kept in software",
            Self::SecurityLevel => "the Android key is kept below the security level taken",
            Self::RootOfTrust => "the Android key's phone is unlocked or did not boot verified",
            Self::AndroidApp => "the Android key was made for no app taken",
            Self::AttestationSignature => "the attestation's signature does not hold",
            Self::Revoked => {
                "a certificate of the Android key's chain is one Google's status list names"
            }
            Self::ModelsExpired => "the metadata the models were read from is overdue",
            Self::Model => "the authenticator's model is not one the relying party takes",
            Self::ModelStatus => "the authenticator's model was reported as one refused",
            Self::Chain => "the attestation's certificates are not a chain",
            Self::NoRoot => "the attestation's chain reaches none of the relying party's roots",
            Self::Signature => "the signature does not hold",
            Self::Counter => {
                "the signature counter did not go up, or an attested key has signed before"
            }
            Self::Unverifiable => "the verifier would not check the signature",
        }
    }

    /// What is wrong where a relying party was not built or a ceremony not
    /// begun, as a sentence without its full stop. [`Kind::says`] hands it
    /// only those kinds, so the last of them is the one the other arms
    /// leave.
    const fn unbuilt(self) -> &'static str {
        match self {
            Self::Configuration => {
                "the configuration is not a JSON object of the names a configuration has, each of its type"
            }
            Self::RpId => "the relying party's id is not a domain written in lower case",
            Self::AppId => {
                "the App IDs are none, or one is not a Team ID, a dot and a bundle ID, or is given twice"
            }
            Self::AndroidApps => {
                "the Android apps are none, or one is not a package name with its signing certificates' SHA-256, or is given twice"
            }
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
                "the formats are none but compound, or one is given twice or is not an attestation format read here"
            }
            Self::Roots => {
                "a root is not a certificate or is given twice, is given for a format not allowed or with no chain, or a format of chains alone has none"
            }
            Self::StatusList => {
                "the status list is not an object of entries named by serial numbers, or is given where android-key is not allowed"
            }
            Self::Models => {
                "the models are not a list as one is kept, are none, or are given beside roots, the format none or unrooted chains"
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
            _ => "the app's stored key cannot be read",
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
    /// A certificate of the attestation could not be read.
    Certificate(X509Error),
    /// The attestation's certificates are not a chain.
    Chain(ChainError),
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

    /// A certificate of the attestation could not be read, as `error`
    /// says.
    pub(crate) const fn certificate(error: X509Error) -> Self {
        Self {
            kind: Kind::Certificate,
            cause: Some(Cause::Certificate(error)),
        }
    }

    /// The attestation's certificates are not a chain, as `error` says.
    pub(crate) const fn chain(error: ChainError) -> Self {
        Self {
            kind: Kind::Chain,
            cause: Some(Cause::Chain(error)),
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

    /// Why a certificate of the attestation could not be read, where that
    /// is the reason.
    #[must_use]
    pub const fn certificate_error(&self) -> Option<X509Error> {
        match &self.cause {
            Some(Cause::Certificate(error)) => Some(*error),
            _ => None,
        }
    }

    /// The rule of a chain the attestation's certificates broke, where that
    /// is the reason. A chain that reaches no root is
    /// [`Kind::NoRoot`], which a relying party may allow.
    #[must_use]
    pub const fn chain_error(&self) -> Option<ChainError> {
        match &self.cause {
            Some(Cause::Chain(error)) => Some(*error),
            _ => None,
        }
    }

    /// The refusal it passes on, as an error of its own.
    fn cause(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &self.cause {
            Some(Cause::Key(error)) => Some(error),
            Some(Cause::Crypto(error)) => Some(error),
            Some(Cause::Certificate(error)) => Some(error),
            Some(Cause::Chain(error)) => Some(error),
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
