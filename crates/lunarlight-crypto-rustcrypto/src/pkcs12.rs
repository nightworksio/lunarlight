//! A PKCS#12 bundle (RFC 7292) of a certificate and its private key, as a
//! server that takes its certificate and key as one file reads it, which
//! [`Bundling`] describes byte by byte.

use std::fmt;

use aes_gcm::aes::cipher::{BlockCipherEncrypt as _, KeyInit};
use aes_gcm::aes::{Aes256, Block};
use hmac::{Hmac, Mac as _};
use lunarlight_crypto::der::{self, Tag};
use lunarlight_crypto::x509::Certificate;
use lunarlight_crypto::{CryptoError, PrivateKey};
use lunarlight_rand::Random;
use lunarlight_secret::Secret;
use sha2::{Digest as _, Sha256};
use zeroize::Zeroizing;

use crate::RustCrypto;

/// The iterations each key of a bundle is derived with, where the caller
/// names no other.
pub const PKCS12_ITERATIONS: u32 = 10_000;

/// The fewest iterations a key of a bundle is derived with, unless the
/// caller asks for fewer by name with [`Bundling::below_floor`]: OpenSSL's
/// and .NET's default too, so that a password on a bundle costs a guess as
/// much as their bundles do.
pub const FLOOR_PKCS12_ITERATIONS: u32 = 10_000;

/// The most iterations a key of a bundle is derived with. .NET reads a
/// bundle whose derivations take at most 1,000,000 iterations in all, and
/// a bundle here derives three keys; and Cloudflare Workers' WebCrypto
/// derives none past 100,000, so every implementation writes what the
/// others do.
pub const MOST_PKCS12_ITERATIONS: u32 = 100_000;

/// The bytes of each salt and of each IV a bundle is written with.
pub const PKCS12_SALT_LENGTH: usize = 16;

/// The bytes of a key AES-256 and HMAC-SHA256 are keyed with.
const KEY_LENGTH: usize = 32;

/// The bytes of AES's block.
const BLOCK: usize = 16;

/// The bytes SHA-256 hashes at a time, which RFC 7292's derivation fills its
/// salt and its password out to.
const SHA256_BLOCK: usize = 64;

/// The identifier RFC 7292's derivation takes for a MAC's key.
const MAC_KEY: u8 = 3;

/// The contents of the object identifiers written here.
const DATA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x01];
const ENCRYPTED_DATA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x06];
const SHROUDED_KEY_BAG: &[u8] = &[
    0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x0c, 0x0a, 0x01, 0x02,
];
const CERT_BAG: &[u8] = &[
    0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x0c, 0x0a, 0x01, 0x03,
];
const X509_CERTIFICATE: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x16, 0x01];
const FRIENDLY_NAME: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x14];
const LOCAL_KEY_ID: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x15];
const PBES2: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x05, 0x0d];
const PBKDF2: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x05, 0x0c];
const HMAC_WITH_SHA256: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x02, 0x09];
const AES256_CBC: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x01, 0x2a];
const SHA256: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01];

/// A `NULL`, whole: the parameters of HMAC-SHA256 and of SHA-256, as
/// OpenSSL writes them.
const NULL: &[u8] = &[0x05, 0x00];

/// The tag of a `BMPString`.
const BMP_STRING: Tag = Tag::new(der::Class::Universal, false, 30);

