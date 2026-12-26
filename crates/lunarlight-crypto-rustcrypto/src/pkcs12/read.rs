//! A PKCS#12 bundle anybody wrote, read by its password within bounds: its
//! private key and its certificates, once its MAC holds.

use std::fmt;

use lunarlight_crypto::der::{self, Reader, Tag};
use lunarlight_crypto::x509::{Certificate, X509Error};
use lunarlight_crypto::{CryptoError, Hash, KeyError, PrivateKey, SharedKey, hmac_holds};
use lunarlight_rand::Random;
use lunarlight_secret::Secret;
use zeroize::Zeroizing;

use super::cipher::Cipher;
use super::derive::{Use, derived, pbkdf2};
use super::{
    AES256_CBC, CERT_BAG, DATA, ENCRYPTED_DATA, HMAC_WITH_SHA256, PBES2, PBKDF2, SHA256,
    SHROUDED_KEY_BAG, X509_CERTIFICATE,
};
use crate::RustCrypto;

/// The most bytes a bundle is read from: room for the longest key and ten
/// of the longest certificates that are read, and what is written around
/// them.
pub const MOST_PKCS12_BYTES: usize = 256 * 1024;

/// The most bags a bundle is read with, those inside others among them.
pub const MOST_PKCS12_BAGS: usize = 64;

/// How deep bags are read inside others, the outermost the first: a
/// writer that nests them at all, which few do, nests them once.
pub const MOST_PKCS12_DEPTH: usize = 4;

/// The most iterations the keys of a bundle are derived with in all, unless
/// the caller asks for another bound with [`Unbundling::within`]: .NET's
/// own. [`Unbundling`] says what is counted.
pub const MOST_PKCS12_READ_ITERATIONS: u32 = 1_000_000;

/// The contents of the object identifiers that are read and never written.
const KEY_BAG: &[u8] = &[
    0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x0c, 0x0a, 0x01, 0x01,
];
const SAFE_CONTENTS_BAG: &[u8] = &[
    0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x0c, 0x0a, 0x01, 0x06,
];
const SHA1: &[u8] = &[0x2b, 0x0e, 0x03, 0x02, 0x1a];
const SHA384: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x02];
const SHA512: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x03];
const HMAC_WITH_SHA1: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x02, 0x07];
const HMAC_WITH_SHA384: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x02, 0x0a];
const HMAC_WITH_SHA512: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x02, 0x0b];
const AES128_CBC: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x01, 0x02];
const AES192_CBC: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x01, 0x16];
const TRIPLE_DES_CBC: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x03, 0x07];
const SHA1_AND_3_KEY_TRIPLE_DES: &[u8] =
    &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x0c, 0x01, 0x03];
const SHA1_AND_128_BIT_RC2: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x0c, 0x01, 0x05];
const SHA1_AND_40_BIT_RC2: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x0c, 0x01, 0x06];

/// The bytes of the IV of triple DES and of RC2, as long as their block.
const OLD_IV: usize = 8;

/// An algorithm older bundles are written under, which is read only where
/// the caller allows it by its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum OldAlgorithm {
    /// SHA-1, in the MAC a bundle is held to or in the HMAC PBKDF2 derives
    /// a key with.
    Sha1,
    /// Triple DES under three keys, in PBES2 or under the derivation of RFC
    /// 7292, which takes SHA-1.
    TripleDes,
    /// RC2 of 40 or 128 bits, under the derivation of RFC 7292, which takes
    /// SHA-1. The key of 40 bits is one anybody can search for: what it
    /// encrypts, the certificates as a rule, is as good as public.
    Rc2,
}

impl OldAlgorithm {
    /// The algorithm's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Sha1 => "sha1",
            Self::TripleDes => "triple_des",
            Self::Rc2 => "rc2",
        }
    }
}

