//! Why a trusted root, a rule or a bundle was not read, or a signature not
//! taken.

use lunarlight_crypto::CryptoError;
use lunarlight_crypto::x509::ChainError;
use lunarlight_said::Message;

use crate::identity::Identity;
use crate::messages;

/// What was wrong.
///
/// A signature is refused by the first check it fails. From
/// [`Kind::Content`] on, the kinds are declared in the order of the checks,
/// but that a log is asked once more whether it was trusted when the times
/// are known, and that of a signature its key did make, what it signed, from
/// [`Kind::Digest`] to [`Kind::Artifact`], comes before whose it is, from
/// [`Kind::Issuer`] to [`Kind::Claim`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The trusted root is not JSON of a media type and a shape read here.
    TrustedRoot,
    /// A rule is longer than a glob is read, or takes anything at all.
    Rule,
    /// The bundle, or what cosign keeps in its place, is not JSON of the
    /// shape a bundle has, or holds more than is read.
    Bundle,
    /// The bundle is of a media type that is not read here.
    MediaType,
    /// The bundle names a key and carries no certificate: it is not
    /// keyless, and says of no identity that it signed.
    NoCertificate,
    /// The certificate cannot be read.
    Certificate,
    /// The bundle signs another form of content than was asked for: an
    /// attestation where a signature over a message was, or the other way
    /// round.
    Content,
    /// The bundle came as a version the check does not count.
    Version,
    /// The bundle is in no transparency log, which the check asks for.
    NoEntry,
    /// A timestamp is not one an authority of the trusted root made of this
    /// signature, while the root trusts it.
    Timestamp,
    /// An entry is of a transparency log the trusted root does not hold,
    /// or did not hold when the signature was made.
    Log,
    /// The log's promise to include the entry is not signed by the log.
    Promise,
    /// The entry carries no proof that the log includes it.
    NoProof,
    /// The checkpoint is not one the log signed.
    Checkpoint,
    /// The proof does not lead from the entry to the checkpoint's root.
    Proof,
    /// Nothing trusted, and nothing the check counts, says when the
    /// signature was made.
    NoTime,
    /// The signature was made later than the moment it is checked at.
    Ahead,
    /// The certificate is no code-signing certificate that a certificate
    /// authority of the trusted root had issued when the signature was
    /// made, as [`Error::chain_error`] says.
    Chain,
    /// No certificate transparency log of the trusted root says it was
    /// handed the certificate.
    Unlisted,
    /// The certificate names no one identity.
    Identity,
    /// The identity was vouched for by another issuer than the one
    /// expected.
    Issuer,
    /// The identity is another than the one expected.
    Subject,
    /// Fulcio says something else of the identity than what is expected.
    Claim,
    /// The entry is of a kind not read here, or is of another signature,
    /// certificate or content than the bundle's.
    Entry,
    /// The entry is the signature's, and of a kind the check does not count.
    EntryKind,
    /// The signature is not the certificate's of the content.
    Signature,
    /// The digest the bundle names is not the message's.
    Digest,
    /// The envelope's payload is of a type other than an in-toto
    /// statement's.
    PayloadType,
    /// The payload is not an in-toto statement, or not what cosign signs of
    /// an image.
    Statement,
    /// The statement, or what cosign signed, is of another artifact.
    Artifact,
    /// The verifier would not check a signature, as [`Error::crypto`] says,
    /// or a key signs under no algorithm checked here.
    Unverifiable,
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TrustedRoot => "trusted_root",
            Self::Rule => "rule",
            Self::Bundle => "bundle",
            Self::MediaType => "media_type",
            Self::NoCertificate => "no_certificate",
            Self::Certificate => "certificate",
            Self::Content => "content",
            Self::Version => "version",
            Self::NoEntry => "no_entry",
            Self::Timestamp => "timestamp",
            Self::Log => "log",
            Self::Promise => "promise",
            Self::NoProof => "no_proof",
            Self::Checkpoint => "checkpoint",
            Self::Proof => "proof",
            Self::NoTime => "no_time",
            Self::Ahead => "ahead",
            Self::Chain => "chain",
            Self::Unlisted => "unlisted",
            Self::Identity => "identity",
            Self::Issuer => "issuer",
            Self::Subject => "subject",
            Self::Claim => "claim",
            Self::Entry => "entry",
            Self::EntryKind => "entry_kind",
            Self::Signature => "signature",
            Self::Digest => "digest",
            Self::PayloadType => "payload_type",
            Self::Statement => "statement",
            Self::Artifact => "artifact",
            Self::Unverifiable => "unverifiable",
        }
    }
}

