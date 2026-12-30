//! `Lunarlight\Crypto\Pkcs12`, a certificate and its private key written
//! in a PKCS#12 bundle (RFC 7292), as a server that takes the two as one
//! file reads it, with `Bundling`, the password and the rest a bundle is
//! written under, held to a floor of iterations unless it says otherwise by
//! name; and `BundleError` and its `BundleReason`, why one is not written.
//! One anybody wrote is read as `unbundled` says. It is
//! `crypto-rustcrypto`'s, as a bundle is written and read in pure Rust.
//!
//! A bundle holds the private key, under a password that may be empty, so
//! it leaves only as a `Secret`, named as the key is. A `Bundling` holds
//! the password, so it is held as a secret: a dump shows its redaction, it
//! has no string, it cannot be serialised, and the password is a
//! `SensitiveParameter`, as the key a bundle is written of is.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::exception::PhpException;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_crypto_rustcrypto as rustcrypto;
use lunarlight_crypto_rustcrypto::RustCrypto;

use super::drawn::drawing_or;
use super::{Certificate, CryptoError, PrivateKey, Unbundled, Unbundling};
use crate::entries::invalid_argument_exception;
use crate::failure;
use crate::number::count;
use crate::secret::Secret;
use crate::thrown::{Made, made_by_factories, thrown_by_factories, unmade_object};

/// What a bundle is written under: a password, which may be empty, a name
/// it files the certificate and its key under, if any, and the iterations
/// each of its keys is derived with, held to the floor unless
/// `belowFloor()` says otherwise. Each method answers a bundling anew.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Bundling")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Bundling(Option<Held>);

/// What a `Bundling` holds: its own copy of the password, as the crate's
/// bundling borrows the one it is handed.
#[derive(Clone)]
struct Held {
    password: lunarlight_secret::Secret<String>,
    name: Option<String>,
    iterations: u32,
    floored: bool,
}

#[php_impl]
impl Bundling {
    /// A bundle under `password`, filed under no name, its keys derived
    /// with `Pkcs12::ITERATIONS`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where the password is not UTF-8.
    #[php(sensitive(password))]
    pub fn of(password: &Secret) -> Result<Self, PhpException> {
        Ok(Self(Some(Held {
            password: password.text()?,
            name: None,
            iterations: rustcrypto::PKCS12_ITERATIONS,
            floored: true,
        })))
    }

    /// The same bundling, the certificate and its key filed under `name`,
    /// which a bundle refuses where it is empty or holds a character past
    /// Unicode's first plane.
    ///
    /// # Errors
    ///
    /// An `Error` where the bundling was not made by the extension.
    pub fn named(&self, name: &str) -> Result<Self, PhpException> {
        let mut held = self.held()?.clone();
        held.name = Some(name.to_owned());
        Ok(Self(Some(held)))
    }

    /// The same bundling, each of its keys derived with `iterations`, which
    /// a bundle refuses past `Pkcs12::MOST_ITERATIONS`, or below
    /// `Pkcs12::FLOOR_ITERATIONS` unless `belowFloor()` says otherwise.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below zero or past 32 bits, and as
    /// `named()`.
    pub fn iterated(&self, iterations: i64) -> Result<Self, PhpException> {
        let mut held = self.held()?.clone();
        held.iterations = count(iterations, "iterations")?;
        Ok(Self(Some(held)))
    }

    /// The same bundling, written even where its iterations are fewer than
    /// the floor: for a test, and for a reader that takes fewer and cannot
    /// be changed. A bundle written so is as cheap to guess the password of
    /// as its iterations say.
    ///
    /// # Errors
    ///
    /// As `named()`.
    pub fn below_floor(&self) -> Result<Self, PhpException> {
        let mut held = self.held()?.clone();
        held.floored = false;
        Ok(Self(Some(held)))
    }

    /// The name the bundle files the certificate and its key under, or
    /// `null`.
    ///
    /// # Errors
    ///
    /// As `named()`.
    pub fn name(&self) -> Result<Option<String>, PhpException> {
        Ok(self.held()?.name.clone())
    }

    /// The iterations each of its keys is derived with.
    ///
    /// # Errors
    ///
    /// As `named()`.
    pub fn iterations(&self) -> Result<u32, PhpException> {
        Ok(self.held()?.iterations)
    }

    /// Whether a bundle is refused below the floor.
    ///
    /// # Errors
    ///
    /// As `named()`.
    pub fn floored(&self) -> Result<bool, PhpException> {
        Ok(self.held()?.floored)
    }

    /// What a dump shows of it: the password's redaction, its name, its
    /// iterations and whether it is held to the floor.
    ///
    /// # Errors
    ///
    /// As `named()`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let held = self.held()?;
        let mut shown = ZendHashTable::new();
        shown.insert("password", held.password.redacted())?;
        shown.insert("name", held.name.clone())?;
        shown.insert("iterations", held.iterations)?;
        shown.insert("floored", held.floored)?;
        Ok(shown)
    }
}

impl Bundling {
    /// What it holds.
    fn held(&self) -> Result<&Held, PhpException> {
        self.0.as_ref().ok_or_else(unmade_object)
    }
}

/// A certificate and its private key written in a PKCS#12 bundle, and read
/// from one. Only its static methods are called.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Pkcs12")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Pkcs12;

#[php_impl]
impl Pkcs12 {
    /// The iterations each key of a bundle is derived with, where the
    /// bundling names no other.
    const ITERATIONS: u32 = rustcrypto::PKCS12_ITERATIONS;

