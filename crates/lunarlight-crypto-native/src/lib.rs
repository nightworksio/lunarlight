//! The ports of `lunarlight-crypto` carried out with ring or with
//! aws-lc-rs, for a native process.
//!
//! [`Ring`] and [`AwsLc`] sign, verify and seal as every implementation of
//! the ports does, byte for byte where the port writes out its bytes: the
//! same signature where an algorithm draws nothing, and the same sealed
//! value for the same salt and nonce.
//!
//! Each is the library of its name, so a process that has one of them
//! already, beneath its TLS, signs with the same, and one held to a
//! validated module signs with AWS-LC's. Both build C of their own.
//!
//! ring's builds for `wasm32-wasip1` and `wasm32-wasip2` too, and draws from
//! WASI's source there, so `Ring` serves a WASI component as it serves a
//! native process. AWS-LC builds for no wasm32 target, and on
//! `wasm32-unknown-unknown` `lunarlight-crypto-rustcrypto`, the
//! implementation that builds everywhere, is the one.
//!
//! Every future either answers with is ready at once, so each port has a
//! plain method beside it, for the caller that is not asynchronous:
//! `signed`, `public_half`, `verified`, `sealed`, `opened` and
//! `opened_earlier`.
//!
//! Either, made with a source of random bytes, is that source too: it is
//! a [`Random`](lunarlight_rand::Random) whose every draw is the
//! source's, so a caller that signs and draws beside it, an identifier or
//! a key, hands one value to both.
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
//!   writes it, its salt and its nonce drawn from the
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
//!
//! On a wasm32 target `aws-lc` takes nothing and the crate carries no
//! `AwsLc`, and `ring` carries `Ring` on WASI alone, so a build with the
//! default features is one on every target.
//!
//! ring's C is compiled for WASI by a clang that has the WebAssembly target,
//! as LLVM's has and Apple's has not, and archived by the `llvm-ar` beside
//! it: cargo is told them with `CC_wasm32_wasip2` and `AR_wasm32_wasip2`,
//! or the same for `wasm32_wasip1`, where the clang on the path is not that
//! one.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

#[cfg(all(feature = "aws-lc", not(target_family = "wasm")))]
mod on_aws_lc;
#[cfg(all(feature = "ring", any(not(target_family = "wasm"), target_os = "wasi")))]
mod on_ring;

#[cfg(all(feature = "aws-lc", not(target_family = "wasm")))]
pub use on_aws_lc::AwsLc;
#[cfg(all(feature = "ring", any(not(target_family = "wasm"), target_os = "wasi")))]
pub use on_ring::Ring;