/// How a bundle is read: by which password, within how many iterations, and
/// under which algorithms beside those it is read under by default.
///
/// A bundle is read as RFC 7292 lays one out, in DER, by its password
/// alone. Its MAC is computed and compared, in time that says nothing of
/// where it differs, before anything in it is decrypted, so an altered
/// bundle and a wrong password decrypt nothing; one with no MAC, or signed
/// with a key in place of one, is not read. What it holds is refused rather
/// than passed over: a bag of a kind that is no key and no X.509
/// certificate, such as a revocation list, refuses the bundle.
///
/// It is read under these algorithms, and under each [`OldAlgorithm`] the
/// caller names with [`Unbundling::allowing`]:
///
/// - a MAC of HMAC over SHA-256, SHA-384 or SHA-512, under the key RFC
///   7292's appendix B derives from the password;
/// - PBES2 (RFC 8018), of PBKDF2 with HMAC over any of the three and
///   AES-128, AES-192 or AES-256 in CBC.
///
/// The password is a `BMPString` ending in two zero bytes where RFC 7292
/// derives, and its UTF-8 where PBKDF2 does, and it may be empty.
///
/// The iterations are bounded in all, since what a bundle asks of whoever
/// reads it is anybody's to write. Each derivation counts its own: the key
/// of the MAC, the key of a value under PBES2, and the key and the IV of one
/// under an older scheme, which are derived apart. A derivation of more bytes
/// than its hash has runs them once for each hash it takes, which is twice at
/// most here, for a key under SHA-1.
///
/// Its bytes ([`MOST_PKCS12_BYTES`]), its bags ([`MOST_PKCS12_BAGS`]) and how
/// deep they nest ([`MOST_PKCS12_DEPTH`]) are bounded too.
///
/// Its `Debug` shows the password as the secret's own redaction.
#[derive(Debug, Clone, Copy)]
pub struct Unbundling<'a> {
    password: &'a Secret<String>,
    most: u32,
    allowed: &'a [OldAlgorithm],
}

impl<'a> Unbundling<'a> {
    /// A reading by `password`, which may be empty, within
    /// [`MOST_PKCS12_READ_ITERATIONS`] and under no old algorithm.
    #[must_use]
    pub const fn new(password: &'a Secret<String>) -> Self {
        Self {
            password,
            most: MOST_PKCS12_READ_ITERATIONS,
            allowed: &[],
        }
    }

    /// The same reading, within `iterations` in all, those of each
    /// derivation counted.
    #[must_use]
    pub const fn within(mut self, iterations: u32) -> Self {
        self.most = iterations;
        self
    }

    /// The same reading, under each of `allowed` too.
    #[must_use]
    pub const fn allowing(mut self, allowed: &'a [OldAlgorithm]) -> Self {
        self.allowed = allowed;
        self
    }
}

/// What a bundle holds: a private key, where it has one, and its
/// certificates.
///
/// Its `Debug` shows the key as its own redaction.
#[derive(Debug, Clone)]
pub struct Unbundled {
    key: Option<PrivateKey>,
    certificates: Vec<Certificate>,
}

impl Unbundled {
    /// The private key, named as the bundle is, where it holds one.
    #[must_use]
    pub const fn key(&self) -> Option<&PrivateKey> {
        self.key.as_ref()
    }

    /// The certificates: the key's own first, where there is a key, and the
    /// others in the order the bundle holds them.
    #[must_use]
    pub fn certificates(&self) -> &[Certificate] {
        &self.certificates
    }

    /// The private key and the certificates, as they are.
    #[must_use]
    pub fn into_parts(self) -> (Option<PrivateKey>, Vec<Certificate>) {
        (self.key, self.certificates)
    }
}

