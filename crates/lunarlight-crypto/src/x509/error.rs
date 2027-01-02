//! Why a certificate is not read, and why a chain of them does not vouch
//! for its key.

use lunarlight_said::Message;

use crate::messages;

/// Why a certificate is not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum X509Error {
    /// It is longer than
    /// [`MOST_CERTIFICATE_BYTES`](super::MOST_CERTIFICATE_BYTES), or carries
    /// more than [`MOST_PARTS`](super::MOST_PARTS) extensions or attributes
    /// of a name.
    TooLarge,
    /// It is not one certificate in DER with nothing after it: a part is
    /// missing, of another type or not in DER's one spelling, a version
    /// other than 1 or 3, a serial number that is zero or longer than 20
    /// bytes, an algorithm named one way outside and another inside,
    /// a date that is no date, an extension twice, or one read here that is
    /// not written as RFC 5280 writes it.
    Malformed,
    /// Its key is not one [`PublicKey`](crate::PublicKey) reads.
    UnreadableKey,
    /// Read strictly, its serial number is negative, which RFC 5280 has an
    /// authority never write.
    NegativeSerial,
    /// Read strictly, it names ECDSA with a `NULL` parameter, which RFC
    /// 5758 has a writer leave out.
    NullParameters,
    /// One of its alternative names is not written as its kind is, asked by
    /// [`AlternativeName::list`](super::AlternativeName::list).
    UnreadableName,
    /// Its name constraints are not written as RFC 5280 writes them, asked
    /// by [`NameConstraints::read`](super::NameConstraints::read).
    UnreadableConstraints,
    /// The bytes handed over as a revocation list are not one that is read
    /// here, as [`RevocationList::read`](super::RevocationList::read) says.
    UnreadableList,
}

impl X509Error {
    /// The refusal's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::TooLarge => "too_large",
            Self::Malformed => "malformed",
            Self::UnreadableKey => "unreadable_key",
            Self::NegativeSerial => "negative_serial",
            Self::NullParameters => "null_parameters",
            Self::UnreadableName => "unreadable_name",
            Self::UnreadableConstraints => "unreadable_constraints",
            Self::UnreadableList => "unreadable_list",
        }
    }
}

impl X509Error {
    const fn message(self) -> Message<'static> {
        match self {
            Self::TooLarge => messages::certificate_too_large(),
            Self::Malformed => messages::certificate_malformed(),
            Self::UnreadableKey => messages::certificate_unreadable_key(),
            Self::NegativeSerial => messages::certificate_negative_serial(),
            Self::NullParameters => messages::certificate_null_parameters(),
            Self::UnreadableName => messages::certificate_unreadable_name(),
            Self::UnreadableConstraints => messages::certificate_unreadable_constraints(),
            Self::UnreadableList => messages::certificate_unreadable_list(),
        }
    }
}

lunarlight_said::says!(X509Error);

impl std::error::Error for X509Error {}

/// Why a chain does not vouch for its key, by the first rule it breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ChainError {
    /// It holds no certificate.
    Empty,
    /// It holds more than [`MOST_CHAIN`](super::MOST_CHAIN) certificates.
    TooLong,
    /// A certificate marks critical an extension that is not understood.
    CriticalExtension,
    /// A certificate does not hold at the moment of checking.
    OutOfDate,
    /// A certificate is not issued under the name of the next one.
    Unlinked,
    /// A certificate that signed another is not an authority, or may not
    /// sign certificates.
    NotAnAuthority,
    /// An authority signed below more authorities than its path allows.
    PathTooLong,
    /// A certificate is signed under an algorithm that is not accepted, or
    /// that does not fit its issuer's key.
    UnacceptedAlgorithm,
    /// A certificate is signed under an algorithm the implementation that
    /// was handed over does not check, so nothing is known of whether its
    /// issuer signed it.
    UnsupportedAlgorithm,
    /// A certificate's signature is not its issuer's.
    Unsigned,
    /// The last certificate is signed by none of the roots.
    NoRoot,
    /// The root that signed the last certificate does not hold at the
    /// moment of checking, and no other root that holds signed it.
    RootOutOfDate,
    /// An authority's name constraints are not ones that are read here.
    UnreadableConstraints,
    /// A certificate bears a name of a kind its authority constrains that
    /// cannot be held to the constraints, or alternative names that cannot
    /// be read.
    UncomparedName,
    /// A certificate bears a name its authority may not vouch for.
    OutsideConstraints,
    /// A certificate is one its issuer's revocation list takes back.
    Revoked,
    /// No revocation list that was handed over answers for a certificate:
    /// none is its issuer's, signed by it, good at the moment of checking
    /// and read whole here.
    RevocationUnknown,
}

impl ChainError {
    /// The refusal's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::TooLong => "too_long",
            Self::CriticalExtension => "critical_extension",
            Self::OutOfDate => "out_of_date",
            Self::Unlinked => "unlinked",
            Self::NotAnAuthority => "not_an_authority",
            Self::PathTooLong => "path_too_long",
            Self::UnacceptedAlgorithm => "unaccepted_algorithm",
            Self::UnsupportedAlgorithm => "unsupported_algorithm",
            Self::Unsigned => "unsigned",
            Self::NoRoot => "no_root",
            Self::RootOutOfDate => "root_out_of_date",
            Self::UnreadableConstraints => "unreadable_constraints",
            Self::UncomparedName => "uncompared_name",
            Self::OutsideConstraints => "outside_constraints",
            Self::Revoked => "revoked",
            Self::RevocationUnknown => "revocation_unknown",
        }
    }
}

impl ChainError {
    const fn message(self) -> Message<'static> {
        match self {
            Self::Empty => messages::chain_empty(),
            Self::TooLong => messages::chain_too_long(),
            Self::CriticalExtension => messages::chain_critical_extension(),
            Self::OutOfDate => messages::chain_out_of_date(),
            Self::Unlinked => messages::chain_unlinked(),
            Self::NotAnAuthority => messages::chain_not_an_authority(),
            Self::PathTooLong => messages::chain_path_too_long(),
            Self::UnacceptedAlgorithm => messages::chain_unaccepted_algorithm(),
            Self::UnsupportedAlgorithm => messages::chain_unsupported_algorithm(),
            Self::Unsigned => messages::chain_unsigned(),
            Self::NoRoot => messages::chain_no_root(),
            Self::RootOutOfDate => messages::chain_root_out_of_date(),
            Self::UnreadableConstraints => messages::chain_unreadable_constraints(),
            Self::UncomparedName => messages::chain_uncompared_name(),
            Self::OutsideConstraints => messages::chain_outside_constraints(),
            Self::Revoked => messages::chain_revoked(),
            Self::RevocationUnknown => messages::chain_revocation_unknown(),
        }
    }
}

lunarlight_said::says!(ChainError);

impl std::error::Error for ChainError {}
