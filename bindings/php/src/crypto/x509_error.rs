//! `Lunarlight\Crypto\X509Error`, `ChainError` and `MadeError`, with their
//! `X509Reason`, `ChainReason` and `MadeReason`: why a certificate is not
//! read, why a chain does not vouch for its key, and why a certificate is
//! not made. None of them holds a part of a certificate or of a key, so
//! each may be printed.

use ext_php_rs::exception::PhpException;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_crypto::x509;
use lunarlight_said::Says as _;

use super::CryptoError;
use crate::entries::{invalid_argument_exception, runtime_exception};
use crate::failure;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem, explained};
use crate::thrown::{Made, thrown_by_factories};

/// Why a certificate is not read, by the name each has in every language.
/// An object PHP makes with no constructor holds the first, which PHP
/// never makes of a final class of an extension.
#[php_enum]
#[php(name = "Lunarlight\\Crypto\\X509Reason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum X509Reason {
    /// It is longer than `Certificate::MOST_CERTIFICATE_BYTES`, or carries
    /// more than `Certificate::MOST_PARTS` extensions or attributes of a
    /// name.
    #[default]
    #[php(value = "too_large")]
    TooLarge,
    /// It is not one certificate in DER with nothing after it.
    #[php(value = "malformed")]
    Malformed,
    /// Its key is not one `PublicKey` reads.
    #[php(value = "unreadable_key")]
    UnreadableKey,
    /// Read strictly, its serial number is negative.
    #[php(value = "negative_serial")]
    NegativeSerial,
    /// Read strictly, it names ECDSA with a `NULL` parameter.
    #[php(value = "null_parameters")]
    NullParameters,
    /// Asked for its alternative names, one is not written as its kind is.
    #[php(value = "unreadable_name")]
    UnreadableName,
    /// Asked for its name constraints, they are not written as RFC 5280
    /// writes them.
    #[php(value = "unreadable_constraints")]
    UnreadableConstraints,
    /// The bytes are not one certificate revocation list read here.
    #[php(value = "unreadable_list")]
    UnreadableList,
}

/// A certificate that is not read: why.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Crypto\\X509Error")]
#[php(extends(ce = invalid_argument_exception, stub = "\\InvalidArgumentException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
pub struct X509Error {
    reason: X509Reason,
    refusal: x509::X509Error,
}

/// A certificate too large, which PHP never makes of a final class of an
/// extension with no constructor.
impl Default for X509Error {
    fn default() -> Self {
        Self {
            reason: X509Reason::default(),
            refusal: x509::X509Error::TooLarge,
        }
    }
}

#[php_impl]
impl X509Error {
    /// Why the certificate is not read.
    #[php(getter)]
    pub fn get_reason(&self) -> X509Reason {
        self.reason
    }

    /// Why the certificate is not read.
    pub fn reason(&self) -> X509Reason {
        self.reason
    }

    /// Why, in `snake_case`: the name of the reason, the same in every
    /// language.
    pub fn kind(&self) -> &'static str {
        self.reason.into()
    }
}

impl X509Error {
    /// The crate's refusal, to be thrown. One of a kind PHP has no case for yet
    /// is an `Error` that names it, which no build of the extension's own crate
    /// makes.
    pub(crate) fn thrown(error: x509::X509Error) -> PhpException {
        let unknown = error.kind();
        let made = X509Reason::try_from(error.kind()).ok().map(|reason| {
            Made::of(
                Self {
                    reason,
                    refusal: error,
                },
                &error,
            )
        });
        made.map(Made::thrown)
            .ok_or(unknown)
            .unwrap_or_else(failure::uncased)
    }
}

/// A certificate that is not read turns into the problem its caller sees,
/// under the code the caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for X509Error {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(&self.refusal, code))
    }
}

