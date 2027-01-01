//! `Lunarlight\Crypto\Certificate`, an X.509 certificate read within the
//! crate's bounds, with its `Name`s, their `Attribute`s, its `Extension`s
//! and its `BasicConstraints`; `Reading`, how leniently it is read; and
//! `Check`, a chain of certificates checked to roots the caller gives.
//!
//! Nothing in a certificate is a secret: it is handed to whoever connects,
//! so each part is shown. A chain's signatures are checked as a native
//! process checks them, with aws-lc through `lunarlight-crypto-native`,
//! which hands ML-DSA on to `lunarlight-crypto-rustcrypto`, through the
//! crate's own steps, which answer at once.

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ClassRef, ZendHashTable, Zval};
use jiff::Timestamp;
use lunarlight_crypto::x509;
use lunarlight_crypto_native::AwsLc;

use super::jws::at_once;
use super::{
    Algorithm, AlternativeName, ChainError, NameConstraints, PublicKey, RevocationList, Tag,
    X509Error,
};
use crate::failure;
use crate::thrown::{made_by_factories, unmade_object};
use crate::time::instant;

/// How a certificate is read: leniently by default, as RFC 5280 asks of a
/// reader, taking a negative serial number and ECDSA named with a `NULL`
/// parameter, which real authenticators write; or strictly, refusing each
/// for its own reason.
#[php_enum]
#[php(name = "Lunarlight\\Crypto\\Reading")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reading {
    /// As an authority writes a certificate, and the two things above.
    #[php(value = "lenient")]
    Lenient,
    /// As an authority writes a certificate, and nothing else.
    #[php(value = "strict")]
    Strict,
}

/// A certificate, read. It is made by `read()` alone.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Certificate")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Certificate(Option<x509::Certificate>);

#[php_impl]
impl Certificate {
    /// The most bytes a certificate is read from.
    const MOST_CERTIFICATE_BYTES: usize = x509::MOST_CERTIFICATE_BYTES;

    /// The most certificates a chain holds, a root at its end included.
    const MOST_CHAIN: usize = x509::MOST_CHAIN;

    /// The most extensions a certificate carries, and the most attributes
    /// a name holds.
    const MOST_PARTS: usize = x509::MOST_PARTS;

    /// The most names a certificate is read to be made out to.
    const MOST_NAMES: usize = x509::MOST_NAMES;

    /// The certificate `der` is, read as `reading` says, leniently where it
    /// is left out.
    ///
    /// # Errors
    ///
    /// An `X509Error` of its `X509Reason` where it is not one certificate
    /// read here.
    #[php(sensitive(der))]
    pub fn read(der: BinarySlice<u8>, reading: Option<Reading>) -> Result<Self, PhpException> {
        let reading = match reading {
            Some(Reading::Strict) => x509::Reading::Strict,
            _ => x509::Reading::Lenient,
        };
        x509::Certificate::read_as(der.into(), reading)
            .map(Self::of)
            .map_err(X509Error::thrown)
    }

    /// The DER it was read from, which a party pins by its SHA-256.
    ///
    /// # Errors
    ///
    /// An `Error` where the certificate was not made by the extension,
    /// which PHP never makes of a final class of it.
    pub fn der(&self) -> Result<Binary<u8>, PhpException> {
        Ok(Binary::from(self.held()?.der().to_vec()))
    }

    /// Its version, 1 or 3.
    ///
    /// # Errors
    ///
    /// As `der()`.
    pub fn version(&self) -> Result<u8, PhpException> {
        Ok(self.held()?.version())
    }

    /// The magnitude of its serial number, in its fewest bytes.
    ///
    /// # Errors
    ///
    /// As `der()`.
    pub fn serial(&self) -> Result<Binary<u8>, PhpException> {
        Ok(Binary::from(self.held()?.serial().to_vec()))
    }

    /// Whether its serial number is negative, which a lenient reading
    /// takes.
    ///
    /// # Errors
    ///
    /// As `der()`.
    pub fn negative_serial(&self) -> Result<bool, PhpException> {
        Ok(self.held()?.negative_serial())
    }

    /// The name of whoever issued it.
    ///
    /// # Errors
    ///
    /// As `der()`.
    pub fn issuer(&self) -> Result<Name, PhpException> {
        Ok(Name(Some(self.held()?.issuer().clone())))
    }

