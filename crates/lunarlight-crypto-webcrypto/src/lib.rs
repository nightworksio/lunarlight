//! The ports of `lunarlight-crypto` carried out with the host's WebCrypto,
//! `crypto.subtle`, for a JavaScript host such as a Cloudflare Worker.
//!
//! [`WebCrypto`] signs, verifies, seals, agrees secrets and seals push
//! messages as every implementation of the ports does, byte for byte where
//! the port writes out its bytes: the same signature where an algorithm
//! draws nothing, and the same sealed value for the same nonce. The work is
//! the host's, done in its own native code, so a Worker carries no AES, no
//! RSA and no ECDSA of its own, and its module stays small: what it does
//! carry, in Rust, is what WebCrypto lacks, which the section below names.
//! It exists on `wasm32-unknown-unknown`, beside the JavaScript host whose
//! WebCrypto it calls: anywhere else this crate is empty, and
//! `lunarlight-crypto-native` or `lunarlight-crypto-rustcrypto` carries the
//! ports there.
//!
//! WebCrypto answers with promises, so every port's future waits on the
//! host. A Worker runs on one thread, and a promise is a JavaScript value
//! that cannot leave it, so each future is wrapped as `Send`, as each of
//! the Workers adapters wraps its own: it is polled on the thread it was
//! made on, which in a Worker is the only one.
//!
//! # What it takes, and what it refuses
//!
//! - HMAC over SHA-256, SHA-384 and SHA-512, checked by WebCrypto in time
//!   that says nothing of where two tags differ.
//! - RSA keys a [`PublicKey`](lunarlight_crypto::PublicKey) takes, of 2048
//!   to 8192 bits, with PKCS#1 v1.5 and PSS padding, PSS salted with as
//!   many bytes as the hash has. A key it does not take is
//!   [`CryptoError::Refused`](lunarlight_crypto::CryptoError::Refused)
//!   rather than a signature that does not hold.
//! - ECDSA on P-256 and P-384, each over SHA-256 or SHA-384, `r` and `s` at
//!   the length of the curve, as WebCrypto writes them. A point that is not
//!   on its curve signed nothing.
//! - Ed25519 where the host has it, as workerd does, checked strictly: a
//!   key or a signature's point of small order, a point whose coordinate is
//!   not reduced, and a signature whose scalar is not below the group's
//!   order, signed nothing, as every implementation of the port has it,
//!   whatever WebCrypto would refuse by itself.
//!   A host that does not carry Ed25519 answers it as
//!   [`CryptoError::Unsupported`](lunarlight_crypto::CryptoError::Unsupported),
//!   and the public half of an Ed25519 key as
//!   [`CryptoError::UnsupportedKey`](lunarlight_crypto::CryptoError::UnsupportedKey).
//! - A private key is imported from the PKCS#8 it is held as, so that no
//!   script can export it. One that carries its public key, as every RSA
//!   key does, signs only what that key checks, so one that carries a
//!   public key that is not its own, or a host that signs wrong, signs
//!   nothing and is refused. An Ed25519 key is imported from its seed
//!   alone, written into the one PKCS#8 every host takes.
//! - A private key's public half is the public key it carries, once a
//!   signature it makes holds by it. Of a key that carries none, an
//!   elliptic curve key without its point or an Ed25519 key of PKCS#8's
//!   first version, it is read from the JWK WebCrypto exports the key as,
//!   which is the one way WebCrypto gives it out: that JWK holds the
//!   private value as a JavaScript string, which nothing zeroes, so such a
//!   key is best written with its public key in it.
//! - A value sealed with AES-256-GCM under the key HKDF-SHA256 derives, both
//!   WebCrypto's, as the port writes it, its nonce drawn from the
//!   [`Random`](lunarlight_rand::Random) the implementation is made with.
//! - A secret agreed on P-256 by ECDH, and a push message and a coded body
//!   sealed in RFC 8188's `aes128gcm` as RFC 8291 has them, each with
//!   WebCrypto's ECDH, HKDF and AES-128-GCM. A public point is checked
//!   before it is used, and a private scalar that is zero or not below the
//!   curve's order is refused before WebCrypto is asked. The public point
//!   of a private scalar is worked out in Rust, below.
//!
//! A signature that draws, ECDSA's nonce and PSS's salt, draws from the
//! host's own source, which WebCrypto takes from nowhere else, so a test
//! checks such a signature by its key and does not compare it.
//!
//! # What WebCrypto lacks
//!
//! - ChaCha20-Poly1305. The [`Sealer`](lunarlight_crypto::Sealer) port is
//!   carried out with both of its ciphers by every implementation, so a
//!   value sealed with it is sealed and opened by
//!   `lunarlight-crypto-rustcrypto`, in Rust, with the same source of
//!   random bytes. Its `chacha20-poly1305` feature carries that cipher and
//!   HKDF-SHA256 and leaves its AES out.
//! - The public point of a private scalar on P-256, which WebCrypto gives
//!   out only by exporting the private key as a JWK, a JavaScript string
//!   nothing zeroes: `lunarlight-crypto-rustcrypto` works it out with
//!   P-256's arithmetic (its `ecdh` feature), and zeroes the scalar once it
//!   has.
//! - ML-DSA, which a Worker's WebCrypto does not check: its signatures are
//!   checked by `lunarlight-crypto-rustcrypto` too, and made by none.
//! - RSA over SHA-1 is checked, where a build turns on `sha1`, and never
//!   made. Without it, it is
//!   [`CryptoError::Unsupported`](lunarlight_crypto::CryptoError::Unsupported).
//! - The sealed box, whose `XSalsa20`, Poly1305 and `BLAKE2b` WebCrypto does not
//!   have. [`WebCrypto`] does not carry out
//!   [`BoxSealer`](lunarlight_crypto::BoxSealer) at all, so asking it to is
//!   refused when the program is built; `lunarlight-crypto-rustcrypto`
//!   carries it out in a Worker.
//! - A digest is no port: `lunarlight-crypto`'s `Hash` computes it, the one
//!   answer every library gives.
//!
//! A host without WebCrypto at all signs and checks nothing, answering
//! [`CryptoError::Unsupported`](lunarlight_crypto::CryptoError::Unsupported),
//! gives no key's public half, answering
//! [`CryptoError::UnsupportedKey`](lunarlight_crypto::CryptoError::UnsupportedKey),
//! and seals nothing, answering
//! [`CryptoError::Unsealable`](lunarlight_crypto::CryptoError::Unsealable).
//!
//! # Features
//!
//! `sha1`, which checks RSA over SHA-1, is off unless a build opts in:
//! SHA-1's collisions are within reach, and what still needs it is a TPM's
//! attestation.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod agreement;
// Checked on every target by its tests.
#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
mod ed25519;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod push;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod sealing;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod signing;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod subtle;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod webcrypto;

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use webcrypto::WebCrypto;
