//! Why the FIDO Metadata Service's metadata was not taken.

use lunarlight_crypto::x509::ChainError;
use lunarlight_http::{ServiceAnswer, UnansweredKind};
use lunarlight_said::Message;

use crate::messages;

/// What was wrong, in the order metadata is checked in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MetadataKind {
    /// Nothing answered, as the client's [`UnansweredKind`] says.
    Unanswered(UnansweredKind),
    /// The service answered with a status that is neither a success nor
    /// that nothing changed.
    Answered,
    /// The metadata is longer than
    /// [`MOST_METADATA_BYTES`](crate::MOST_METADATA_BYTES).
    TooLong,
    /// It is not a JWS in the compact form that carries the certificates of
    /// its key in `x5c`.
    Unreadable,
    /// It is signed under an algorithm that is not taken, or marks a member
    /// of its header as critical.
    Algorithm,
    /// Its certificates are not a chain to a root of the service, or one is
    /// revoked, or not known not to be, as
    /// [`MetadataError::chain_error`] says.
    Chain,
    /// Its signature is not its certificate's.
    Signature,
    /// Its certificate is not made out to the name the service signs under,
    /// or is for something other than a server.
    Signer,
    /// What it signs is not metadata as FIDO writes it, or names a member of
    /// an object twice.
    Contents,
    /// Its number is below that of the metadata held.
    Older,
    /// The day its next issue was to be there is over.
    Expired,
}

impl MetadataKind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unanswered(_) => "unanswered",
            Self::Answered => "answered",
            Self::TooLong => "too_long",
            Self::Unreadable => "unreadable",
            Self::Algorithm => "algorithm",
            Self::Chain => "chain",
            Self::Signature => "signature",
            Self::Signer => "signer",
            Self::Contents => "contents",
            Self::Older => "older",
            Self::Expired => "expired",
        }
    }
}

impl MetadataKind {
    const fn message(self) -> Message<'static> {
        match self {
            Self::Unanswered(_) => messages::metadata_unanswered(),
            Self::Answered => messages::metadata_answered(),
            Self::TooLong => messages::metadata_too_long(),
            Self::Unreadable => messages::metadata_unreadable(),
            Self::Algorithm => messages::metadata_algorithm(),
            Self::Chain => messages::metadata_chain(),
            Self::Signature => messages::metadata_signature(),
            Self::Signer => messages::metadata_signer(),
            Self::Contents => messages::metadata_contents(),
            Self::Older => messages::metadata_older(),
            Self::Expired => messages::metadata_expired(),
        }
    }
}

lunarlight_said::says!(MetadataKind);

/// Why metadata was not taken: its [`MetadataKind`], with the rule its
/// certificates broke, or what the service answered.
///
/// It holds nothing of the metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataError {
    kind: MetadataKind,
    chain: Option<ChainError>,
    answer: ServiceAnswer,
}

impl MetadataError {
    /// An error of `kind` alone.
    pub(crate) const fn new(kind: MetadataKind) -> Self {
        Self {
            kind,
            chain: None,
            answer: ServiceAnswer::NONE,
        }
    }

    /// The metadata's certificates are not taken, as `error` says.
    pub(crate) fn chain(error: ChainError) -> Self {
        Self {
            chain: Some(error),
            ..Self::new(MetadataKind::Chain)
        }
    }

    /// The service answered `answer`, which is no metadata.
    pub(crate) fn answered(answer: ServiceAnswer) -> Self {
        Self {
            answer,
            ..Self::new(MetadataKind::Answered)
        }
    }

    /// What was wrong.
    #[must_use]
    pub const fn reason(&self) -> MetadataKind {
        self.kind
    }

    /// What was wrong, in `snake_case`: the [`name`](MetadataKind::name) of
    /// the [`reason`](Self::reason), the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The rule of a chain its certificates broke, where that is the
    /// reason: [`ChainError::RevocationUnknown`] where a revocation list
    /// could not be had.
    #[must_use]
    pub const fn chain_error(&self) -> Option<ChainError> {
        self.chain
    }
}

lunarlight_http::answers!(MetadataError.answer: status, retry_after, most, unanswered_by);

lunarlight_http::answers!(MetadataError.answer where
    unanswered => MetadataKind::Unanswered,
    too_long => MetadataKind::TooLong,
);

impl MetadataError {
    /// The reason, then what the service answered or the rule the chain broke.
    fn message(&self) -> Message<'static> {
        let mut said = self.kind.message();
        if let Some(error) = self.answer.unanswered_by() {
            said = lunarlight_said::joined::because_words(&said, &error.to_string()).into_owned();
        }
        if let Some(most) = self.answer.most() {
            said = messages::part_limit(&said, most).into_owned();
        }
        if let Some(status) = self.answer.status() {
            said = messages::part_status(&said, status).into_owned();
        }
        if let Some(chain) = self.chain {
            said = lunarlight_said::joined::because_withheld(&said, &chain).into_owned();
        }
        said
    }
}

lunarlight_said::says!(MetadataError);

impl std::error::Error for MetadataError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &self.chain {
            Some(chain) => Some(chain),
            None => self.answer.source(),
        }
    }
}

#[cfg(test)]
mod tests;
