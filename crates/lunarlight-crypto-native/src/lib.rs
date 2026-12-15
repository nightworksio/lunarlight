//! The ports of `lunarlight-crypto` carried out with ring or with
//! aws-lc-rs, for a native process.
//!
//! [`Ring`] and [`AwsLc`] sign, verify and seal as every implementation of
//! the ports does, byte for byte where the port writes out its bytes: the
//! same signature where an algorithm draws nothing, and the same sealed
//! value for the same nonce. Each is the library of its name, so a process
//! that has one of them already, beneath its TLS, signs with the same, and
//! one held to a validated module signs with AWS-LC's. Both build C and
//! assembly of their own, which no wasm32 target has a compiler for, so
//! this crate is for a native process alone; `lunarlight-crypto-rustcrypto`
//! is the implementation that builds everywhere.
//!
//! Every future either answers with is ready at once, so each port has a
//! plain method beside it, for the caller that is not asynchronous:
//! `signed`, `public_half`, `verified`, `sealed` and `opened`.
//!
//! Each draws a private key too: `drawn`, on a curve or of Ed25519, as
//! `lunarlight-crypto-rustcrypto` draws it from the bytes of the source,
//! and `AwsLc::drawn_rsa`, an RSA key of 2048, 3072, 4096 or 8192 bits
//! that AWS-LC draws from the system's source. ring draws no RSA key.
//!
//! # What it takes, and what it refuses
//!
//! - HMAC over SHA-256, SHA-384 and SHA-512, compared in time that says
//!   nothing of where two tags differ.
//! - RSA keys a [`PublicKey`](lunarlight_crypto::PublicKey) takes, of 2048
//!   to 8192 bits, with PKCS#1 v1.5 and PSS padding, PSS salted with as
//!   many bytes as the hash has. A key it does not take is
//!   [`CryptoError::Refused`](lunarlight_crypto::CryptoError::Refused)
//!   rather than a signature that does not hold. ring signs with a key of
//!   4096 bits at most, whose exponent is 65537 or more, and refuses a
//!   larger one or a smaller exponent where aws-lc-rs signs with it.
//! - ECDSA on P-256 over SHA-256 and on P-384 over SHA-384, `r` and `s` at
//!   the length of the curve, checked over the other curve's hash too.
//!   Neither library makes a signature over the other curve's hash, so
//!   that is made by `lunarlight-crypto-rustcrypto`, as RFC 6979 makes it.
//!   An EC private key is read with the public point RFC 5915 writes beside
//!   it, as every key this crate's readers write is: ring takes no key
//!   without it.
//! - Ed25519, checked strictly: a key or a signature's point of small
//!   order, and a point whose coordinate is not reduced, signed nothing,
//!   as libsodium and every other implementation of the port have it, and
//!   neither library refuses all of them by itself. A private key that
//!   carries a public key that is not its own is refused.
//! - RSA over SHA-1 and ML-DSA are checked and never made. ML-DSA is
//!   checked by `lunarlight-crypto-rustcrypto`, which neither library
//!   carries; RSA over SHA-1 only where a build turns on `sha1`.
//! - A value sealed with AES-256-GCM or ChaCha20-Poly1305, as the port
//!   writes it, its nonce drawn from the
//!   [`Random`](lunarlight_rand::Random) the implementation is made with.
//!
//! A signature that draws, ECDSA's nonce and PSS's salt, draws from the
//! library's own source, the system's: neither library takes a source from
//! outside, so a test checks such a signature by its key and does not
//! compare it. The libraries carry no sealed box, and no key agreement on
//! a key that is kept, so `BoxSealer`, `KeyAgreement` and `PushSealer` are
//! `lunarlight-crypto-rustcrypto`'s.
//!
//! # Features
//!
//! `ring` and `aws-lc`, each the library of its name and both on by
//! default, so a build takes the one it has. `sha1`, which checks RSA over
//! SHA-1, is off unless a build opts in: SHA-1's collisions are within
//! reach, and what still needs it is a TPM's attestation.

#![forbid(unsafe_code)]

#[cfg(feature = "aws-lc")]
mod on_aws_lc;
#[cfg(feature = "ring")]
mod on_ring;

#[cfg(feature = "aws-lc")]
pub use on_aws_lc::AwsLc;
#[cfg(feature = "ring")]
pub use on_ring::Ring;