impl Kind {
    const fn message(self) -> Message<'static> {
        match self {
            Self::TrustedRoot => messages::kind_trusted_root(),
            Self::Rule => messages::kind_rule(),
            Self::Bundle => messages::kind_bundle(),
            Self::MediaType => messages::kind_media_type(),
            Self::NoCertificate => messages::kind_no_certificate(),
            Self::Certificate => messages::kind_certificate(),
            Self::Content => messages::kind_content(),
            Self::Version => messages::kind_version(),
            Self::NoEntry => messages::kind_no_entry(),
            Self::Timestamp => messages::kind_timestamp(),
            Self::Log => messages::kind_log(),
            Self::Promise => messages::kind_promise(),
            Self::NoProof => messages::kind_no_proof(),
            Self::Checkpoint => messages::kind_checkpoint(),
            Self::Proof => messages::kind_proof(),
            Self::NoTime => messages::kind_no_time(),
            Self::Ahead => messages::kind_ahead(),
            Self::Chain => messages::kind_chain(),
            Self::Unlisted => messages::kind_unlisted(),
            Self::Identity => messages::kind_identity(),
            Self::Issuer => messages::kind_issuer(),
            Self::Subject => messages::kind_subject(),
            Self::Claim => messages::kind_claim(),
            Self::Entry => messages::kind_entry(),
            Self::EntryKind => messages::kind_entry_kind(),
            Self::Signature => messages::kind_signature(),
            Self::Digest => messages::kind_digest(),
            Self::PayloadType => messages::kind_payload_type(),
            Self::Statement => messages::kind_statement(),
            Self::Artifact => messages::kind_artifact(),
            Self::Unverifiable => messages::kind_unverifiable(),
        }
    }
}

lunarlight_said::says!(Kind);

/// Why a trusted root, a rule or a bundle was not read, or a signature not
/// taken: its [`Kind`], with the chain's or the verifier's own reason where
/// one of them refused.
///
/// What it says to a person holds nothing of what was handed over. The one
/// thing it can be asked for is who signed in place of the identity
/// expected, by [`Error::identity`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    kind: Kind,
    chain: Option<ChainError>,
    crypto: Option<CryptoError>,
    /// Beside a pointer, as an error is handed from call to call.
    identity: Option<Box<Identity>>,
}

impl Error {
    /// An error of `kind` alone.
    pub(crate) const fn new(kind: Kind) -> Self {
        Self {
            kind,
            chain: None,
            crypto: None,
            identity: None,
        }
    }

    /// The identity that signed is `signed` and not the one expected, as
    /// `kind` says.
    pub(crate) fn unexpected(kind: Kind, signed: Identity) -> Self {
        Self {
            identity: Some(Box::new(signed)),
            ..Self::new(kind)
        }
    }

    /// The signing certificate is no trusted authority's, as `error` says.
    pub(crate) const fn chain(error: ChainError) -> Self {
        Self {
            kind: Kind::Chain,
            chain: Some(error),
            crypto: None,
            identity: None,
        }
    }

    /// The verifier would not check a signature, as `error` says.
    pub(crate) const fn unverifiable(error: CryptoError) -> Self {
        Self {
            kind: Kind::Unverifiable,
            chain: None,
            crypto: Some(error),
            identity: None,
        }
    }

    /// What was wrong.
    #[must_use]
    pub const fn reason(&self) -> Kind {
        self.kind
    }

    /// What was wrong, in `snake_case`: the [`name`](Kind::name) of the
    /// [`reason`](Self::reason).
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The rule of a chain the signing certificate broke, where that is the
    /// reason.
    #[must_use]
    pub const fn chain_error(&self) -> Option<ChainError> {
        self.chain
    }

    /// Why the verifier would not check a signature, where it said.
    #[must_use]
    pub const fn crypto(&self) -> Option<&CryptoError> {
        self.crypto.as_ref()
    }

    /// Who signed, where the reason is [`Kind::Issuer`], [`Kind::Subject`]
    /// or [`Kind::Claim`]: the identity that was found in place of the one
    /// expected, to show whoever decides whether it is to be.
    ///
    /// Of a [`Kind::Claim`] it tells a claim that is absent from one that is
    /// another: [`Identity::claim`] gives nothing of the first, and what
    /// Fulcio says of the second.
    ///
    /// It is given only of a signature that holds in all else a check asks
    /// of it: an authority of the trusted root vouched for the identity, its
    /// key signed the content, and the content is of what was asked about. A
    /// certificate is public, and anybody can put somebody else's beside a
    /// signature, or hand over what somebody did sign of another artifact: of
    /// the first there is nothing here, and the second is a
    /// [`Kind::Artifact`]. It is no trust in who it names.
    #[must_use]
    pub fn identity(&self) -> Option<&Identity> {
        self.identity.as_deref()
    }
}

impl From<Kind> for Error {
    fn from(kind: Kind) -> Self {
        Self::new(kind)
    }
}

/// The reason, then the chain's or the verifier's own account of it.
impl Error {
    fn message(&self) -> Message<'_> {
        match (&self.chain, &self.crypto) {
            (Some(chain), _) => lunarlight_said::joined::because(&self.kind, chain),
            (None, Some(crypto)) => lunarlight_said::joined::because(&self.kind, crypto),
            (None, None) => self.kind.message(),
        }
    }
}

lunarlight_said::says!(Error);

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        if let Some(chain) = &self.chain {
            return Some(chain);
        }
        self.crypto
            .as_ref()
            .map(|error| error as &(dyn std::error::Error + 'static))
    }
}

#[cfg(test)]
mod tests;
