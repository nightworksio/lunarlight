//! Why a relying party was not built, a ceremony not begun, or what an
//! authenticator handed back refused.

use lunarlight_crypto::x509::{ChainError, X509Error};
use lunarlight_crypto::{CryptoError, KeyError};
use lunarlight_said::{Message, Says};

use crate::messages;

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
    /// The browser does not name the page the frame ran in, and the
    /// relying party does not take that ([`UnnamedTop`]), or the page is
    /// not one of the configured top origins.
    ///
    /// [`UnnamedTop`]: crate::UnnamedTop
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

    /// What is wrong, as a sentence without its full stop.
    const fn message(self) -> Message<'static> {
        match self {
            Self::Configuration => messages::kind_configuration(),
            Self::RpId => messages::kind_rp_id(),
            Self::AppId => messages::kind_app_id(),
            Self::AndroidApps => messages::kind_android_apps(),
            Self::Origins => messages::kind_origins(),
            Self::TopOrigins => messages::kind_top_origins(),
            Self::Algorithms => messages::kind_algorithms(),
            Self::Formats => messages::kind_formats(),
            Self::Roots => messages::kind_roots(),
            Self::StatusList => messages::kind_status_list(),
            Self::Models => messages::kind_models(),
            Self::Lifetime => messages::kind_lifetime(),
            Self::User => messages::kind_user(),
            Self::Listed => messages::kind_listed(),
            Self::Random => messages::kind_random(),
            Self::Record => messages::kind_record(),
            Self::AppKey => messages::kind_app_key(),
            Self::Response => messages::kind_response(),
            Self::Ceremony => messages::kind_ceremony(),
            Self::Expired => messages::kind_expired(),
            Self::NotAllowed => messages::kind_not_allowed(),
            Self::UserHandle => messages::kind_user_handle(),
            Self::ClientData => messages::kind_client_data(),
            Self::Type => messages::kind_type(),
            Self::Challenge => messages::kind_challenge(),
            Self::Origin => messages::kind_origin(),
            Self::CrossOrigin => messages::kind_cross_origin(),
            Self::TopOrigin => messages::kind_top_origin(),
            Self::AttestationObject => messages::kind_attestation_object(),
            Self::Assertion => messages::kind_assertion(),
            Self::AuthenticatorData => messages::kind_authenticator_data(),
            Self::RpIdHash => messages::kind_rp_id_hash(),
            Self::UserPresent => messages::kind_user_present(),
            Self::UserVerified => messages::kind_user_verified(),
            Self::BackupState => messages::kind_backup_state(),
            Self::BackupEligible => messages::kind_backup_eligible(),
            Self::Id => messages::kind_id(),
            Self::Algorithm => messages::kind_algorithm(),
            Self::PublicKey => messages::kind_public_key(),
            Self::UnsupportedFormat => messages::kind_unsupported_format(),
            Self::FormatNotAllowed => messages::kind_format_not_allowed(),
            Self::AttestationStatement => messages::kind_attestation_statement(),
            Self::Certificate => messages::kind_certificate(),
            Self::AttestationCertificate => messages::kind_attestation_certificate(),
            Self::Aaguid => messages::kind_aaguid(),
            Self::Environment => messages::kind_environment(),
            Self::AttestationAlgorithm => messages::kind_attestation_algorithm(),
            Self::PubArea => messages::kind_pub_area(),
            Self::AttestedKey => messages::kind_attested_key(),
            Self::KeyId => messages::kind_key_id(),
            Self::CertInfo => messages::kind_cert_info(),
            Self::Nonce => messages::kind_nonce(),
            Self::KeyDescription => messages::kind_key_description(),
            Self::Software => messages::kind_software(),
            Self::SecurityLevel => messages::kind_security_level(),
            Self::RootOfTrust => messages::kind_root_of_trust(),
            Self::AndroidApp => messages::kind_android_app(),
            Self::AttestationSignature => messages::kind_attestation_signature(),
            Self::Revoked => messages::kind_revoked(),
            Self::ModelsExpired => messages::kind_models_expired(),
            Self::Model => messages::kind_model(),
            Self::ModelStatus => messages::kind_model_status(),
            Self::Chain => messages::kind_chain(),
            Self::NoRoot => messages::kind_no_root(),
            Self::Signature => messages::kind_signature(),
            Self::Counter => messages::kind_counter(),
            Self::Unverifiable => messages::kind_unverifiable(),
        }
    }
}

lunarlight_said::says!(Kind);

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

impl Error {
    /// The reason, then the key's or the verifier's own account of it.
    fn message(&self) -> Message<'static> {
        let said = self.kind.message();
        let reason: &dyn Says = match &self.cause {
            Some(Cause::Key(error)) => error,
            Some(Cause::Crypto(error)) => error,
            Some(Cause::Certificate(error)) => error,
            Some(Cause::Chain(error)) => error,
            None => return said,
        };
        lunarlight_said::joined::because_withheld(&said, reason).into_owned()
    }
}

lunarlight_said::says!(Error);

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause()
    }
}

#[cfg(test)]
mod tests;
