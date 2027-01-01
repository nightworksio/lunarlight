//! `Lunarlight\Crypto\SelfSigned`, a certificate made and signed by its
//! own key, for the `Named` hosts and addresses a server is reached by and
//! the `Purpose`s of its key, written byte by byte as the crate writes it.
//!
//! No public authority signs a name only a private network is reached
//! under, so whoever connects pins the certificate, by the SHA-256 of its
//! DER. It is signed as a native process signs, with aws-lc, through the
//! crate's own steps, which answer at once. The key it is signed with is a
//! `SensitiveParameter`, which no trace shows.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ClassRef, ZendHashTable};
use lunarlight_crypto::x509;
use lunarlight_crypto_native::AwsLc;

use super::drawn::{Drawn, drawing_or};
use super::{Algorithm, Certificate, MadeError, PrivateKey};
use crate::failure;
use crate::polled::at_once;
use crate::thrown::{made_by_factories, unmade_object};

/// A purpose a certificate's key is for, which its extended key usage
/// names.
#[php_enum]
#[php(name = "Lunarlight\\Crypto\\Purpose")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// A server that presents it: `id-kp-serverAuth`.
    #[php(value = "server")]
    Server,
    /// A client that presents it: `id-kp-clientAuth`.
    #[php(value = "client")]
    Client,
}

/// A name a certificate is made out to: a host's name in DNS, or an
/// address. It is made by `dns()` and `address()` alone.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Named")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Named(Option<x509::Named>);

#[php_impl]
impl Named {
    /// The host's name `name`: labels of letters, digits and hyphens
    /// joined by dots, the first of them `*` alone where another follows.
    /// A name in another script is written as its A-labels.
    ///
    /// # Errors
    ///
    /// A `MadeError` of `MadeReason::Name` where it is not one.
    pub fn dns(name: &str) -> Result<Self, PhpException> {
        x509::Named::dns(name)
            .map(|named| Self(Some(named)))
            .map_err(|error| MadeError::thrown(error, None))
    }

    /// The address whose bytes are `octets`: four of IPv4, or sixteen of
    /// IPv6, as `inet_pton()` writes them.
    ///
    /// # Errors
    ///
    /// A `ValueError` where they are neither.
    pub fn address(octets: BinarySlice<u8>) -> Result<Self, PhpException> {
        let address = address_of(octets.into())?;
        Ok(Self(Some(x509::Named::Address(address))))
    }
}

/// The address whose bytes are `octets`: four of IPv4, or sixteen of IPv6.
///
/// # Errors
///
/// A `ValueError` where they are neither.
pub(super) fn address_of(octets: &[u8]) -> Result<IpAddr, PhpException> {
    if let Ok(four) = <[u8; 4]>::try_from(octets) {
        return Ok(IpAddr::V4(Ipv4Addr::from(four)));
    }
    let sixteen = <[u8; 16]>::try_from(octets)
        .map_err(|_| failure::value_error("an address is of 4 or 16 bytes"))?;
    Ok(IpAddr::V6(Ipv6Addr::from(sixteen)))
}

/// The purposes `list` holds, in its order.
///
/// # Errors
///
/// A `TypeError` where one of them is no `Purpose`.
pub(super) fn purposes_of(list: &ZendHashTable) -> Result<Vec<x509::Purpose>, PhpException> {
    list.values()
        .map(|purpose| match purpose.extract::<Purpose>() {
            Some(Purpose::Server) => Ok(x509::Purpose::Server),
            Some(Purpose::Client) => Ok(x509::Purpose::Client),
            None => Err(failure::type_error(
                "a purpose is a Lunarlight\\Crypto\\Purpose",
            )),
        })
        .collect()
}

/// What `asked` asks for, or its refusal, to be thrown.
///
/// # Errors
///
/// The `MadeError` it answers.
pub(super) fn or_thrown<T>(asked: Result<T, x509::MadeError>) -> Result<T, PhpException> {
    asked.map_err(|error| MadeError::thrown(error, None))
}

/// The certificate `sign` makes with the signer it is handed and `key`, and
/// the refusal of a future that waits, which a signer that answers at once
/// never makes. An ECDSA signature draws from the system's source of random
/// bytes.
///
/// # Errors
///
/// The `MadeError`, the `CryptoError` or the `X509Error` of what `sign`
/// answers, and an `Error` where `key` was not made by the extension.
pub(super) fn signed(
    key: &PrivateKey,
    sign: impl FnOnce(
        &AwsLc<&Drawn>,
        &lunarlight_crypto::PrivateKey,
        x509::MadeError,
    ) -> Result<x509::Certificate, x509::MadeError>,
) -> Result<Certificate, PhpException> {
    let key = key.key()?;
    drawing_or(
        None,
        |drawn| {
            let signer = AwsLc::new(drawn);
            let waiting =
                x509::MadeError::Signing(lunarlight_crypto::CryptoError::Refused { name: None });
            sign(&signer, key, waiting)
        },
        MadeError::thrown,
    )
    .map(Certificate::of)
}

