//! `Lunarlight\Crypto\Unbundling`, how a PKCS#12 bundle anybody wrote is
//! read, with the `OldAlgorithm`s it may be under; `Unbundled`, the private
//! key and the certificates it holds; and `UnbundleError` and its
//! `UnbundleReason`, why one is not read. `Pkcs12::unbundled()` reads it.
//!
//! An `Unbundling` holds the password and an `Unbundled` the key, so each
//! is held as a secret: a dump shows its redaction, it has no string, and
//! it cannot be serialised.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::exception::PhpException;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_crypto_rustcrypto as rustcrypto;
use lunarlight_crypto_rustcrypto::RustCrypto;

use super::drawn::Drawn;
use super::{Certificate, CryptoError, PrivateKey};
use crate::entries::invalid_argument_exception;
use crate::failure;
use crate::number::{count, whole};
use crate::secret::Secret;
use crate::thrown::{Made, made_by_factories, thrown_by_factories, unmade_object};

/// An algorithm older bundles are written under, which is read only where
/// the caller allows it by its name.
#[php_enum]
#[php(name = "Lunarlight\\Crypto\\OldAlgorithm")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OldAlgorithm {
    /// SHA-1, in the MAC of a bundle or in the HMAC PBKDF2 derives a key
    /// with.
    #[php(value = "sha1")]
    Sha1,
    /// Triple DES under three keys.
    #[php(value = "triple_des")]
    TripleDes,
    /// RC2 of 40 or 128 bits. What is under the key of 40 bits is as good
    /// as public, as anybody can search for one.
    #[php(value = "rc2")]
    Rc2,
}

impl OldAlgorithm {
    /// The crate's algorithm this is.
    const fn read(self) -> rustcrypto::OldAlgorithm {
        match self {
            Self::Sha1 => rustcrypto::OldAlgorithm::Sha1,
            Self::TripleDes => rustcrypto::OldAlgorithm::TripleDes,
            Self::Rc2 => rustcrypto::OldAlgorithm::Rc2,
        }
    }
}

/// How a bundle is read: by which password, which may be empty, within how
/// many iterations in all, and under which old algorithms, none unless
/// `allowing()` names them. Each method answers an unbundling anew.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Unbundling")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Unbundling(Option<Held>);

/// What an `Unbundling` holds: its own copy of the password, as the crate's
/// borrows the one it is handed.
#[derive(Clone)]
struct Held {
    password: lunarlight_secret::Secret<String>,
    iterations: u32,
    allowed: Vec<rustcrypto::OldAlgorithm>,
}

#[php_impl]
impl Unbundling {
    /// A reading by `password`, within `Pkcs12::MOST_READ_ITERATIONS` and
    /// under no old algorithm.
    ///
    /// # Errors
    ///
    /// A `ValueError` where the password is not UTF-8.
    #[php(sensitive(password))]
    pub fn of(password: &Secret) -> Result<Self, PhpException> {
        Ok(Self(Some(Held {
            password: password.text()?,
            iterations: rustcrypto::MOST_PKCS12_READ_ITERATIONS,
            allowed: Vec::new(),
        })))
    }

    /// The same reading, within `iterations` in all, those of each key and
    /// each IV that is derived counted.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below zero or past 32 bits, and an
    /// `Error` where the unbundling was not made by the extension.
    pub fn within(&self, iterations: i64) -> Result<Self, PhpException> {
        let mut held = self.held()?.clone();
        held.iterations = count(iterations, "iterations")?;
        Ok(Self(Some(held)))
    }

    /// The same reading, under each of `allowed`, a list of
    /// `OldAlgorithm`, and no other old algorithm.
    ///
    /// # Errors
    ///
    /// A `TypeError` where one of them is no `OldAlgorithm`, and an `Error`
    /// as `within()`.
    pub fn allowing(&self, allowed: &ZendHashTable) -> Result<Self, PhpException> {
        let mut held = self.held()?.clone();
        held.allowed = allowed
            .values()
            .map(|old| {
                let old = old.extract::<OldAlgorithm>().map(OldAlgorithm::read);
                old.ok_or_else(|| {
                    failure::type_error("an old algorithm is a Lunarlight\\Crypto\\OldAlgorithm")
                })
            })
            .collect::<Result<_, PhpException>>()?;
        Ok(Self(Some(held)))
    }

    /// What a dump shows of it: the password's redaction, the iterations it
    /// reads within and the old algorithms it allows, by their names.
    ///
    /// # Errors
    ///
    /// An `Error` as `within()`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let held = self.held()?;
        let allowed: Vec<&str> = held.allowed.iter().map(|old| old.name()).collect();
        let mut shown = ZendHashTable::new();
        shown.insert("password", held.password.redacted())?;
        shown.insert("iterations", held.iterations)?;
        shown.insert("allowed", allowed)?;
        Ok(shown)
    }
}

impl Unbundling {
    /// What it holds.
    fn held(&self) -> Result<&Held, PhpException> {
        self.0.as_ref().ok_or_else(unmade_object)
    }