/// Why a chain does not vouch for its key, by the name each has in every
/// language, in the order the rules are asked. An object PHP makes with no
/// constructor holds the first, which PHP never makes of a final class of
/// an extension.
#[php_enum]
#[php(name = "Lunarlight\\Crypto\\ChainReason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChainReason {
    /// It holds no certificate. PHP reserves `Empty` as a word of its own,
    /// so the case is named for what it says.
    #[default]
    #[php(value = "empty")]
    NoCertificate,
    /// It holds more than `Certificate::MOST_CHAIN` certificates.
    #[php(value = "too_long")]
    TooLong,
    /// A certificate marks critical an extension that is not understood.
    #[php(value = "critical_extension")]
    CriticalExtension,
    /// A certificate does not hold at the moment of checking.
    #[php(value = "out_of_date")]
    OutOfDate,
    /// A certificate is not issued under the name of the next one.
    #[php(value = "unlinked")]
    Unlinked,
    /// A certificate that signed another is not an authority, or may not
    /// sign certificates.
    #[php(value = "not_an_authority")]
    NotAnAuthority,
    /// An authority signed below more authorities than its path allows.
    #[php(value = "path_too_long")]
    PathTooLong,
    /// A certificate is signed under an algorithm that is not accepted, or
    /// that does not fit its issuer's key.
    #[php(value = "unaccepted_algorithm")]
    UnacceptedAlgorithm,
    /// A certificate is signed under an algorithm that is not checked here.
    #[php(value = "unsupported_algorithm")]
    UnsupportedAlgorithm,
    /// A certificate's signature is not its issuer's.
    #[php(value = "unsigned")]
    Unsigned,
    /// The last certificate is signed by none of the roots.
    #[php(value = "no_root")]
    NoRoot,
    /// The root that signed the last certificate does not hold at the
    /// moment of checking.
    #[php(value = "root_out_of_date")]
    RootOutOfDate,
    /// The name constraints of an authority cannot be read.
    #[php(value = "unreadable_constraints")]
    UnreadableConstraints,
    /// A certificate bears a name that cannot be held to its authority's
    /// name constraints.
    #[php(value = "uncompared_name")]
    UncomparedName,
    /// A certificate bears a name its authority may not vouch for.
    #[php(value = "outside_constraints")]
    OutsideConstraints,
    /// A certificate is one its issuer's revocation list takes back.
    #[php(value = "revoked")]
    Revoked,
    /// No revocation list handed over answers for a certificate.
    #[php(value = "revocation_unknown")]
    RevocationUnknown,
}

/// A chain that does not vouch for its key: why, by the first rule it
/// breaks.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Crypto\\ChainError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
pub struct ChainError {
    reason: ChainReason,
    refusal: x509::ChainError,
}

/// An empty chain, which PHP never makes of a final class of an extension
/// with no constructor.
impl Default for ChainError {
    fn default() -> Self {
        Self {
            reason: ChainReason::default(),
            refusal: x509::ChainError::Empty,
        }
    }
}

#[php_impl]
impl ChainError {
    /// Why the chain does not vouch for its key.
    #[php(getter)]
    pub fn get_reason(&self) -> ChainReason {
        self.reason
    }

    /// Why the chain does not vouch for its key.
    pub fn reason(&self) -> ChainReason {
        self.reason
    }

    /// Why, in `snake_case`: the name of the reason, the same in every
    /// language.
    pub fn kind(&self) -> &'static str {
        self.reason.into()
    }
}

impl ChainError {
    /// The crate's refusal, to be thrown, as `X509Error::thrown` throws one.
    pub(crate) fn thrown(error: x509::ChainError) -> PhpException {
        let unknown = error.kind();
        let made = ChainReason::try_from(error.kind()).ok().map(|reason| {
            Made::of(
                Self {
                    reason,
                    refusal: error,
                },
                &error,
            )
        });
        made.map(Made::thrown)
            .ok_or(unknown)
            .unwrap_or_else(failure::uncased)
    }
}

/// A chain that does not vouch for its key turns into the problem its
/// caller sees, under the code the caller gives it, as the crate explains
/// it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for ChainError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(&self.refusal, code))
    }
}