    /// The name of whoever its key is.
    ///
    /// # Errors
    ///
    /// As `der()`.
    pub fn subject(&self) -> Result<Name, PhpException> {
        Ok(Name(Some(self.held()?.subject().clone())))
    }

    /// The first second it holds, in seconds since the Unix epoch.
    ///
    /// # Errors
    ///
    /// As `der()`.
    pub fn not_before(&self) -> Result<i64, PhpException> {
        Ok(self.held()?.not_before())
    }

    /// The last second it holds, in seconds since the Unix epoch.
    ///
    /// # Errors
    ///
    /// As `der()`.
    pub fn not_after(&self) -> Result<i64, PhpException> {
        Ok(self.held()?.not_after())
    }

    /// Whether it holds at `now`, a `DateTimeInterface`, or at this moment
    /// where it is left out.
    ///
    /// # Errors
    ///
    /// As `der()`, and a `TypeError` where `now` is no date.
    pub fn holds_at(&self, now: Option<&Zval>) -> Result<bool, PhpException> {
        Ok(self.held()?.holds_at(instant(now)?))
    }

    /// Its key.
    ///
    /// # Errors
    ///
    /// As `der()`.
    pub fn key(&self) -> Result<PublicKey, PhpException> {
        Ok(PublicKey::of(self.held()?.key().clone()))
    }

    /// Its extensions, in the order it carries them.
    ///
    /// # Errors
    ///
    /// As `der()`.
    pub fn extensions(&self) -> Result<Vec<Extension>, PhpException> {
        let extensions = self.held()?.extensions().iter().cloned();
        Ok(extensions
            .map(|extension| Extension(Some(extension)))
            .collect())
    }

    /// Its extension of the type `oid`, in dotted decimal, or `null`.
    ///
    /// # Errors
    ///
    /// As `der()`.
    pub fn extension(&self, oid: &str) -> Result<Option<Extension>, PhpException> {
        let found = self.held()?.extension(oid).cloned();
        Ok(found.map(|extension| Extension(Some(extension))))
    }

    /// What its basic constraints say, or `null` where it has none.
    ///
    /// # Errors
    ///
    /// As `der()`.
    pub fn basic_constraints(&self) -> Result<Option<BasicConstraints>, PhpException> {
        Ok(self.held()?.basic_constraints().map(BasicConstraints::of))
    }

    /// Whether its key may sign certificates, by its key usage where it
    /// has one.
    ///
    /// # Errors
    ///
    /// As `der()`.
    pub fn may_sign_certificates(&self) -> Result<bool, PhpException> {
        Ok(self.held()?.may_sign_certificates())
    }

    /// Whether its key may sign revocation lists, by its key usage where it
    /// has one.
    ///
    /// # Errors
    ///
    /// As `der()`.
    pub fn may_sign_lists(&self) -> Result<bool, PhpException> {
        Ok(self.held()?.may_sign_lists())
    }

    /// The URIs its issuer publishes its whole revocation list at, in the
    /// order it names them.
    ///
    /// # Errors
    ///
    /// As `der()`.
    pub fn revocation_points(&self) -> Result<Vec<String>, PhpException> {
        Ok(self.held()?.revocation_points())
    }

    /// The purposes its extended key usage names, in dotted decimal, or
    /// `null` where it has none.
    ///
    /// # Errors
    ///
    /// As `der()`.
    pub fn purposes(&self) -> Result<Option<Vec<String>>, PhpException> {
        Ok(self.held()?.purposes().map(<[String]>::to_vec))
    }

    /// The names it is made out to beside its subject, each by its kind, in
    /// the order it writes them.
    ///
    /// # Errors
    ///
    /// As `der()`, and an `X509Error` of `X509Reason::UnreadableName` where
    /// one is not written as its kind is, of `Malformed` where they are no
    /// list of names and of `TooLarge` past `MOST_NAMES` of them.
    pub fn alternative_names(&self) -> Result<Vec<AlternativeName>, PhpException> {
        AlternativeName::of(self.held()?)
    }

