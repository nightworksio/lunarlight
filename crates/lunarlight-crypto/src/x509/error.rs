//! Why a certificate is not read, and why a chain of them does not vouch
//! for its key.

use std::fmt;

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

impl fmt::Display for X509Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TooLarge => "the certificate is larger than a certificate is read from",
            Self::Malformed => "the bytes are not one X.509 certificate in DER",
            Self::UnreadableKey => "the certificate's key is not one that is read here",
            Self::NegativeSerial => {
                "the certificate's serial number is negative, which a strict reading refuses"
            }
            Self::NullParameters => {
                "the certificate names ECDSA with a NULL parameter, which a strict reading refuses"
            }
            Self::UnreadableName => {
                "one of the certificate's alternative names is not written as its kind is"
            }
            Self::UnreadableConstraints => {
                "the certificate's name constraints are not written as RFC 5280 writes them"
            }
            Self::UnreadableList => {
                "the bytes are not one certificate revocation list in DER that is read here"
            }
        })
    }
}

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
    /// A certificate's signature is not its issuer's.
    Unsigned,
    /// The last certificate is signed by none of the roots.
    NoRoot,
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
            Self::Unsigned => "unsigned",
            Self::NoRoot => "no_root",
            Self::UnreadableConstraints => "unreadable_constraints",
            Self::UncomparedName => "uncompared_name",
            Self::OutsideConstraints => "outside_constraints",
            Self::Revoked => "revoked",
            Self::RevocationUnknown => "revocation_unknown",
        }
    }
}

impl fmt::Display for ChainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Empty => "the chain holds no certificate",
            Self::TooLong => "the chain holds more certificates than a chain is read with",
            Self::CriticalExtension => {
                "a certificate of the chain marks critical an extension that is not understood"
            }
            Self::OutOfDate => "a certificate of the chain does not hold at this moment",
            Self::Unlinked => "a certificate of the chain is not issued by the next one",
            Self::NotAnAuthority => {
                "a certificate of the chain signed another without being an authority that may"
            }
            Self::PathTooLong => {
                "an authority of the chain signed below more authorities than it allows"
            }
            Self::UnacceptedAlgorithm => {
                "a certificate of the chain is signed under an algorithm that is not accepted"
            }
            Self::Unsigned => "a certificate of the chain is not signed by its issuer",
            Self::NoRoot => "the chain does not end in a certificate one of the roots signed",
            Self::UnreadableConstraints => {
                "the name constraints of an authority of the chain are not ones that are read here"
            }
            Self::UncomparedName => {
                "a certificate of the chain bears a name that cannot be held to its authority's name constraints"
            }
            Self::OutsideConstraints => {
                "a certificate of the chain bears a name its authority may not vouch for"
            }
            Self::Revoked => "a certificate of the chain is one its issuer has taken back",
            Self::RevocationUnknown => {
                "no revocation list answers for a certificate of the chain at this moment"
            }
        })
    }
}

impl std::error::Error for ChainError {}