/// Why a bundle is not read. None of it says anything of the password or
/// the key.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum UnbundleError {
    /// It is longer than [`MOST_PKCS12_BYTES`], or holds more than
    /// [`MOST_PKCS12_BAGS`] bags or bags deeper than [`MOST_PKCS12_DEPTH`].
    TooLarge,
    /// It is not one bundle in DER as RFC 7292 lays it out.
    Malformed,
    /// It has no MAC, so nothing says it is what its writer wrote.
    Unauthenticated,
    /// It is written under an old algorithm the caller did not allow.
    OldAlgorithm(OldAlgorithm),
    /// It is written under an algorithm, signed with a key, or holds a kind
    /// of bag, that is not read here.
    Unsupported,
    /// Its keys are derived with no iterations, or with more in all than
    /// the caller reads.
    Iterations,
    /// Its MAC is not its password's: the password is another, or the
    /// bundle is not as it was written.
    WrongPassword,
    /// Its MAC holds, and a value in it does not decrypt.
    Undeciphered,
    /// Its private key is not one that is read here.
    UnreadableKey(KeyError),
    /// One of its certificates is not one that is read here.
    UnreadableCertificate(X509Error),
    /// It holds more than one private key.
    SeveralKeys,
    /// It holds certificates, and none of them is its key's.
    Unpaired,
    /// The key's public half could not be worked out.
    Crypto(CryptoError),
}

impl UnbundleError {
    /// The refusal's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as. One of the ports is named as its
    /// own error names it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::TooLarge => "too_large",
            Self::Malformed => "malformed",
            Self::Unauthenticated => "unauthenticated",
            Self::OldAlgorithm(_) => "old_algorithm",
            Self::Unsupported => "unsupported",
            Self::Iterations => "iterations",
            Self::WrongPassword => "wrong_password",
            Self::Undeciphered => "undeciphered",
            Self::UnreadableKey(_) => "unreadable_key",
            Self::UnreadableCertificate(_) => "unreadable_certificate",
            Self::SeveralKeys => "several_keys",
            Self::Unpaired => "unpaired",
            Self::Crypto(error) => error.kind(),
        }
    }
}

impl fmt::Display for UnbundleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge => f.write_str("the bundle is larger than a bundle is read from"),
            Self::Malformed => f.write_str("the bytes are not one PKCS#12 bundle in DER"),
            Self::Unauthenticated => f.write_str("the bundle has no MAC to be held to"),
            Self::OldAlgorithm(old) => write!(
                f,
                "the bundle is written under {}, which is read only where it is allowed by name",
                old.name()
            ),
            Self::Unsupported => f.write_str(
                "the bundle is written under an algorithm, or holds a kind of value, that is not read here",
            ),
            Self::Iterations => f.write_str(
                "the bundle's keys are derived with no iterations, or with more than it is read within",
            ),
            Self::WrongPassword => {
                f.write_str("the password is not the bundle's, or the bundle was altered")
            }
            Self::Undeciphered => {
                f.write_str("a value of the bundle does not decrypt under its password")
            }
            Self::UnreadableKey(error) => write!(f, "the bundle's key cannot be read: {error}"),
            Self::UnreadableCertificate(error) => {
                write!(f, "a certificate of the bundle cannot be read: {error}")
            }
            Self::SeveralKeys => f.write_str("the bundle holds more than one private key"),
            Self::Unpaired => f.write_str("no certificate of the bundle is its key's"),
            Self::Crypto(error) => write!(f, "the bundle's key cannot be used: {error}"),
        }
    }
}

impl std::error::Error for UnbundleError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::UnreadableKey(error) => Some(error),
            Self::UnreadableCertificate(error) => Some(error),
            Self::Crypto(error) => Some(error),
            _ => None,
        }
    }
}