    /// What names it lets the certificates below it bear, or `null` where
    /// it constrains none.
    ///
    /// # Errors
    ///
    /// As `der()`, and an `X509Error` of `X509Reason::UnreadableConstraints`
    /// where they are not written as RFC 5280 writes them.
    pub fn name_constraints(&self) -> Result<Option<NameConstraints>, PhpException> {
        NameConstraints::of(self.held()?)
    }

    /// The algorithm it is signed under with `key`, its issuer's, or
    /// `null` where that is not one a chain is checked under or does not
    /// fit the key.
    ///
    /// # Errors
    ///
    /// As `der()`.
    pub fn signed_with(&self, key: &PublicKey) -> Result<Option<Algorithm>, PhpException> {
        let algorithm = self.held()?.signed_with(key.key()?);
        algorithm.map(Algorithm::of_crate).transpose()
    }

    /// Whether every extension it marks critical is one understood here.
    ///
    /// # Errors
    ///
    /// As `der()`.
    pub fn understood(&self) -> Result<bool, PhpException> {
        Ok(self.held()?.understood())
    }

    /// What a dump shows of it: its subject's and its issuer's attributes,
    /// and its dates. Nothing in it is a secret.
    ///
    /// # Errors
    ///
    /// As `der()`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let held = self.held()?;
        let mut shown = ZendHashTable::new();
        shown.insert("subject", attributes(held.subject())?)?;
        shown.insert("issuer", attributes(held.issuer())?)?;
        shown.insert("not_before", held.not_before())?;
        shown.insert("not_after", held.not_after())?;
        Ok(shown)
    }
}

impl Certificate {
    /// The object of `read`.
    pub(crate) const fn of(read: x509::Certificate) -> Self {
        Self(Some(read))
    }

    /// The certificate it holds.
    ///
    /// # Errors
    ///
    /// An `Error` where it holds none, which only an object PHP made with
    /// no constructor does.
    pub(crate) fn held(&self) -> Result<&x509::Certificate, PhpException> {
        self.0.as_ref().ok_or_else(unmade_object)
    }
}

/// The attributes of `name` as a dump shows them, each `[type, text]`.
///
/// # Errors
///
/// Memory for the array.
fn attributes(name: &x509::Name) -> Result<ZBox<ZendHashTable>, PhpException> {
    let mut shown = ZendHashTable::new();
    for attribute in name.attributes() {
        let mut pair = ZendHashTable::new();
        pair.push(attribute.oid())?;
        pair.push(attribute.text())?;
        shown.push(pair)?;
    }
    Ok(shown)
}

/// A name, an issuer's or a subject's: the bytes it is written as, which
/// one name is matched to another by, and the attributes it holds.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Name")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Name(Option<x509::Name>);

#[php_impl]
impl Name {
    /// The DER it is written as.
    ///
    /// # Errors
    ///
    /// An `Error` where the name was not made by the extension.
    pub fn der(&self) -> Result<Binary<u8>, PhpException> {
        Ok(Binary::from(self.held()?.der().to_vec()))
    }

    /// Its attributes, in the order it holds them.
    ///
    /// # Errors
    ///
    /// As `der()`.
    pub fn attributes(&self) -> Result<Vec<Attribute>, PhpException> {
        let attributes = self.held()?.attributes().iter().cloned();
        Ok(attributes
            .map(|attribute| Attribute(Some(attribute)))
            .collect())
    }

    /// The text of its first attribute of the type `oid`, in dotted
    /// decimal, where it has one that is text.
    ///
    /// # Errors
    ///
    /// As `der()`.
    pub fn text(&self, oid: &str) -> Result<Option<String>, PhpException> {
        Ok(self.held()?.text(oid).map(str::to_owned))
    }

    /// Whether it holds no attribute.
    ///
    /// # Errors
    ///
    /// As `der()`.
    pub fn is_empty(&self) -> Result<bool, PhpException> {
        Ok(self.held()?.is_empty())
    }

    /// What a dump shows of it: its attributes, each `[type, text]`.
    ///
    /// # Errors
    ///
    /// As `der()`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut shown = ZendHashTable::new();
        shown.insert("attributes", attributes(self.held()?)?)?;
        Ok(shown)
    }
}

impl Name {
    /// The object of `name`.
    pub(super) const fn of(name: x509::Name) -> Self {
        Self(Some(name))
    }