/// A certificate to be made, signed by its own key: the names and
/// addresses it is made out to, its common name, the dates it holds
/// between, the purposes of its key and the algorithm it is signed under.
/// Each method answers a certificate asked anew.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\SelfSigned")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct SelfSigned(Option<x509::SelfSigned>);

#[php_impl]
impl SelfSigned {
    /// The first second a certificate's date is written for.
    const FIRST_SECOND: i64 = x509::FIRST_SECOND;

    /// The last second a certificate's date is written for, which RFC 5280
    /// gives a certificate with no end.
    const LAST_SECOND: i64 = x509::LAST_SECOND;

    /// The most characters of a common name.
    const MOST_COMMON_NAME: usize = x509::MOST_COMMON_NAME;

    /// A certificate made out to `names`, a list of `Named`, in their
    /// order, for a server, holding from the Unix epoch to `LAST_SECOND`.
    ///
    /// # Errors
    ///
    /// A `MadeError` of `MadeReason::NoName` where the list is empty, and
    /// a `TypeError` where one of them is no `Named`.
    pub fn of(names: &ZendHashTable) -> Result<Self, PhpException> {
        let names = names
            .values()
            .map(|given| {
                let found = given.extract::<ClassRef<Named>>();
                let found = found
                    .ok_or_else(|| failure::type_error("a name is a Lunarlight\\Crypto\\Named"));
                found?.0.clone().ok_or_else(unmade_object)
            })
            .collect::<Result<Vec<_>, PhpException>>()?;
        Self::made(x509::SelfSigned::new(names))
    }

    /// The same certificate, of the common name `name`.
    ///
    /// # Errors
    ///
    /// A `MadeError` of `MadeReason::CommonName` where it is empty, longer
    /// than `MOST_COMMON_NAME` characters, or holds a control character.
    pub fn with_common_name(&self, name: &str) -> Result<Self, PhpException> {
        Self::made(self.asked()?.with_common_name(name))
    }

    /// The same certificate, holding from the second `notBefore` to the
    /// second `notAfter`, both included, each in seconds since the Unix
    /// epoch.
    ///
    /// # Errors
    ///
    /// A `MadeError` of `MadeReason::Dates` where either is outside
    /// `FIRST_SECOND` to `LAST_SECOND`, or the first is after the last.
    pub fn holding(&self, notBefore: i64, notAfter: i64) -> Result<Self, PhpException> {
        Self::made(self.asked()?.holding(notBefore, notAfter))
    }

    /// The same certificate, its key for `purposes`, a list of `Purpose`,
    /// and for no purpose named where the list is empty.
    ///
    /// # Errors
    ///
    /// A `TypeError` where one of them is no `Purpose`.
    pub fn for_purposes(&self, purposes: &ZendHashTable) -> Result<Self, PhpException> {
        let purposes = purposes_of(purposes)?;
        Ok(Self(Some(self.asked()?.for_purposes(&purposes))))
    }

    /// The same certificate, signed under `algorithm`, which must fit the
    /// key it is signed with.
    ///
    /// # Errors
    ///
    /// As `withCommonName()`, where the certificate was not made by the
    /// extension.
    pub fn signed_under(&self, algorithm: Algorithm) -> Result<Self, PhpException> {
        Ok(Self(Some(self.asked()?.signed_under(algorithm.read()))))
    }

    /// The certificate, signed by `key`, which it is made for. An ECDSA
    /// signature draws from the system's source of random bytes, as
    /// `Signer::sign()` makes one.
    ///
    /// # Errors
    ///
    /// A `MadeError` of `MadeReason::Algorithm` where the algorithm does
    /// not fit the key or is not one a certificate is signed under here, a
    /// `CryptoError` where the key is refused, and an `X509Error` of
    /// `X509Reason::TooLarge` where the certificate would be larger than
    /// one is read.
    #[php(sensitive(key))]
    pub fn sign(&self, key: &PrivateKey) -> Result<Certificate, PhpException> {
        let asked = self.asked()?;
        signed(key, |signer, key, waiting| {
            at_once(asked.sign(signer, key), waiting)
        })
    }
}

impl SelfSigned {
    /// The certificate `asked` asks for, or its refusal, to be thrown.
    ///
    /// # Errors
    ///
    /// The `MadeError` it answers.
    fn made(asked: Result<x509::SelfSigned, x509::MadeError>) -> Result<Self, PhpException> {
        Ok(Self(Some(or_thrown(asked)?)))
    }

    /// What it asks for, to be asked anew.
    ///
    /// # Errors
    ///
    /// An `Error` where it was not made by the extension.
    pub(super) fn asked(&self) -> Result<x509::SelfSigned, PhpException> {
        self.0.clone().ok_or_else(unmade_object)
    }
}
