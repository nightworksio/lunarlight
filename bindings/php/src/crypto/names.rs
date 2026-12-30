//! `Lunarlight\Crypto\AlternativeName`, a name a certificate is made out
//! to beside its subject, of one of the kinds of `NameKind`; and
//! `NameConstraints`, what names an authority lets the certificates below
//! it bear.
//!
//! Neither holds a secret: a certificate is handed to whoever connects, so
//! each part is shown.

use ext_php_rs::binary::Binary;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_crypto::x509;

use super::{Certificate, ChainError, Name, X509Error};
use crate::failure;
use crate::thrown::{made_by_factories, unmade_object};

/// The kinds of name a certificate is made out to, by the name each has in
/// every language: the nine of RFC 5280's `GeneralName`.
#[php_enum]
#[php(name = "Lunarlight\\Crypto\\NameKind")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameKind {
    /// A mailbox.
    #[php(value = "email")]
    Email,
    /// A host's name in DNS, as it is written.
    #[php(value = "dns")]
    Dns,
    /// A URI.
    #[php(value = "uri")]
    Uri,
    /// An address of IPv4 or IPv6.
    #[php(value = "address")]
    Address,
    /// A name of attributes, as a subject is.
    #[php(value = "directory")]
    Directory,
    /// An object identifier.
    #[php(value = "registered")]
    Registered,
    /// A name of a type of its own.
    #[php(value = "other")]
    Other,
    /// An X.400 address.
    #[php(value = "x400")]
    X400,
    /// A party of an EDI exchange.
    #[php(value = "edi_party")]
    EdiParty,
}

/// A name a certificate is made out to: its kind, and what a name of that
/// kind holds. It is answered by `Certificate::alternativeNames()` alone.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\AlternativeName")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct AlternativeName(Option<x509::AlternativeName>);

#[php_impl]
impl AlternativeName {
    /// Its kind.
    ///
    /// # Errors
    ///
    /// An `Error` where the name was not made by the extension.
    pub fn kind(&self) -> Result<NameKind, PhpException> {
        let kind = self.held()?.kind();
        let named = NameKind::try_from(kind).ok();
        named.ok_or(kind).map_err(failure::uncased)
    }

    /// The text of a mailbox, a host's name, a URI or an object identifier
    /// in dotted decimal, and `null` for a name of another kind.
    ///
    /// # Errors
    ///
    /// As `kind()`.
    pub fn text(&self) -> Result<Option<String>, PhpException> {
        Ok(match self.held()? {
            x509::AlternativeName::Email(text)
            | x509::AlternativeName::Dns(text)
            | x509::AlternativeName::Uri(text)
            | x509::AlternativeName::Registered(text) => Some(text.clone()),
            _ => None,
        })
    }

    /// The bytes of an address, 4 or 16 of them as `inet_ntop()` reads
    /// them; the DER of the value of a name of another type; or the content
    /// of an X.400 address or an EDI party; and `null` for a name of
    /// another kind.
    ///
    /// # Errors
    ///
    /// As `kind()`.
    pub fn octets(&self) -> Result<Option<Binary<u8>>, PhpException> {
        let octets = match self.held()? {
            x509::AlternativeName::Address(std::net::IpAddr::V4(four)) => four.octets().to_vec(),
            x509::AlternativeName::Address(std::net::IpAddr::V6(six)) => six.octets().to_vec(),
            x509::AlternativeName::Other { value, .. } => value.clone(),
            x509::AlternativeName::X400(content) | x509::AlternativeName::EdiParty(content) => {
                content.clone()
            }
            _ => return Ok(None),
        };
        Ok(Some(Binary::from(octets)))
    }

    /// The name of attributes it is, or `null` for a name of another kind.
    ///
    /// # Errors
    ///
    /// As `kind()`.
    pub fn name(&self) -> Result<Option<Name>, PhpException> {
        Ok(match self.held()? {
            x509::AlternativeName::Directory(name) => Some(Name::of(name.clone())),
            _ => None,
        })
    }

    /// The type of a name of a type of its own, in dotted decimal, or
    /// `null` for a name of another kind.
    ///
    /// # Errors
    ///
    /// As `kind()`.
    pub fn oid(&self) -> Result<Option<String>, PhpException> {
        Ok(match self.held()? {
            x509::AlternativeName::Other { oid, .. } => Some(oid.clone()),
            _ => None,
        })
    }

    /// What a dump shows of it: its kind and its text.
    ///
    /// # Errors
    ///
    /// As `kind()`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut shown = ZendHashTable::new();
        shown.insert("kind", self.held()?.kind())?;
        shown.insert("text", self.text()?)?;
        Ok(shown)
    }
}

impl AlternativeName {
    /// The names `certificate` is made out to.
    ///
    /// # Errors
    ///
    /// The `X509Error` of names that are not read.
    pub(super) fn of(certificate: &x509::Certificate) -> Result<Vec<Self>, PhpException> {
        let names = certificate.alternative_names().map_err(X509Error::thrown)?;
        Ok(names.into_iter().map(|name| Self(Some(name))).collect())
    }

    /// The name it holds.
    fn held(&self) -> Result<&x509::AlternativeName, PhpException> {
        self.0.as_ref().ok_or_else(unmade_object)
    }
}

/// What names an authority lets the certificates below it bear. It is
/// answered by `Certificate::nameConstraints()` alone.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\NameConstraints")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct NameConstraints(Option<x509::NameConstraints>);

#[php_impl]
impl NameConstraints {
    /// Checks that `certificate` bears only names these let it: its
    /// subject, the mail addresses in that, and its alternative names. A
    /// `Check` asks the same of every certificate of a chain.
    ///
    /// # Errors
    ///
    /// A `ChainError` of `ChainReason::OutsideConstraints` where it bears
    /// another, and of `UncomparedName` where one of a constrained kind
    /// cannot be compared or its names are not read; and an `Error` where
    /// either was not made by the extension.
    pub fn permits(&self, certificate: &Certificate) -> Result<(), PhpException> {
        let constraints = self.0.as_ref().ok_or_else(unmade_object)?;
        let certificate = certificate.held()?;
        certificate
            .alternative_names()
            .or(Err(x509::ChainError::UncomparedName))
            .and_then(|names| constraints.permits(certificate.subject(), &names))
            .map_err(ChainError::thrown)
    }
}

impl NameConstraints {
    /// Those of the authority `certificate`, where it writes any.
    ///
    /// # Errors
    ///
    /// The `X509Error` of constraints that are not read.
    pub(super) fn of(certificate: &x509::Certificate) -> Result<Option<Self>, PhpException> {
        let read = certificate.name_constraints().map_err(X509Error::thrown)?;
        Ok(read.map(|constraints| Self(Some(constraints))))
    }
}