    /// The fewest iterations a key of a bundle is derived with, unless the
    /// bundling asks for fewer by name: OpenSSL's and .NET's default too.
    const FLOOR_ITERATIONS: u32 = rustcrypto::FLOOR_PKCS12_ITERATIONS;

    /// The most iterations a key of a bundle is derived with, so that every
    /// reader takes what every implementation writes.
    const MOST_ITERATIONS: u32 = rustcrypto::MOST_PKCS12_ITERATIONS;

    /// The bytes of each salt and each IV a bundle is written with.
    const SALT_LENGTH: usize = rustcrypto::PKCS12_SALT_LENGTH;

    /// The most bytes a bundle is read from.
    const MOST_BYTES: usize = rustcrypto::MOST_PKCS12_BYTES;

    /// The most bags a bundle is read with, those inside others among them.
    const MOST_BAGS: usize = rustcrypto::MOST_PKCS12_BAGS;

    /// How deep bags are read inside others, the outermost the first.
    const MOST_DEPTH: usize = rustcrypto::MOST_PKCS12_DEPTH;

    /// The most iterations the keys of a bundle are derived with in all,
    /// those of each key and each IV counted, unless the unbundling asks for
    /// another bound.
    const MOST_READ_ITERATIONS: u32 = rustcrypto::MOST_PKCS12_READ_ITERATIONS;

    /// `certificate` and `key` in a bundle written as `bundling` says, its
    /// salts and IVs drawn from `random`, a `Random\Randomizer`, PHP's own
    /// where it is left out. It holds the private key, so it is a secret,
    /// named as the key is.
    ///
    /// # Errors
    ///
    /// A `BundleError` of `BundleReason::Iterations`, `BelowFloor` or
    /// `Name` where the bundling asks for what is not written, and of
    /// `Unpaired` where the key is not the one the certificate is for; a
    /// `CryptoError` where the key's public half cannot be worked out, or
    /// the randomizer gives no bytes, with what it threw before it, asked
    /// in that order; a `TypeError` for a randomizer of another type.
    #[php(sensitive(key, bundling))]
    pub fn bundled(
        certificate: &Certificate,
        key: &PrivateKey,
        bundling: &Bundling,
        random: Option<&Zval>,
    ) -> Result<Secret, PhpException> {
        let (certificate, key, held) = (certificate.held()?, key.key()?, bundling.held()?);
        let mut asked = rustcrypto::Bundling::new(&held.password).iterated(held.iterations);
        if let Some(name) = &held.name {
            asked = asked.named(name);
        }
        if !held.floored {
            asked = asked.below_floor();
        }
        let bundle = drawing_or(
            random,
            |drawn| RustCrypto::new(drawn).bundled(certificate, key, &asked),
            BundleError::thrown,
        )?;
        // The bundle as the crate made it, its name and any hosts with it.
        Ok(Secret(bundle))
    }

    /// The private key and the certificates of `bundle`, a bundle anybody
    /// wrote, read as `unbundling` says. Its MAC is compared in constant
    /// time before anything in it is decrypted.
    ///
    /// # Errors
    ///
    /// An `UnbundleError` of the first thing that refuses it, and a
    /// `CryptoError` where its key's public half cannot be worked out.
    #[php(sensitive(bundle, unbundling))]
    pub fn unbundled(bundle: &Secret, unbundling: &Unbundling) -> Result<Unbundled, PhpException> {
        unbundling.read(bundle)
    }
}

/// Why a bundle is not written, by the name each has in every language. An
/// object PHP makes with no constructor holds the first, which PHP never
/// makes of a final class of an extension.
#[php_enum]
#[php(name = "Lunarlight\\Crypto\\BundleReason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BundleReason {
    /// The iterations are none, or more than `Pkcs12::MOST_ITERATIONS`.
    #[default]
    #[php(value = "iterations")]
    Iterations,
    /// The iterations are fewer than the floor, and the bundling did not
    /// ask for that by name.
    #[php(value = "below_floor")]
    BelowFloor,
    /// The name is empty, or holds a character past Unicode's first plane.
    #[php(value = "name")]
    Name,
    /// The key is not the one the certificate is for.
    #[php(value = "unpaired")]
    Unpaired,
}

/// A bundle that is not written: why. It names what is wrong and never the
/// password or the key, so it may be printed.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Crypto\\BundleError")]
#[php(extends(ce = invalid_argument_exception, stub = "\\InvalidArgumentException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct BundleError {
    reason: BundleReason,
}

#[php_impl]
impl BundleError {
    /// Why the bundle is not written.
    #[php(getter)]
    pub fn get_reason(&self) -> BundleReason {
        self.reason
    }

    /// Why the bundle is not written.
    pub fn reason(&self) -> BundleReason {
        self.reason
    }

    /// Why, in `snake_case`: the name of the reason, the same in every
    /// language.
    pub fn kind(&self) -> &'static str {
        self.reason.into()
    }
}

impl BundleError {
    /// The crate's refusal, to be thrown, with `previous` before it: what the
    /// source of random bytes threw. One of the key or of drawing is the
    /// `CryptoError` it is. One of a kind PHP has no case for yet is an `Error`
    /// that names it, which no build of the extension's own crate makes.
    fn thrown(error: rustcrypto::BundleError, previous: Option<Zval>) -> PhpException {
        let refused = match error {
            rustcrypto::BundleError::Crypto(refused) => {
                return CryptoError::thrown(refused, previous);
            }
            refused => refused,
        };
        let unknown = refused.kind();
        let made = BundleReason::try_from(refused.kind())
            .ok()
            .map(|reason| Made::new(Self { reason }, refused.to_string()));
        made.map(Made::thrown)
            .ok_or(unknown)
            .unwrap_or_else(failure::uncased)
    }
}