    /// What `bundle` holds, read as this says.
    ///
    /// # Errors
    ///
    /// The `UnbundleError` or the `CryptoError` that refuses it.
    pub(super) fn read(&self, bundle: &Secret) -> Result<Unbundled, PhpException> {
        let held = self.held()?;
        let asked = rustcrypto::Unbundling::new(&held.password)
            .within(held.iterations)
            .allowing(&held.allowed);
        // Reading draws nothing, so the source it is handed is never asked.
        RustCrypto::new(Drawn::default())
            .unbundled(&bundle.0, &asked)
            .map(|read| Unbundled(Some(read)))
            .map_err(UnbundleError::thrown)
    }
}

/// What a bundle holds: a private key, where it has one, and its
/// certificates. It is answered by `Pkcs12::unbundled()` alone.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Unbundled")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Unbundled(Option<rustcrypto::Unbundled>);

#[php_impl]
impl Unbundled {
    /// The private key, named as the bundle is, or `null` where the bundle
    /// holds none.
    ///
    /// # Errors
    ///
    /// An `Error` where it was not made by the extension.
    pub fn key(&self) -> Result<Option<PrivateKey>, PhpException> {
        Ok(self.held()?.key().cloned().map(PrivateKey::of))
    }

    /// The certificates: the key's own first, where there is a key, and the
    /// others in the order the bundle holds them.
    ///
    /// # Errors
    ///
    /// As `key()`.
    pub fn certificates(&self) -> Result<Vec<Certificate>, PhpException> {
        let certificates = self.held()?.certificates().iter().cloned();
        Ok(certificates.map(Certificate::of).collect())
    }

    /// What a dump shows of it: the key's redaction, or `null`, and how
    /// many certificates it holds.
    ///
    /// # Errors
    ///
    /// As `key()`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let held = self.held()?;
        let mut shown = ZendHashTable::new();
        shown.insert("key", held.key().map(|key| key.pkcs8_der().redacted()))?;
        shown.insert("certificates", whole(held.certificates().len()))?;
        Ok(shown)
    }
}

impl Unbundled {
    /// What it holds.
    fn held(&self) -> Result<&rustcrypto::Unbundled, PhpException> {
        self.0.as_ref().ok_or_else(unmade_object)
    }
}

/// Why a bundle is not read, by the name each has in every language. An
/// object PHP makes with no constructor holds the first, which PHP never
/// makes of a final class of an extension.
#[php_enum]
#[php(name = "Lunarlight\\Crypto\\UnbundleReason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UnbundleReason {
    /// It is longer than `Pkcs12::MOST_BYTES`, or holds more bags than
    /// `Pkcs12::MOST_BAGS` or deeper ones than `Pkcs12::MOST_DEPTH`.
    #[default]
    #[php(value = "too_large")]
    TooLarge,
    /// It is not one bundle in DER.
    #[php(value = "malformed")]
    Malformed,
    /// It has no MAC, so nothing says it is what its writer wrote.
    #[php(value = "unauthenticated")]
    Unauthenticated,
    /// It is written under an old algorithm the unbundling did not allow.
    #[php(value = "old_algorithm")]
    OldAlgorithm,
    /// It is written under an algorithm, or holds a kind of value, that is
    /// not read here.
    #[php(value = "unsupported")]
    Unsupported,
    /// Its keys are derived with no iterations, or with more than it is
    /// read within.
    #[php(value = "iterations")]
    Iterations,
    /// The password is another, or the bundle is not as it was written.
    #[php(value = "wrong_password")]
    WrongPassword,
    /// Its MAC holds, and a value in it does not decrypt.
    #[php(value = "undeciphered")]
    Undeciphered,
    /// Its private key cannot be read.
    #[php(value = "unreadable_key")]
    UnreadableKey,
    /// One of its certificates cannot be read.
    #[php(value = "unreadable_certificate")]
    UnreadableCertificate,
    /// It holds more than one private key.
    #[php(value = "several_keys")]
    SeveralKeys,
    /// It holds certificates, and none of them is its key's.
    #[php(value = "unpaired")]
    Unpaired,
}

/// A bundle that is not read: why. It names what is wrong and never the
/// password or the key, so it may be printed.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Crypto\\UnbundleError")]
#[php(extends(ce = invalid_argument_exception, stub = "\\InvalidArgumentException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct UnbundleError {
    reason: UnbundleReason,
}

#[php_impl]
impl UnbundleError {
    /// Why the bundle is not read.
    #[php(getter)]
    pub fn get_reason(&self) -> UnbundleReason {
        self.reason
    }

    /// Why the bundle is not read.
    pub fn reason(&self) -> UnbundleReason {
        self.reason
    }

    /// Why, in `snake_case`: the name of the reason, the same in every
    /// language.
    pub fn kind(&self) -> &'static str {
        self.reason.into()
    }
}

impl UnbundleError {
    /// The crate's refusal, to be thrown, its message naming the old
    /// algorithm or what a key or a certificate is refused for. One of the
    /// ports is the `CryptoError` it is. One of a kind PHP has no case for
    /// yet is an `Error` that names it, as `BundleError`'s is.
    fn thrown(error: rustcrypto::UnbundleError) -> PhpException {
        let refused = match error {
            rustcrypto::UnbundleError::Crypto(refused) => {
                return CryptoError::thrown(refused, None);
            }
            refused => refused,
        };
        let unknown = refused.kind();
        let made = UnbundleReason::try_from(refused.kind())
            .ok()
            .map(|reason| Made::new(Self { reason }, refused.to_string()));
        made.map(Made::thrown)
            .ok_or(unknown)
            .unwrap_or_else(failure::uncased)
    }
}