impl<R: Random> RustCrypto<R> {
    /// The private key and the certificates of the PKCS#12 bundle `bundle`,
    /// read as `unbundling` says, which [`Unbundling`] describes. The key is
    /// a secret named as the bundle is. It draws nothing.
    ///
    /// # Errors
    ///
    /// The [`UnbundleError`] of the first thing that refuses it: its size,
    /// its outermost structure, its MAC and what that is taken under, then
    /// each value in the order the bundle holds them, and last whether its
    /// key is one of its certificates'.
    pub fn unbundled(
        &self,
        bundle: &Secret<Vec<u8>>,
        unbundling: &Unbundling<'_>,
    ) -> Result<Unbundled, UnbundleError> {
        if bundle.expose().len() > MOST_PKCS12_BYTES {
            return Err(UnbundleError::TooLarge);
        }
        let mut reading = Reading {
            bundle,
            unbundling,
            left: unbundling.most,
            bags: 0,
            key: None,
            certificates: Vec::new(),
        };
        let safe = reading.authenticated()?;
        reading.contents(safe)?;
        let (key, mut certificates) = (reading.key, reading.certificates);
        if let Some(key) = key.as_ref().filter(|_| !certificates.is_empty()) {
            let public = self.public_half(key).map_err(UnbundleError::Crypto)?;
            let own = certificates.iter().position(|held| held.key() == &public);
            let own = certificates.remove(own.ok_or(UnbundleError::Unpaired)?);
            certificates.insert(0, own);
        }
        Ok(Unbundled { key, certificates })
    }
}

/// A bundle while it is read.
struct Reading<'a> {
    bundle: &'a Secret<Vec<u8>>,
    unbundling: &'a Unbundling<'a>,
    /// The iterations it may still ask for.
    left: u32,
    /// The bags read so far.
    bags: usize,
    key: Option<PrivateKey>,
    certificates: Vec<Certificate>,
}

/// How a value is encrypted: the cipher, and its key and its IV, derived
/// from the password.
struct Under {
    cipher: Cipher,
    key: Zeroizing<Vec<u8>>,
    iv: Zeroizing<Vec<u8>>,
}