    /// The name it holds.
    fn held(&self) -> Result<&x509::Name, PhpException> {
        self.0.as_ref().ok_or_else(unmade_object)
    }
}

/// One attribute of a name: its type and its value.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Attribute")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Attribute(Option<x509::Attribute>);

#[php_impl]
impl Attribute {
    /// Its type, in dotted decimal.
    ///
    /// # Errors
    ///
    /// An `Error` where the attribute was not made by the extension.
    pub fn oid(&self) -> Result<String, PhpException> {
        Ok(self.held()?.oid().to_owned())
    }

    /// The tag its value is written under.
    ///
    /// # Errors
    ///
    /// As `oid()`.
    pub fn tag(&self) -> Result<Tag, PhpException> {
        Ok(Tag(self.held()?.tag()))
    }

    /// The content of its value.
    ///
    /// # Errors
    ///
    /// As `oid()`.
    pub fn value(&self) -> Result<Binary<u8>, PhpException> {
        Ok(Binary::from(self.held()?.value().to_vec()))
    }

    /// Its value as text, where it is a `UTF8String`, a `PrintableString`
    /// or an `IA5String` that holds UTF-8.
    ///
    /// # Errors
    ///
    /// As `oid()`.
    pub fn text(&self) -> Result<Option<String>, PhpException> {
        Ok(self.held()?.text().map(str::to_owned))
    }
}

impl Attribute {
    /// The attribute it holds.
    fn held(&self) -> Result<&x509::Attribute, PhpException> {
        self.0.as_ref().ok_or_else(unmade_object)
    }
}

/// One extension of a certificate: its type, whether it is critical, and
/// the bytes of its value.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Extension")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Extension(Option<x509::Extension>);

#[php_impl]
impl Extension {
    /// Its type, in dotted decimal.
    ///
    /// # Errors
    ///
    /// An `Error` where the extension was not made by the extension.
    pub fn oid(&self) -> Result<String, PhpException> {
        Ok(self.held()?.oid().to_owned())
    }

    /// Whether it is marked critical.
    ///
    /// # Errors
    ///
    /// As `oid()`.
    pub fn critical(&self) -> Result<bool, PhpException> {
        Ok(self.held()?.critical())
    }

    /// The content of its value's `OCTET STRING`.
    ///
    /// # Errors
    ///
    /// As `oid()`.
    pub fn value(&self) -> Result<Binary<u8>, PhpException> {
        Ok(Binary::from(self.held()?.value().to_vec()))
    }
}

impl Extension {
    /// The extension it holds.
    fn held(&self) -> Result<&x509::Extension, PhpException> {
        self.0.as_ref().ok_or_else(unmade_object)
    }
}

/// What a certificate's basic constraints say: whether it is an authority,
/// and how many authorities it may sign below it.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\BasicConstraints")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct BasicConstraints {
    authority: bool,
    longest_path: Option<u32>,
}

#[php_impl]
impl BasicConstraints {
    /// Whether the certificate is an authority's.
    pub fn authority(&self) -> bool {
        self.authority
    }

    /// The most authorities it may sign below it, or `null` where it
    /// writes no bound.
    pub fn longest_path(&self) -> Option<u32> {
        self.longest_path
    }
}

impl BasicConstraints {
    /// The object of what `constraints` say.
    const fn of(constraints: x509::BasicConstraints) -> Self {
        Self {
            authority: constraints.authority(),
            longest_path: constraints.longest_path(),
        }
    }
}

/// How a chain is checked: to which roots, at what moment, under which
/// algorithms, whether the key's own certificate and the root are held to
/// their dates, and against which revocation lists.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Check")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone)]
pub struct Check {
    roots: Vec<x509::Certificate>,
    now: Timestamp,
    accepted: Option<Vec<lunarlight_crypto::Algorithm>>,
    keys_dates: bool,
    roots_dates: bool,
    ends: bool,
    lists: Option<Vec<x509::RevocationList>>,
}

#[php_impl]
impl Check {
    /// A check to `roots`, a list of `Certificate`s, at `now`, a
    /// `DateTimeInterface`, or at this moment where it is left out, under
    /// `Check::accepted()`, with every certificate held to its dates, the
    /// root that ends the chain too.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a root is no `Certificate` or `now` is no date.
    pub fn __construct(roots: &ZendHashTable, now: Option<&Zval>) -> Result<Self, PhpException> {
        Ok(Self {
            roots: certificates(roots)?,
            now: instant(now)?,
            accepted: None,
            keys_dates: true,
            roots_dates: true,
            ends: true,
            lists: None,
        })
    }