/// How a bundle is written: under which password, filed under which name,
/// and with how many iterations its keys are derived.
///
/// A server built on .NET or the JVM, among others, is handed one file
/// that holds its certificate and its key, and reads it with a password,
/// which may be empty: the server is often handed no password at all, and
/// then the file's permissions are what keep the key. The bundle is laid
/// out as RFC 7292 has it, under algorithms that OpenSSL, .NET, the JVM
/// and Windows each read:
///
/// - The certificate, in a `certBag`, is encrypted under PBES2 (RFC 8018):
///   PBKDF2 with HMAC-SHA256 over the password's UTF-8 and a salt of
///   [`PKCS12_SALT_LENGTH`] bytes, and AES-256-CBC with an IV of 16 bytes
///   and PKCS#7's padding, in an `encryptedData`.
/// - The private key, its PKCS#8, is a `pkcs8ShroudedKeyBag` encrypted the
///   same way under a salt and an IV of its own, in a `data`.
/// - Both bags carry a `localKeyId`, the SHA-256 of the certificate's DER,
///   by which a reader pairs the key with its certificate: OpenSSL's
///   `pkcs12` writes its SHA-1 there, and a reader only compares the two
///   bags' identifiers, so either pairs them. They also carry a
///   `friendlyName` in a `BMPString` where the caller names one, which a
///   key store files the pair under.
/// - The whole is held to an HMAC-SHA256 under the key RFC 7292's
///   appendix B derives from the password with SHA-256, as a `BMPString`
///   ending in two zero bytes, and a salt of [`PKCS12_SALT_LENGTH`] bytes.
///   Its iterations are left out where they are one, as `macData` takes
///   one by default.
///
/// Each derivation takes [`PKCS12_ITERATIONS`] unless the caller names
/// another, from [`FLOOR_PKCS12_ITERATIONS`] to [`MOST_PKCS12_ITERATIONS`],
/// or from 1 where it asks with [`Bundling::below_floor`]. The bytes are drawn from
/// the [`Random`] the implementation is made with, sixteen at a time and in
/// this order: the certificate's salt and IV, the key's salt and IV, and
/// the MAC's salt, so that bytes a test chose make the same bundle in every
/// language.
///
/// Its `Debug` shows the password as the secret's own redaction.
#[derive(Debug, Clone, Copy)]
pub struct Bundling<'a> {
    password: &'a Secret<String>,
    name: Option<&'a str>,
    iterations: u32,
    floored: bool,
}

impl<'a> Bundling<'a> {
    /// A bundle under `password`, which may be empty, filed under no name,
    /// its keys derived with [`PKCS12_ITERATIONS`].
    #[must_use]
    pub const fn new(password: &'a Secret<String>) -> Self {
        Self {
            password,
            name: None,
            iterations: PKCS12_ITERATIONS,
            floored: true,
        }
    }

    /// The same bundle, the certificate and its key filed under `name`.
    #[must_use]
    pub const fn named(mut self, name: &'a str) -> Self {
        self.name = Some(name);
        self
    }

    /// The same bundle, each of its keys derived with `iterations`.
    #[must_use]
    pub const fn iterated(mut self, iterations: u32) -> Self {
        self.iterations = iterations;
        self
    }

    /// The same bundle, written even where its iterations are fewer than
    /// [`FLOOR_PKCS12_ITERATIONS`].
    ///
    /// It is for a test, which writes bundles by the hundred, and for a
    /// reader that takes fewer iterations and cannot be changed. A bundle
    /// written so is as cheap to guess the password of as its iterations
    /// say.
    #[must_use]
    pub const fn below_floor(mut self) -> Self {
        self.floored = false;
        self
    }
}

/// Why a bundle is not written.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum BundleError {
    /// The iterations are none, or more than [`MOST_PKCS12_ITERATIONS`].
    Iterations,
    /// The iterations are fewer than [`FLOOR_PKCS12_ITERATIONS`], and the
    /// bundling did not ask for that with [`Bundling::below_floor`].
    BelowFloor,
    /// The name is empty, or holds a character a `BMPString` does not.
    Name,
    /// The key is not the one the certificate is for.
    Unpaired,
    /// The key's public half could not be worked out, or no random bytes
    /// could be drawn.
    Crypto(CryptoError),
}

impl BundleError {
    /// The refusal's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as. One of the ports is named as its
    /// own error names it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Iterations => "iterations",
            Self::BelowFloor => "below_floor",
            Self::Name => "name",
            Self::Unpaired => "unpaired",
            Self::Crypto(error) => error.kind(),
        }
    }
}

impl fmt::Display for BundleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Iterations => write!(
                f,
                "a bundle's keys are derived with 1 to {MOST_PKCS12_ITERATIONS} iterations"
            ),
            Self::BelowFloor => write!(
                f,
                "a bundle's keys are derived with at least {FLOOR_PKCS12_ITERATIONS} iterations, unless it is written below the floor"
            ),
            Self::Name => f.write_str(
                "a bundle's name is of at least one character, each of Unicode's first plane",
            ),
            Self::Unpaired => f.write_str("the key is not the one the certificate is for"),
            Self::Crypto(error) => write!(f, "the bundle could not be written: {error}"),
        }
    }
}