impl<'a> Reading<'a> {
    /// The `AuthenticatedSafe` of the bundle, once its MAC holds.
    fn authenticated(&mut self) -> Result<&'a [u8], UnbundleError> {
        let mut bundle = sequence(self.bundle.expose())?;
        if element(&mut bundle, Tag::INTEGER)? != [3] {
            return Err(UnbundleError::Malformed);
        }
        let (named, content) = content_info(element(&mut bundle, Tag::SEQUENCE)?)?;
        let mac = bundle.optional(Tag::SEQUENCE);
        ended(&bundle)?;
        if named != DATA {
            // Signed with a key in place of a MAC.
            return Err(UnbundleError::Unsupported);
        }
        let safe = whole(content, Tag::OCTET_STRING)?;
        self.held(mac.ok_or(UnbundleError::Unauthenticated)?, safe)?;
        Ok(safe)
    }

    /// Whether the MAC whose `MacData` has the content `mac` is `safe`'s
    /// under the password, compared in constant time.
    fn held(&mut self, mac: &[u8], safe: &[u8]) -> Result<(), UnbundleError> {
        let mut mac = Reader::new(mac);
        let mut info = Reader::new(element(&mut mac, Tag::SEQUENCE)?);
        let (named, parameters) = algorithm(&mut info)?;
        let tag = element(&mut info, Tag::OCTET_STRING)?;
        ended(&info)?;
        let salt = element(&mut mac, Tag::OCTET_STRING)?;
        let count = mac.optional(Tag::INTEGER).unwrap_or(&[1]);
        ended(&mac)?;
        let hash = match named {
            SHA1 => Hash::Sha1,
            SHA256 => Hash::Sha256,
            SHA384 => Hash::Sha384,
            SHA512 => Hash::Sha512,
            _ => return Err(UnbundleError::Unsupported),
        };
        parameterless(parameters)?;
        self.hashes_with(hash)?;
        let iterations = self.iterations(count)?;
        let password = self.unbundling.password.expose();
        let key = derived(hash, Use::Mac, password, salt, iterations, hash.length());
        let key = SharedKey::new(Secret::new(key.to_vec()));
        if key.is_ok_and(|key| hmac_holds(&key, hash, safe, tag)) {
            Ok(())
        } else {
            Err(UnbundleError::WrongPassword)
        }
    }

    /// Reads the bags of each part of the `AuthenticatedSafe` `safe`.
    fn contents(&mut self, safe: &'a [u8]) -> Result<(), UnbundleError> {
        let mut parts = sequence(safe)?;
        while !parts.is_empty() {
            let (named, content) = content_info(element(&mut parts, Tag::SEQUENCE)?)?;
            match named {
                DATA => self.safe(whole(content, Tag::OCTET_STRING)?, 1)?,
                ENCRYPTED_DATA => {
                    let plain = self.encrypted_data(content)?;
                    self.safe(&plain, 1)?;
                }
                _ => return Err(UnbundleError::Unsupported),
            }
        }
        Ok(())
    }

    /// What the `EncryptedData` `content` holds, decrypted.
    fn encrypted_data(&mut self, content: &[u8]) -> Result<Zeroizing<Vec<u8>>, UnbundleError> {
        let mut data = sequence(content)?;
        if element(&mut data, Tag::INTEGER)? != [0] {
            return Err(UnbundleError::Malformed);
        }
        let mut information = Reader::new(element(&mut data, Tag::SEQUENCE)?);
        ended(&data)?;
        if element(&mut information, Tag::OID)? != DATA {
            return Err(UnbundleError::Unsupported);
        }
        let named = algorithm(&mut information)?;
        let sealed = element(&mut information, Tag::implicit(0))?;
        ended(&information)?;
        self.opened(named, sealed)
    }

    /// Reads the bags of the `SafeContents` `contents`, which is `depth`
    /// deep.
    fn safe(&mut self, contents: &[u8], depth: usize) -> Result<(), UnbundleError> {
        if depth > MOST_PKCS12_DEPTH {
            return Err(UnbundleError::TooLarge);
        }
        let mut bags = sequence(contents)?;
        while !bags.is_empty() {
            let mut bag = Reader::new(element(&mut bags, Tag::SEQUENCE)?);
            self.bags = self.bags.saturating_add(1);
            if self.bags > MOST_PKCS12_BAGS {
                return Err(UnbundleError::TooLarge);
            }
            let named = element(&mut bag, Tag::OID)?;
            let value = element(&mut bag, Tag::explicit(0))?;
            // A name and an identifier of the pair, which its key tells
            // better: they are read past.
            bag.optional(Tag::SET);
            ended(&bag)?;
            match named {
                KEY_BAG => self.private(value)?,
                SHROUDED_KEY_BAG => {
                    let mut shrouded = sequence(value)?;
                    let named = algorithm(&mut shrouded)?;
                    let sealed = element(&mut shrouded, Tag::OCTET_STRING)?;
                    ended(&shrouded)?;
                    let plain = self.opened(named, sealed)?;
                    self.private(&plain)?;
                }
                CERT_BAG => self.certificate(value)?,
                SAFE_CONTENTS_BAG => self.safe(value, depth.saturating_add(1))?,
                _ => return Err(UnbundleError::Unsupported),
            }
        }
        Ok(())
    }

    /// Reads the private key whose PKCS#8 is `der`.
    fn private(&mut self, der: &[u8]) -> Result<(), UnbundleError> {
        if self.key.is_some() {
            return Err(UnbundleError::SeveralKeys);
        }
        let key = PrivateKey::from_pkcs8(self.bundle.derived(der.to_vec()));
        self.key = Some(key.map_err(UnbundleError::UnreadableKey)?);
        Ok(())
    }

    /// Reads the certificate the `CertBag` `value` holds.
    fn certificate(&mut self, value: &[u8]) -> Result<(), UnbundleError> {
        let mut bag = sequence(value)?;
        let named = element(&mut bag, Tag::OID)?;
        let held = element(&mut bag, Tag::explicit(0))?;
        ended(&bag)?;
        if named != X509_CERTIFICATE {
            return Err(UnbundleError::Unsupported);
        }
        let read = Certificate::read(whole(held, Tag::OCTET_STRING)?);
        self.certificates
            .push(read.map_err(UnbundleError::UnreadableCertificate)?);
        Ok(())
    }

    /// What `sealed` holds under the algorithm `named` and the parameters
    /// beside it.
    fn opened(
        &mut self,
        (named, parameters): (&[u8], &[u8]),
        sealed: &[u8],
    ) -> Result<Zeroizing<Vec<u8>>, UnbundleError> {
        let under = match named {
            PBES2 => self.pbes2(parameters)?,
            SHA1_AND_3_KEY_TRIPLE_DES => self.old(Cipher::TripleDes, 24, parameters)?,
            SHA1_AND_128_BIT_RC2 => self.old(Cipher::Rc2, 16, parameters)?,
            SHA1_AND_40_BIT_RC2 => self.old(Cipher::Rc2, 5, parameters)?,
            _ => return Err(UnbundleError::Unsupported),
        };
        under
            .cipher
            .opened(&under.key, &under.iv, sealed)
            .ok_or(UnbundleError::Undeciphered)
    }

    /// What the `PBES2-params` `parameters` derive: a key by PBKDF2, for a
    /// cipher that carries its IV.
    fn pbes2(&mut self, parameters: &[u8]) -> Result<Under, UnbundleError> {
        let mut parameters = sequence(parameters)?;
        let (function, derivation) = algorithm(&mut parameters)?;
        let (scheme, iv) = algorithm(&mut parameters)?;
        ended(&parameters)?;
        if function != PBKDF2 {
            return Err(UnbundleError::Unsupported);
        }
        let mut derivation = sequence(derivation)?;
        // A salt from another source is a choice RFC 8018 leaves for later.
        let salt = element(&mut derivation, Tag::OCTET_STRING)?;
        let count = element(&mut derivation, Tag::INTEGER)?;
        let stated = derivation.optional(Tag::INTEGER);
        let hash = if derivation.is_empty() {
            Hash::Sha1
        } else {
            let (named, parameters) = algorithm(&mut derivation)?;
            ended(&derivation)?;
            let hash = match named {
                HMAC_WITH_SHA1 => Hash::Sha1,
                HMAC_WITH_SHA256 => Hash::Sha256,
                HMAC_WITH_SHA384 => Hash::Sha384,
                HMAC_WITH_SHA512 => Hash::Sha512,
                _ => return Err(UnbundleError::Unsupported),
            };
            parameterless(parameters)?;
            hash
        };
        let (cipher, length) = match scheme {
            AES128_CBC => (Cipher::Aes, 16_u8),
            AES192_CBC => (Cipher::Aes, 24),
            AES256_CBC => (Cipher::Aes, 32),
            TRIPLE_DES_CBC => (Cipher::TripleDes, 24),
            _ => return Err(UnbundleError::Unsupported),
        };
        let iv = whole(iv, Tag::OCTET_STRING)?;
        if stated.is_some_and(|stated| stated != [length]) {
            return Err(UnbundleError::Malformed);
        }
        self.hashes_with(hash)?;
        if cipher == Cipher::TripleDes {
            self.allows(OldAlgorithm::TripleDes)?;
        }
        let iterations = self.iterations(count)?;
        let password = self.unbundling.password.expose();
        Ok(Under {
            cipher,
            key: pbkdf2(hash, password, salt, iterations, usize::from(length)),
            iv: Zeroizing::new(iv.to_vec()),
        })
    }

    /// What the `pkcs-12PbeParams` `parameters` derive with SHA-1: a key of
    /// `length` bytes and an IV for the old cipher `cipher`.
    fn old(
        &mut self,
        cipher: Cipher,
        length: usize,
        parameters: &[u8],
    ) -> Result<Under, UnbundleError> {
        let mut parameters = sequence(parameters)?;
        let salt = element(&mut parameters, Tag::OCTET_STRING)?;
        let count = element(&mut parameters, Tag::INTEGER)?;
        ended(&parameters)?;
        self.allows(if cipher == Cipher::TripleDes {
            OldAlgorithm::TripleDes
        } else {
            OldAlgorithm::Rc2
        })?;
        // The key and the IV are derived apart, so each takes its own.
        self.iterations(count)?;
        let iterations = self.iterations(count)?;
        let password = self.unbundling.password.expose();
        let of = |purpose, length| derived(Hash::Sha1, purpose, password, salt, iterations, length);
        Ok(Under {
            cipher,
            key: of(Use::Key, length),
            iv: of(Use::Iv, OLD_IV),
        })
    }

    /// Whether a bundle may hash with `hash`.
    fn hashes_with(&self, hash: Hash) -> Result<(), UnbundleError> {
        if hash == Hash::Sha1 {
            self.allows(OldAlgorithm::Sha1)
        } else {
            Ok(())
        }
    }

    /// Whether the caller allowed `old`.
    fn allows(&self, old: OldAlgorithm) -> Result<(), UnbundleError> {
        if self.unbundling.allowed.contains(&old) {
            Ok(())
        } else {
            Err(UnbundleError::OldAlgorithm(old))
        }
    }

    /// The iterations the `INTEGER` of the content `count` asks for, taken
    /// from those that are left, once for each derivation.
    fn iterations(&mut self, count: &[u8]) -> Result<u32, UnbundleError> {
        let digits = der::unsigned(count).ok_or(UnbundleError::Malformed)?;
        let asked = digits.iter().try_fold(0_u32, |sum, byte| {
            sum.checked_mul(256)?.checked_add(u32::from(*byte))
        });
        let asked = asked.filter(|asked| *asked != 0);
        let asked = asked.ok_or(UnbundleError::Iterations)?;
        let left = self.left.checked_sub(asked);
        self.left = left.ok_or(UnbundleError::Iterations)?;
        Ok(asked)
    }
}