/// Why a certificate is not made, by the name each has in every language,
/// in the order they are asked. An object PHP makes with no constructor
/// holds the first, which PHP never makes of a final class of an
/// extension.
#[php_enum]
#[php(name = "Lunarlight\\Crypto\\MadeReason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MadeReason {
    /// It is made out to no name and no address.
    #[default]
    #[php(value = "no_name")]
    NoName,
    /// A name is not one a certificate is made out to in DNS.
    #[php(value = "name")]
    Name,
    /// A network is of more bits than its address has, or its address has a
    /// bit set past them.
    #[php(value = "network")]
    Network,
    /// The common name is empty, longer than `SelfSigned::MOST_COMMON_NAME`
    /// characters, or holds a control character.
    #[php(value = "common_name")]
    CommonName,
    /// A date is before `SelfSigned::FIRST_SECOND` or after
    /// `SelfSigned::LAST_SECOND`, or the first is after the last.
    #[php(value = "dates")]
    Dates,
    /// The algorithm is not one a certificate is signed under here, or does
    /// not fit the key.
    #[php(value = "algorithm")]
    Algorithm,
    /// The certificate it would be issued by is no authority's, may not
    /// sign certificates, or has an empty subject.
    #[php(value = "not_an_authority")]
    NotAnAuthority,
    /// The authority's name constraints cannot be read.
    #[php(value = "unreadable_constraints")]
    UnreadableConstraints,
    /// The authority's key is not the one its certificate is for.
    #[php(value = "unpaired")]
    Unpaired,
    /// It would bear a name its authority may not vouch for.
    #[php(value = "outside_constraints")]
    OutsideConstraints,
}

/// A certificate that is not made: why. A certificate that would not be
/// read is an `X509Error` instead, and a key the signer refuses a
/// `CryptoError`, as the crate names them.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Crypto\\MadeError")]
#[php(extends(ce = invalid_argument_exception, stub = "\\InvalidArgumentException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
pub struct MadeError {
    reason: MadeReason,
    refusal: x509::MadeError,
}

/// A certificate of no name, which PHP never makes of a final class of an
/// extension with no constructor.
impl Default for MadeError {
    fn default() -> Self {
        Self {
            reason: MadeReason::default(),
            refusal: x509::MadeError::NoName,
        }
    }
}

#[php_impl]
impl MadeError {
    /// Why the certificate is not made.
    #[php(getter)]
    pub fn get_reason(&self) -> MadeReason {
        self.reason
    }

    /// Why the certificate is not made.
    pub fn reason(&self) -> MadeReason {
        self.reason
    }

    /// Why, in `snake_case`: the name of the reason, the same in every
    /// language.
    pub fn kind(&self) -> &'static str {
        self.reason.into()
    }
}

impl MadeError {
    /// The crate's refusal, to be thrown: a certificate that would not be
    /// read as an `X509Error`, a signer's refusal as a `CryptoError` with
    /// `previous` before it, what the source of random bytes threw, and any
    /// other as `X509Error::thrown` throws one.
    pub(crate) fn thrown(error: x509::MadeError, previous: Option<Zval>) -> PhpException {
        let kind = error.kind();
        match error {
            x509::MadeError::Unread(unread) => return X509Error::thrown(unread),
            x509::MadeError::Signing(refused) => return CryptoError::thrown(refused, previous),
            _ => {}
        }
        let unknown = kind;
        let made = MadeReason::try_from(kind).ok().map(|reason| {
            let message = error.to_string();
            Made {
                said: Some(error.said().into_owned()),
                ..Made::new(
                    Self {
                        reason,
                        refusal: error,
                    },
                    message,
                )
            }
        });
        made.map(Made::thrown)
            .ok_or(unknown)
            .unwrap_or_else(failure::uncased)
    }
}

/// A certificate that is not made turns into the problem its caller sees,
/// under the code the caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for MadeError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(&self.refusal, code))
    }
}