    /// The algorithms a chain is checked under unless it says otherwise:
    /// every one a certificate is signed under, but RSA over SHA-1.
    ///
    /// # Errors
    ///
    /// An `Error` that names an algorithm PHP has no case for, which no
    /// build of the extension's own crate makes.
    pub fn accepted() -> Result<Vec<Algorithm>, PhpException> {
        x509::ACCEPTED
            .into_iter()
            .map(Algorithm::of_crate)
            .collect()
    }

    /// The same check under `accepted`, a list of `Algorithm`s, alone: RSA
    /// over SHA-1 among them, for a chain an old authenticator carries.
    ///
    /// # Errors
    ///
    /// A `TypeError` where one of them is no `Algorithm`.
    pub fn accepting(&self, accepted: &ZendHashTable) -> Result<Self, PhpException> {
        Ok(Self {
            accepted: Some(Algorithm::list(accepted)?),
            ..self.clone()
        })
    }

    /// The same check, with the dates of the key's own certificate set
    /// aside, which the device that made the key wrote.
    pub fn ignoring_the_keys_dates(&self) -> Self {
        Self {
            keys_dates: false,
            ..self.clone()
        }
    }

    /// The same check, with the dates of the roots set aside: for a caller
    /// that holds each root to dates of its own.
    pub fn ignoring_the_roots_dates(&self) -> Self {
        Self {
            roots_dates: false,
            ..self.clone()
        }
    }

    /// The same check, with the end of each certificate of the chain set
    /// aside, and the start of none, for an issuer that says its
    /// certificates hold past theirs.
    pub fn ignoring_expiry(&self) -> Self {
        Self {
            ends: false,
            ..self.clone()
        }
    }

    /// The same check, with each certificate of the chain but the root held
    /// to its issuer's list among `lists`, a list of `RevocationList`s: one
    /// a list names is revoked, and one no list answers for is refused too.
    ///
    /// # Errors
    ///
    /// A `TypeError` where one of them is no `RevocationList`.
    pub fn against(&self, lists: &ZendHashTable) -> Result<Self, PhpException> {
        Ok(Self {
            lists: Some(RevocationList::all(lists)?),
            ..self.clone()
        })
    }

    /// Checks that `chain`, a list of `Certificate`s, the key's own first,
    /// vouches for its key.
    ///
    /// # Errors
    ///
    /// A `ChainError` of the first rule it breaks, and a `TypeError` where
    /// one of them is no `Certificate`.
    pub fn verify(&self, chain: &ZendHashTable) -> Result<(), PhpException> {
        let chain = certificates(chain)?;
        let verifier = AwsLc::verifying();
        let check = self.read();
        let checked = check.verify(&verifier, &chain);
        at_once(checked, x509::ChainError::NoRoot).map_err(ChainError::thrown)
    }
}

impl Check {
    /// The crate's check this is.
    pub(crate) fn read(&self) -> x509::Check<'_> {
        let mut check = x509::Check::new(&self.roots, self.now);
        if let Some(accepted) = &self.accepted {
            check = check.accepting(accepted);
        }
        if !self.keys_dates {
            check = check.ignoring_the_keys_dates();
        }
        if !self.roots_dates {
            check = check.ignoring_the_roots_dates();
        }
        if !self.ends {
            check = check.ignoring_expiry();
        }
        if let Some(lists) = &self.lists {
            check = check.against(lists);
        }
        check
    }
}

/// The certificates `list` holds, in its order.
///
/// # Errors
///
/// A `TypeError` where one of them is no `Certificate`.
fn certificates(list: &ZendHashTable) -> Result<Vec<x509::Certificate>, PhpException> {
    list.values()
        .map(|certificate| {
            let certificate = certificate.extract::<ClassRef<Certificate>>();
            let certificate = certificate.ok_or_else(|| {
                failure::type_error("a certificate is a Lunarlight\\Crypto\\Certificate")
            });
            certificate?.held().cloned()
        })
        .collect()
}
