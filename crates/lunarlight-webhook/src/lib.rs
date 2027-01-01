//! Layer 2, engines: verifying that a webhook came from who it says.
//!
//! Every vendor signs its deliveries a little differently, and an integration
//! that carries its own verifier has its own mistakes to make: a comparison
//! that is not constant-time, a timestamp nobody checks, a replay nobody
//! notices. Here a vendor is a row in a catalogue, and one verifier reads the
//! row. A refusal says why, and never which byte was wrong.
//!
//! A delivery signed as Stripe signs one, verified, and the same headers
//! refused over another body:
//!
//! ```
//! use hmac::{Hmac, KeyInit, Mac};
//! use jiff::Timestamp;
//! use lunarlight_crypto_rustcrypto::RustCrypto;
//! use lunarlight_http::Headers;
//! use lunarlight_secret::Secret;
//! use lunarlight_testkit::vectors::hex;
//! use lunarlight_testkit::{StoppedClock, answered};
//! use lunarlight_webhook::{Key, Keys, ProofKind, Refused, vendors, verify};
//! use sha2::Sha256;
//!
//! const SIGNING: &str = "an invented signing secret";
//!
//! // What the vendor sent: a body, and a signature over its time and the body.
//! let body = br#"{"type":"invoice.paid"}"#;
//! let mac = <Hmac<Sha256> as KeyInit>::new_from_slice(SIGNING.as_bytes())?;
//! let signature = mac.chain_update(b"1800000000.").chain_update(body).finalize();
//! let signed = format!("t=1800000000,v1={}", hex(&signature.into_bytes()));
//! let headers = Headers::received([("Stripe-Signature", signed)]);
//!
//! // The keys that are active now, the host's verifier, and its clock.
//! let keys: Keys = [Key::new(Secret::new(SIGNING))].into_iter().collect();
//! let verifier = RustCrypto::verifying();
//! let clock = StoppedClock::at(Timestamp::from_second(1_800_000_060)?);
//!
//! let verified = answered(verify(&verifier, &vendors::STRIPE, &headers, body, &keys, &clock))??;
//! assert_eq!(verified.scheme(), "stripe");
//! assert_eq!(verified.proof(), ProofKind::Signed);
//!
//! let other = answered(verify(&verifier, &vendors::STRIPE, &headers, b"{}", &keys, &clock))?;
//! assert_eq!(other.unwrap_err(), Refused::WrongSignature);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! What is here:
//!
//! - [`verify`], with the rows of [`vendors`] or a [`Scheme`] made for a
//!   vendor that has none, and the [`Keys`] that are active now.
//!   [`verify_sent`] is for the vendors that sign the address as well.
//!   How far a signed time may be from now, and how many signatures a
//!   delivery may carry, are the caller's to narrow, with
//!   [`Scheme::tolerance`] within [`MOST_TOLERANCE`] and
//!   [`Scheme::most_signatures`] within [`MOST_SIGNATURES`].
//! - [`Verified`], which says what was proven. Some vendors sign nothing and
//!   send a token both sides know, and [`ProofKind`] tells the two apart.
//!   It names the body it was checked with, by its SHA-256, and the key
//!   that held, by its id: a reader holds it to the bytes it reads with
//!   [`Verified::vouches_for`], and to its own key with [`Verified::key`].
//! - [`Seen`], the port [`Verified::once`] refuses a replay through, and
//!   [`Verified::release`] forgets a delivery whose handling failed
//!   through, so that its sender's next attempt is accepted, with
//!   [`DynSeen`] for the caller that needs it as a trait object.
//! - [`openid`], for the vendors that send a signed token.
//!
//! - With the `id-token` feature, which is off by default,
//!   `openid::BotFramework`: the token Microsoft's Bot Framework sends with
//!   what a channel posts to a bot, held to the framework's rules, which
//!   are `lunarlight-openid`'s, with the keys endorsed for the channel, and
//!   `openid::BotFramework::endorsement`, which names the keys the set
//!   publishes for other channels alone too. A token another issuer
//!   issued, checked by `lunarlight-openid`, is taken once as a delivery is
//!   through the `Verified` it is made into. A receiver of vendors'
//!   deliveries never calls either, and leaves them out.
//! - With the `sign` feature, which is off by default, [`sign`]: the
//!   sending side, a delivery signed under a scheme as its vendor signs
//!   one, which [`verify`] accepts with the same key, and [`SharedOnly`],
//!   the signer to hand it where every key is a shared one.
//!
//! Nothing here fetches a key, carries the arithmetic of a signature or
//! asks the host for the time: the caller hands over all three.
//!
//! A check reads the time through the `Clock` port of `lunarlight-clock`
//! the caller hands over, once a signature holds, so a test or a queue
//! judges a delivery at the time it chooses.
//!
//! A signature is checked through the `Verifier` of `lunarlight-crypto` the
//! caller chose, and made through its `Signer`, so the host picks the
//! library that suits it.
//!
//! The pure-Rust one, `lunarlight-crypto-rustcrypto` with its `ecdsa`,
//! `ed25519` and `rsa` features, answers every scheme and every token here
//! at once:
//!
//! ```text
//! let verifier = RustCrypto::verifying().taking_rsa_from(openid::FEWEST_RSA_BITS);
//! let verified = verify(&verifier, &vendors::STRIPE, &headers, body, &keys, &SystemClock).await?;
//! ```
//!
//! HMAC-SHA1, which nothing new is signed with and the port does not name,
//! is checked here.
//!
//! The PHP extension and the TypeScript package answer the same cases,
//! in `vectors/webhook/`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod check;
mod delivery;
mod key;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
pub mod openid;
#[cfg(feature = "problem")]
mod problem;
mod refused;
mod scheme;
mod seen;
#[cfg(feature = "sign")]
mod sign;
#[cfg(test)]
mod tables;
mod unique;
pub mod vendors;
mod verified;

pub use check::{verify, verify_sent};
pub use delivery::Sent;
pub use key::{Key, Keys};
pub use refused::{Refused, Timing};
pub use scheme::{Encoding, Hash, MOST_SIGNATURES, MOST_TOLERANCE, STAMP_LABEL, Scheme};
pub use seen::{Boxed, DynSeen, Seen, SeenError};
#[cfg(feature = "sign")]
pub use sign::{Outgoing, SendingKey, SharedOnly, SignedHeaders, Unsigned, sign};
pub use verified::{ProofKind, Verified};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// a refused delivery into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