impl std::error::Error for BundleError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Crypto(error) => Some(error),
            _ => None,
        }
    }
}

impl<R: Random> RustCrypto<R> {
    /// `certificate` and `key` in a PKCS#12 bundle written as `bundling`
    /// says, which [`Bundling`] describes byte by byte. It holds the private
    /// key, under a password that may be empty, so it is answered as a
    /// secret, named as the key is.
    ///
    /// # Errors
    ///
    /// [`BundleError::Iterations`], [`BundleError::BelowFloor`] and
    /// [`BundleError::Name`] where `bundling` asks for what is not written,
    /// [`BundleError::Unpaired`]
    /// where `key` is not the key `certificate` is for, and
    /// [`BundleError::Crypto`] where its public half cannot be worked out
    /// here, or no random bytes can be drawn, asked in that order.
    pub fn bundled(
        &self,
        certificate: &Certificate,
        key: &PrivateKey,
        bundling: &Bundling<'_>,
    ) -> Result<Secret<Vec<u8>>, BundleError> {
        if !(1..=MOST_PKCS12_ITERATIONS).contains(&bundling.iterations) {
            return Err(BundleError::Iterations);
        }
        if bundling.floored && bundling.iterations < FLOOR_PKCS12_ITERATIONS {
            return Err(BundleError::BelowFloor);
        }
        let name = bundling.name.map(bmp).transpose()?;
        if &self.public_half(key).map_err(BundleError::Crypto)? != certificate.key() {
            return Err(BundleError::Unpaired);
        }
        let mut drawn = [[0; PKCS12_SALT_LENGTH]; 5];
        self.random.fill(drawn.as_flattened_mut()).map_err(|_| {
            BundleError::Crypto(CryptoError::Unsealable {
                name: key.name().map(str::to_owned),
            })
        })?;
        let written = written(certificate, key, bundling, name.as_deref(), drawn);
        Ok(Secret::named_if(key.name(), written))
    }
}

/// `name` as the content of a `BMPString`: UTF-16, big-endian, of the
/// characters of Unicode's first plane alone.
fn bmp(name: &str) -> Result<Vec<u8>, BundleError> {
    if name.is_empty() || name.chars().any(|character| u32::from(character) > 0xffff) {
        return Err(BundleError::Name);
    }
    Ok(name.encode_utf16().flat_map(u16::to_be_bytes).collect())
}

/// The bundle of `certificate` and `key`, written as `bundling` says, filed
/// under the `BMPString` `name` where there is one, with the salts and the
/// IVs `drawn`, in the order they were drawn.
fn written(
    certificate: &Certificate,
    key: &PrivateKey,
    bundling: &Bundling<'_>,
    name: Option<&[u8]>,
    drawn: [[u8; PKCS12_SALT_LENGTH]; 5],
) -> Vec<u8> {
    let [certificate_salt, certificate_iv, key_salt, key_iv, mac_salt] = drawn;
    let password = bundling.password.expose().as_str();
    let iterations = bundling.iterations;
    let identifier = Sha256::digest(certificate.der());
    let attributes = attributes(&identifier, name);

    let bag = der::write(
        Tag::SEQUENCE,
        &[
            &oid(X509_CERTIFICATE),
            &der::write(
                Tag::explicit(0),
                &[&der::write(Tag::OCTET_STRING, &[certificate.der()])],
            ),
        ],
    );
    let certificates = safe_contents(CERT_BAG, &bag, &attributes);
    let (algorithm, encrypted) = shrouded(
        password.as_bytes(),
        &certificate_salt,
        certificate_iv,
        iterations,
        &certificates,
    );
    let information = der::write(
        Tag::SEQUENCE,
        &[
            &oid(DATA),
            &algorithm,
            &der::write(Tag::implicit(0), &[&encrypted]),
        ],
    );
    let encrypted_data = der::write(Tag::SEQUENCE, &[&der::integer(&[0]), &information]);
    let first = content_info(ENCRYPTED_DATA, &encrypted_data);

    let plain = key.pkcs8_der().expose();
    let (algorithm, encrypted) =
        shrouded(password.as_bytes(), &key_salt, key_iv, iterations, plain);
    let shrouded_key = der::write(
        Tag::SEQUENCE,
        &[&algorithm, &der::write(Tag::OCTET_STRING, &[&encrypted])],
    );
    let keys = safe_contents(SHROUDED_KEY_BAG, &shrouded_key, &attributes);
    let second = content_info(DATA, &der::write(Tag::OCTET_STRING, &[&keys]));

    let safe = der::write(Tag::SEQUENCE, &[&first, &second]);
    let mac = mac(password, &mac_salt, iterations, &safe);
    let digest_algorithm = der::write(Tag::SEQUENCE, &[&oid(SHA256), NULL]);
    let digest_info = der::write(
        Tag::SEQUENCE,
        &[&digest_algorithm, &der::write(Tag::OCTET_STRING, &[&mac])],
    );
    let salted = der::write(Tag::OCTET_STRING, &[&mac_salt]);
    // `macData` takes one iteration by default, and DER leaves out a value
    // its field takes by default.
    let counted = if iterations == 1 {
        Vec::new()
    } else {
        der::integer(&iterations.to_be_bytes())
    };
    let mac_data = der::write(Tag::SEQUENCE, &[&digest_info, &salted, &counted]);
    let authenticated = content_info(DATA, &der::write(Tag::OCTET_STRING, &[&safe]));
    der::write(
        Tag::SEQUENCE,
        &[&der::integer(&[3]), &authenticated, &mac_data],
    )
}

