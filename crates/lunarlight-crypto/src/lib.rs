//! Layer 1, values: the ports a signature is made and checked through, a
//! value sealed and a secret agreed, the keys they take, and a digest of
//! framed parts.
//!
//! A signature needs a library, and which one is the host's choice: one that
//! builds natively, one that builds for a component, or the host's own Web
//! Crypto. So signing, verifying and sealing are ports, and the libraries
//! are adapters of them.
//!
//! What every adapter needs alike is here, once: the algorithms by the names
//! JWS, HTTP Message Signatures and COSE give them, and the keys, read from
//! every form they are handed out in and checked before any library is
//! asked to use them.
//!
//! What is here:
//!
//! - [`Algorithm`], [`KeyKind`] and [`Curve`]: what signs, and with what,
//!   ECDSA with the hash of the other curve and ML-DSA (FIPS 204) among
//!   them. RSA over SHA-1 and ML-DSA are checked and never made
//!   ([`Algorithm::signs`]). A curve turns an ECDSA signature written as
//!   DER into the fixed length the ports take, and back.
//! - [`PublicKey`], read from a `SubjectPublicKeyInfo`, PKCS#1, PEM or a
//!   JWK and written back as each, with the text its JWK thumbprint hashes,
//!   and from a `COSE_Key` ([`PublicKey::from_cose`]), as a [`CoseKey`]
//!   with the algorithm it names and the bytes it takes.
//!   [`takes`](PublicKey::takes) says whether a signature is made or checked with it at all: an
//!   RSA key with an odd modulus of [`FEWEST_RSA_BITS`] to [`MOST_RSA_BITS`]
//!   bits and an odd exponent above 1 and at most 2^33 - 1, as every
//!   implementation takes one ([`takes_from`](PublicKey::takes_from) moves the floor).
//! - [`PrivateKey`], read from PKCS#8, PKCS#1, SEC1, PEM or a JWK, or made
//!   from a scalar and its point or from an Ed25519 seed, and held as
//!   PKCS#8 in a [`Secret`](lunarlight_secret::Secret), and [`SharedKey`],
//!   the secret an HMAC is keyed with and a value is sealed under. Neither
//!   prints its key, and both are zeroed when dropped. [`Key`] owns either,
//!   read once from a secret's text by the algorithm it signs under, and
//!   [`PublicKey::raw`] reads a public key from the bytes a peer hands over
//!   beside its kind.
//! - [`Ed25519Pkcs8`], an Ed25519 key's seed and the public key it carries,
//!   read out of whatever PKCS#8 it came in, and [`ED25519_PKCS8_PREFIX`]
//!   and [`P256_UNPAIRED_PKCS8_PREFIX`], the PKCS#8 a seed or a P-256
//!   scalar is written into for a host to import, so that every
//!   implementation whose library takes the private value alone reads the
//!   same key out of the same bytes.
//! - [`Jwk`] and [`JwkSet`], the keys of RFC 7517, bounded by [`Limits`]. A
//!   set passes over a member it cannot use, as RFC 7517 allows, so one
//!   key of a kind not read here does not stop the others from being found.
//!   A set is written as an issuer publishes it ([`JwkSet::to_json`]): each
//!   key's public members with its `kid`, `alg` and `use`, in the order of
//!   their names, so the same set is the same bytes in every language, and
//!   never a private member or a shared key.
//! - [`jws`], a JSON Web Signature in its compact form: what is signed, a
//!   JWT's header and its claims written in the order the caller gives
//!   them, a token read within bounds with its `alg` and `crit` checked and
//!   its `kid` looked up in a [`JwkSet`], and its signature checked through
//!   the [`Verifier`] port.
//! - [`Signer`], [`Verifier`] and [`Sealer`], the ports, each with a
//!   `Dyn…` twin for a trait object, and [`Sealing`], what a value is
//!   sealed for, with the [`Cipher`] it is sealed with: AES-256-GCM, or
//!   ChaCha20-Poly1305 for a host without AES in its instructions, each a
//!   value kept with its own salt and nonce, and sealed under a key of its
//!   own.
//! - [`SealingKey`], a 32-byte key of the caller's that values are sealed
//!   under through [`Sealer`], with associated data, a nonce no caller hands
//!   over, and the version of the form as the first byte.
//! - [`ed25519_weak`], the Ed25519 points a strict verifier refuses, those
//!   of small order and those whose coordinate is not reduced, which every
//!   implementation of the ports refuses before its library is asked.
//! - [`BoxSealer`] and [`DynBoxSealer`], the port of libsodium's sealed
//!   box, which seals a value for whoever holds a private key, and
//!   [`BoxPublicKey`] and [`BoxPrivateKey`], the X25519 halves it takes.
//! - [`KeyAgreement`] and [`DynKeyAgreement`], the port of elliptic curve
//!   Diffie-Hellman on P-256, and [`AgreementPublicKey`] and
//!   [`AgreementPrivateKey`], the halves it takes, as Web Push hands them
//!   out.
//! - [`PushSealer`] and [`DynPushSealer`], the port of RFC 8188's
//!   `aes128gcm` content coding and of Web Push's messages in it (RFC
//!   8291), with [`Subscription`], [`AuthSecret`] and [`Coding`], what a
//!   body is sealed for.
//! - [`vapid`], how an application server names itself to a push service
//!   (RFC 8292): its key on P-256, read from any form a private key is
//!   read from or from the base64url pair Web Push libraries hand out, the
//!   token signed through [`Signer`] for a push service's origin, good for
//!   at most a day by the clock the caller hands in and naming a
//!   `mailto:` or `https:` contact, and the `vapid t=…, k=…` value that
//!   carries it.
//! - [`der`], the reader of the DER keys and certificates travel in: one
//!   element at a time, in the one spelling DER gives each, with tag
//!   numbers of more than one byte, and never past the bytes it is handed;
//!   and its writers, which write that spelling and no other.
//! - [`pem`], the armour around DER (RFC 7468), written and read for
//!   anything public; a private key's block is refused there, read and
//!   written by [`PrivateKey`], which keeps it secret, and written for a
//!   PKCS#8 key of any kind by [`pem::armour_private`], from one secret into
//!   another.
//! - [`x509`], an X.509 certificate read whole within bounds, and a chain
//!   of them checked through [`Verifier`] to roots the caller gives, at the
//!   moment the caller's clock gives: each certificate and the root held
//!   to its dates (the key's own and the root's set aside where the caller
//!   says so), each authority one by its constraints, each link signed
//!   under an algorithm the caller accepts (RSA over SHA-1 only where it
//!   says so), and a critical extension not
//!   understood refused, each certificate bearing only names the
//!   authorities above it may vouch for by their name constraints
//!   ([`x509::NameConstraints`]). A JWS that carries its key's certificates in
//!   `x5c` is checked by them ([`jws::Compact::verify_chained`]). A
//!   certificate is made there too, signed through [`Signer`] by its own
//!   key for the names and the addresses a server is reached by
//!   ([`x509::SelfSigned`]), for a party that pins it rather than trusting
//!   a root.
//!   A leaf is issued under an authority the caller holds
//!   ([`x509::Authority`]), refused where a name is outside its constraints,
//!   and an authority of one's own is made with the hosts and networks it may
//!   vouch for, every other excluded,
//!   and the length of path it allows ([`x509::SelfSignedAuthority`]).
//!   A certificate's own names are read each by its kind
//!   ([`x509::AlternativeName`]), and one not read refuses them all. A
//!   chain is held to its issuers' revocation lists where the caller hands
//!   them over ([`x509::RevocationList`]), and refused where none answers
//!   for a certificate of it.
//! - [`KeyError`] and [`CryptoError`], why a key cannot be read and why a
//!   port could not do what it was asked. A key error is a crypto error
//!   too, so that a key read and used in one step answers one error.
//! - [`encode_base64url`] and [`decode_base64url`], base64url without
//!   padding written and read in the one spelling an encoder writes, as a
//!   JWS and Web Authentication write bytes, so that no value is taken
//!   under two; beside them [`encode_base64`] and [`decode_base64`],
//!   standard base64 with its padding, held to the same one spelling;
//!   [`decode_base64url_into`] and [`decode_base64_into`], each read as
//!   strictly into the caller's buffer, with nothing allocated; and
//!   [`encode_hex`] and [`decode_hex`], hexadecimal written in lower case
//!   and read in either, its digits read in the same time whatever they
//!   are, and [`is_lower_hex`], whether a text is written in lower-case
//!   hexadecimal digits alone.
//! - [`Parts`], one SHA-256 of a named domain tag and a list of parts, each
//!   framed as its [`Framing`] says so that no two lists are the same
//!   bytes, and the [`Digest`] it gives, written as hex whole or half. A
//!   digest that is kept cannot change, so the framing is named by the
//!   caller: netstrings, or a length as eight bytes in either byte order;
//!   [`Parts::untagged`] keeps digests taken before a tag was named.
//!   [`Digest::of`] is the SHA-256 of bytes as they are, and [`Digesting`]
//!   of bytes that come a piece at a time.
//!   Beside it, [`bucket`], a subject's stable bucket in an experiment, and
//!   [`rollout`], whether a percentage rollout reaches a subject, each read
//!   from such a digest with no modulo bias.
//! - [`Hash`](enum@Hash), SHA-1 and the SHA-2 hashes by the names
//!   FIPS 180-4 gives them, and the digest of bytes by each: a format that
//!   names the hash of a digest of its own maps its names onto these. The
//!   hashes are what this crate computes itself rather than through a port:
//!   a hash has one answer, which every library gives, and a digest that is
//!   kept needs that answer and no host's choice.
//! - [`hmac`](fn@hmac), the HMAC of a message under a [`SharedKey`] over one of
//!   those hashes, computed in place for the caller that seals a record
//!   where no runtime runs, and [`hmac_holds`], whether a tag is that HMAC,
//!   compared in time that says nothing of where the two differ. An HMAC
//!   has one answer, as a hash has; [`Signer`] and [`Verifier`] carry it
//!   too, for the caller that signs with whatever key it is handed.
//! - [`password`], a password's hash as other programs write and read it:
//!   Argon2id in the PHC string format, bcrypt in its modular crypt form,
//!   and PBKDF2-SHA512 in Qt's, each read within bounds and written back
//!   byte for byte, and made and checked behind the `password` feature. A
//!   hash is made at no less than a floor of cost, OWASP's least, unless
//!   the caller asks for less by name, and a hash that is read is not held
//!   to it. A password's hash has one answer for its salt and its cost, as
//!   a hash has, so it is computed here too.
//!
//! Every reader is bounded: a key is read from at most [`MOST_KEY_BYTES`]
//! of DER or [`MOST_TEXT_BYTES`] of text,
//! an RSA modulus is at most [`MOST_RSA_BYTES`], and the DER reader never
//! recurses and never reads past the bytes it was handed.
//!
//! A key is made from a [`Secret`](lunarlight_secret::Secret) by one rule:
//!
//! - A constructor that keeps the bytes as they are handed over takes the
//!   secret by value, so that no second copy of the key is made:
//!   [`PrivateKey::from_pkcs8`] and [`SharedKey::new`].
//! - One that reads the bytes into a form of its own takes it by reference,
//!   so the secret is still the caller's to drop, which zeroes it: every
//!   other constructor, from [`PrivateKey::from_pem`] to
//!   [`AuthSecret::new`].

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod agreement;
mod algorithm;
mod base64url;
mod bucket;
mod cose;
pub mod der;
mod ecdsa;
mod ed25519;
mod encoding;
mod error;
// Written by the generator, and laid out as it lays a file out.
#[cfg(feature = "problem")]
#[rustfmt::skip]
mod explained;
mod hash;
mod jwk;
pub mod jws;
mod key;
mod mac;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod parts;
pub mod password;
pub mod pem;
mod pkcs8;
mod port;
mod private;
#[cfg(feature = "problem")]
mod problem;
mod public;
mod push;
mod sealed_box;
mod sealing_key;
#[cfg(test)]
mod tables;
#[cfg(test)]
mod testing;
pub mod vapid;
pub mod x509;