/// A reader over the content of the `SEQUENCE` that is the whole of `der`.
fn sequence(der: &[u8]) -> Result<Reader<'_>, UnbundleError> {
    whole(der, Tag::SEQUENCE).map(Reader::new)
}

/// The content of the element of tag `tag` that is the whole of `der`.
fn whole(der: &[u8], tag: Tag) -> Result<&[u8], UnbundleError> {
    der::whole(der, tag).ok_or(UnbundleError::Malformed)
}

/// The content of the next element of `reader`, which is to be `tag`.
fn element<'a>(reader: &mut Reader<'a>, tag: Tag) -> Result<&'a [u8], UnbundleError> {
    reader.element(tag).ok_or(UnbundleError::Malformed)
}

/// That `reader` holds nothing more.
fn ended(reader: &Reader<'_>) -> Result<(), UnbundleError> {
    reader.end().ok_or(UnbundleError::Malformed)
}

/// The type of the `ContentInfo` of the content `info`, and what its `[0]`
/// holds.
fn content_info(info: &[u8]) -> Result<(&[u8], &[u8]), UnbundleError> {
    let mut info = Reader::new(info);
    let named = element(&mut info, Tag::OID)?;
    let content = element(&mut info, Tag::explicit(0))?;
    ended(&info)?;
    Ok((named, content))
}

/// The algorithm the next `AlgorithmIdentifier` of `reader` names, and its
/// parameters as they are written, no bytes where it has none.
fn algorithm<'a>(reader: &mut Reader<'a>) -> Result<(&'a [u8], &'a [u8]), UnbundleError> {
    let mut identifier = Reader::new(element(reader, Tag::SEQUENCE)?);
    let named = element(&mut identifier, Tag::OID)?;
    Ok((named, identifier.rest()))
}

/// That a hash's parameters are the `NULL` or the nothing one has.
fn parameterless(parameters: &[u8]) -> Result<(), UnbundleError> {
    if parameters.is_empty() || parameters == super::NULL {
        Ok(())
    } else {
        Err(UnbundleError::Malformed)
    }
}

#[cfg(test)]
mod tests;