/// The object identifier whose content is `content`, as DER.
fn oid(content: &[u8]) -> Vec<u8> {
    der::write(Tag::OID, &[content])
}

/// A `ContentInfo` of the type `named`, `[0]` around `content`.
fn content_info(named: &[u8], content: &[u8]) -> Vec<u8> {
    der::write(
        Tag::SEQUENCE,
        &[&oid(named), &der::write(Tag::explicit(0), &[content])],
    )
}

/// The `SafeContents` of one bag of the type `named`, whose value is
/// `value`, with the attributes `attributes`.
fn safe_contents(named: &[u8], value: &[u8], attributes: &[u8]) -> Vec<u8> {
    let bag = der::write(
        Tag::SEQUENCE,
        &[
            &oid(named),
            &der::write(Tag::explicit(0), &[value]),
            attributes,
        ],
    );
    der::write(Tag::SEQUENCE, &[&bag])
}

/// The `SET OF` the attributes of a bag: its `localKeyId`, `identifier`,
/// and its `friendlyName` where it has the `BMPString` `name`, in the order
/// DER sorts a set's members in, by their bytes.
fn attributes(identifier: &[u8], name: Option<&[u8]>) -> Vec<u8> {
    let attribute = |named: &[u8], value: Vec<u8>| {
        der::write(
            Tag::SEQUENCE,
            &[&oid(named), &der::write(Tag::SET, &[&value])],
        )
    };
    let mut members = vec![attribute(
        LOCAL_KEY_ID,
        der::write(Tag::OCTET_STRING, &[identifier]),
    )];
    if let Some(name) = name {
        members.push(attribute(FRIENDLY_NAME, der::write(BMP_STRING, &[name])));
    }
    members.sort();
    let members: Vec<&[u8]> = members.iter().map(Vec::as_slice).collect();
    der::write(Tag::SET, &members)
}

/// The PBES2 `AlgorithmIdentifier` of a value encrypted under `salt`, `iv`
/// and `iterations`, and `plain` encrypted under it with the key PBKDF2
/// derives from `password`.
fn shrouded(
    password: &[u8],
    salt: &[u8],
    iv: [u8; BLOCK],
    iterations: u32,
    plain: &[u8],
) -> (Vec<u8>, Vec<u8>) {
    let mut key = Zeroizing::new([0; KEY_LENGTH]);
    pbkdf2::pbkdf2_hmac::<Sha256>(password, salt, iterations, key.as_mut_slice());
    let encrypted = cbc(&key, iv, plain);
    let parameters = der::write(
        Tag::SEQUENCE,
        &[
            &der::write(Tag::OCTET_STRING, &[salt]),
            &der::integer(&iterations.to_be_bytes()),
            &der::write(Tag::SEQUENCE, &[&oid(HMAC_WITH_SHA256), NULL]),
        ],
    );
    let derivation = der::write(Tag::SEQUENCE, &[&oid(PBKDF2), &parameters]);
    let scheme = der::write(
        Tag::SEQUENCE,
        &[&oid(AES256_CBC), &der::write(Tag::OCTET_STRING, &[&iv])],
    );
    let algorithm = der::write(
        Tag::SEQUENCE,
        &[
            &oid(PBES2),
            &der::write(Tag::SEQUENCE, &[&derivation, &scheme]),
        ],
    );
    (algorithm, encrypted)
}