pub use agreement::{
    AGREED_LENGTH, AGREEMENT_PRIVATE_LENGTH, AGREEMENT_PUBLIC_LENGTH, AgreementPrivateKey,
    AgreementPublicKey,
};
pub use algorithm::{Algorithm, Curve, KeyKind};
pub use base64url::{decode_base64url, decode_base64url_into, encode_base64url};
pub use bucket::{bucket, rollout};
pub use cose::{COSE_KEY_LIMITS, CoseKey};
pub use ed25519::ed25519_weak;
pub use encoding::{
    decode_base64, decode_base64_into, decode_hex, encode_base64, encode_hex, is_lower_hex,
};
pub use error::{CryptoError, KeyError, Reason};
pub use hash::Hash;
pub use jwk::{Jwk, JwkSet, Limits};
pub use key::Key;
pub use mac::{hmac, hmac_holds};
pub use parts::{DIGEST_LENGTH, Digest, Digesting, Framing, Parts};
pub use pkcs8::{ED25519_PKCS8_PREFIX, Ed25519Pkcs8, P256_UNPAIRED_PKCS8_PREFIX};
pub use port::{
    BoxSealer, Cipher, DynBoxSealer, DynKeyAgreement, DynPushSealer, DynSealer, DynSigner,
    DynVerifier, KeyAgreement, NONCE_LENGTH, PushSealer, SEALED_SALT_LENGTH, Sealer, Sealing,
    Signer, TAG_LENGTH, Verifier,
};
pub use private::{ED25519_SEED_LENGTH, PrivateKey, SharedKey, SigningKey, VerifyingKey};
pub use public::{
    ED25519_LENGTH, FEWEST_RSA_BITS, ML_DSA_44_LENGTH, ML_DSA_65_LENGTH, ML_DSA_87_LENGTH,
    MOST_KEY_BYTES, MOST_RSA_BITS, MOST_RSA_BYTES, MOST_TEXT_BYTES, Material, PublicKey,
};
pub use push::{
    AUTH_LENGTH, AuthSecret, Coded, Coding, FEWEST_RECORD_BYTES, Framed, MOST_PUSH_BYTES,
    PUSH_RECORD_SIZE, RECORD_NONCE_LENGTH, RECORD_TAG_LENGTH, SALT_LENGTH, Subscription,
    record_nonce, record_text,
};
pub use sealed_box::{BOX_KEY_LENGTH, BOX_SEAL_BYTES, BoxPrivateKey, BoxPublicKey};
pub use sealing_key::{SEALING_KEY_LENGTH, SEALING_KEY_PURPOSE, SEALING_KEY_VERSION, SealingKey};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application says
/// why a key, a signature, a token, a certificate or a password's hash was
/// refused in its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