/// `plain` encrypted with AES-256 under `key` in CBC from `iv`, padded as
/// PKCS#7 pads it: with as many bytes of that many as fill its last block,
/// a whole block of them where it fills its last already. The padded
/// plaintext is encrypted over where it lies, so no copy of it outlives
/// the call but the one the caller holds.
fn cbc(key: &[u8; KEY_LENGTH], iv: [u8; BLOCK], plain: &[u8]) -> Vec<u8> {
    let cipher = Aes256::new(key.into());
    let remainder = plain.len().checked_rem(BLOCK).unwrap_or_default();
    let padding = BLOCK.saturating_sub(remainder);
    let mut out = Vec::with_capacity(plain.len().saturating_add(padding));
    out.extend_from_slice(plain);
    out.extend(std::iter::repeat_n(
        u8::try_from(padding).unwrap_or_default(),
        padding,
    ));
    let mut chain = Block::from(iv);
    for block in out.as_chunks_mut::<BLOCK>().0 {
        for (byte, link) in block.iter_mut().zip(chain.iter()) {
            *byte ^= link;
        }
        chain = Block::from(*block);
        cipher.encrypt_block(&mut chain);
        *block = chain.into();
    }
    out
}

/// The HMAC-SHA256 of `safe` under the key RFC 7292's appendix B derives
/// for a MAC from `password` and `salt` with `iterations` of SHA-256.
fn mac(password: &str, salt: &[u8], iterations: u32, safe: &[u8]) -> [u8; KEY_LENGTH] {
    // HMAC fills a key shorter than its hash's block with zeros, so the key
    // so filled is the same key, of the one length its type takes whole.
    let mut key = Zeroizing::new([0; SHA256_BLOCK]);
    for (byte, derived) in key
        .iter_mut()
        .zip(mac_key(password, salt, iterations).iter())
    {
        *byte = *derived;
    }
    let mut hmac = <Hmac<Sha256> as KeyInit>::new((&*key).into());
    hmac.update(safe);
    hmac.finalize().into_bytes().into()
}

/// The key RFC 7292's appendix B derives for a MAC from `password` and
/// `salt` with `iterations` of SHA-256: the hash of a block of the
/// identifier 3, the salt and the password as a `BMPString` ending in two
/// zero bytes, each repeated to a whole number of blocks, hashed again
/// `iterations` less one times. A key of SHA-256's length takes one hash,
/// so the derivation's later rounds are never reached.
fn mac_key(password: &str, salt: &[u8], iterations: u32) -> Zeroizing<[u8; KEY_LENGTH]> {
    // UTF-16, as OpenSSL writes a password of characters past the first
    // plane: in two units each.
    let mut unicode: Zeroizing<Vec<u8>> =
        Zeroizing::new(password.encode_utf16().flat_map(u16::to_be_bytes).collect());
    unicode.extend_from_slice(&[0, 0]);
    let mut input = Zeroizing::new(vec![MAC_KEY; SHA256_BLOCK]);
    input.extend_from_slice(&filled(salt));
    input.extend_from_slice(&filled(&unicode));
    let mut key = Zeroizing::new([0; KEY_LENGTH]);
    key.copy_from_slice(&Sha256::digest(input.as_slice()));
    for _ in 1..iterations {
        let again = Sha256::digest(key.as_slice());
        key.copy_from_slice(&again);
    }
    key
}

/// `bytes` repeated to the least whole number of SHA-256's blocks that holds
/// them.
fn filled(bytes: &[u8]) -> Zeroizing<Vec<u8>> {
    let length = bytes.len().next_multiple_of(SHA256_BLOCK);
    Zeroizing::new(bytes.iter().copied().cycle().take(length).collect())
}

#[cfg(test)]
mod tests;
