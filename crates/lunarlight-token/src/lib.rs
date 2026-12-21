//! Layer 2, engines: short signed tokens for a purpose, with an expiry,
//! for a magic link, an invite or a consent value, and tokens kept only as
//! the SHA-256 of themselves.
//!
//! A link that signs someone in, or lets them join, carries a token in its
//! address. The token says what it is for and until when, under a key the
//! application holds, so nothing has to be looked up to refuse a forged or
//! a stale one, and a token made for one purpose never opens another.
//!
//! ```
//! use std::time::Duration;
//!
//! use jiff::Timestamp;
//! use lunarlight_crypto::SharedKey;
//! use lunarlight_crypto_rustcrypto::RustCrypto;
//! use lunarlight_secret::Secret;
//! use lunarlight_testkit::{FakeClock, FakeRandom};
//! use lunarlight_token::{Expect, Keys, Mint, Signing};
//!
//! # lunarlight_testkit::answered(async {
//! // The host's signer and verifier, its random bytes and its clock.
//! let crypto = RustCrypto::new(FakeRandom::seeded(1));
//! let random = FakeRandom::seeded(2);
//! let clock = FakeClock::at(Timestamp::from_second(1_800_000_000)?);
//!
//! let key = SharedKey::new(Secret::named("TOKEN_KEY", vec![7; 32]))?;
//! let signing = Signing::hmac("2026-12", key.clone())?;
//! let keys = Keys::new().hmac("2026-12", key)?;
//!
//! let invite = Mint::new("invite", Duration::from_hours(24)).subject("project-7");
//! let minted = signing.mint(&crypto, &random, &clock, &invite).await?;
//! // The link carries the token; the issuer keeps its hash, never the token.
//! let link = format!("https://example.test/join?token={}", minted.token().expose());
//! let kept = minted.hash().to_string();
//! assert!(kept.starts_with("sha256:"));
//!
//! let presented = link.split_once("token=").map_or("", |(_, token)| token);
//! let claims = keys.read(&crypto, &clock, presented, &Expect::new("invite")).await?;
//! assert_eq!(claims.subject(), Some("project-7"));
//! assert_eq!(claims.hash().to_string(), kept);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! # }).unwrap().unwrap();
//! ```
//!
//! What is here:
//!
//! - [`Signing`], the one key new tokens are signed with, under its id:
//!   HMAC-SHA-256 under a [`SharedKey`](lunarlight_crypto::SharedKey) by
//!   default, or Ed25519 by a [`PrivateKey`](lunarlight_crypto::PrivateKey).
//!   [`Signing::mint`] makes a [`Minted`] token for a [`Mint`]: a purpose,
//!   how long it lasts and a small subject, through `crypto`'s
//!   [`Signer`](lunarlight_crypto::Signer), with its nonce drawn from
//!   `rand`'s [`Random`](lunarlight_rand::Random) and its time read from
//!   `clock`'s [`Clock`](lunarlight_clock::Clock).
//! - [`Keys`], every key a token is read under, each by its id, so a key is
//!   rotated by signing with a new one while the old still reads what it
//!   signed. [`Keys::read`] checks a presented token against an [`Expect`]
//!   through `crypto`'s [`Verifier`](lunarlight_crypto::Verifier), and
//!   answers its [`Claims`].
//! - [`Spend`], what a token that is used once needs of the caller's store:
//!   the key it is written under, which is its [`Hash`](struct@Hash), and how long it is
//!   kept. [`Claims::once`] takes whether that write was the first.
//! - [`Hash`](struct@Hash), a token kept as `sha256:` and the 64 lowercase hex digits of
//!   its SHA-256, compared with a presented token in constant time, and
//!   [`Token`], the token itself, which never prints. [`Token::random`]
//!   makes one from random bytes alone, for a token that carries nothing
//!   and is only ever looked up by its hash.
//! - [`Codes`], one-time codes of [`DIGITS`] digits under a shared key:
//!   [`Codes::mint`] draws a [`Code`] for a purpose and a subject, and
//!   answers the [`KeptCode`] the application keeps in its place, the
//!   HMAC of the three, which [`Codes::holds`] checks a presented code
//!   against in constant time.
//! - [`Totp`], TOTP (RFC 6238): a secret shared with an authenticator app,
//!   drawn as [`TOTP_SECRET_BYTES`] bytes and shown as base32, whose
//!   [`Totp::check`] answers the step a code of [`TOTP_DIGITS`] digits
//!   holds at, so the caller takes each code once.
//! - [`Error`], whose [`Kind`] tells a malformed token, one of a version
//!   not read here, one under a key not held, a signature that does not
//!   hold, the wrong purpose, a token not valid yet, an expired one and one
//!   used before apart, and the caller's own mistakes from those.
//!
//! # The token
//!
//! A token is eight parts of URL-safe ASCII joined by `.`, so it is written
//! into an address as it is, and its claims can be read by eye:
//!
//! ```text
//! llt1.<key id>.<purpose>.<issued>.<expires>.<nonce>.<subject>.<signature>
//! ```
//!
//! - `llt1` is the version: [`VERSION_PREFIX`] and the version's digits. A
//!   first part of `llt` and digits other than `1` is a token of another
//!   version, [`Kind::UnknownVersion`], told apart from one that is not a
//!   token at all, so a reader that meets a later format says so.
//! - `llt` is there for a secret scanner. No word starts with it, so a
//!   pattern for a token finds one in a log, a commit or a paste and
//!   nothing else, and `lunarlight-redact` withholds one by that pattern.
//!   It is joined to the key id by a `.`, as every part is, and not by the
//!   `_` other credentials take: a key id may start with `_`, and no part
//!   holds a `.`, so where the version ends is plain to a reader and a
//!   pattern alike.
//! - The key id names the key the token is signed under, and the purpose
//!   what it is for. Each is 1 to [`MOST_NAME_BYTES`] of the ASCII letters,
//!   digits, `-` and `_`.
//! - `issued` and `expires` are whole seconds since 1970 in decimal, with
//!   no sign and no leading zero, at most [`MOST_SECOND`]. A token expires
//!   after it is issued, and at most [`MOST_LIFE`] after: no issuer here
//!   writes a longer one, so a reader refuses it.
//! - The nonce is [`NONCE_BYTES`] random bytes. No two tokens are alike,
//!   and the hash a store keeps of one is of a text nobody can guess.
//! - The subject is empty, or 1 to [`MOST_SUBJECT_BYTES`] bytes of UTF-8
//!   the caller chose, such as the id of an invite: small, because it
//!   travels in an address, and not a secret, because it can be read from
//!   the token.
//! - The signature is the HMAC-SHA-256 ([`HMAC_BYTES`] bytes) or the
//!   Ed25519 signature ([`ED25519_BYTES`] bytes) of [`LABEL`] and the token
//!   up to its last `.`. The label keeps a signature made with the same key
//!   for another protocol from passing for a token's. The algorithm is the
//!   key's: a token names none, so it cannot ask to be checked a weaker
//!   way.
//!
//! The nonce, the subject and the signature are base64url without padding,
//! and each is written one way only, with the bits past its last byte
//! zero, so a token has one spelling and one hash. A token is at most
//! [`MOST_TOKEN_BYTES`] long.
//!
//! # Reading a token
//!
//! A token is checked in this order, and refused at the first check it
//! fails:
//!
//! 1. its form, as above: [`Kind::Malformed`] or [`Kind::UnknownVersion`];
//! 2. its key id among the keys: [`Kind::UnknownKey`];
//! 3. its signature, by that key: [`Kind::BadSignature`];
//! 4. its purpose, which is the one expected: [`Kind::WrongPurpose`];
//! 5. its time, against the clock with the leeway [`Expect`] states, by
//!    default [`LEEWAY`]: [`Kind::NotYetValid`] where it is issued later
//!    than now and the leeway, and [`Kind::Expired`] from its expiry and
//!    the leeway on;
//! 6. and, where it is used once, the caller's store: [`Kind::AlreadyUsed`].
//!
//! Nothing a token claims is believed before its signature holds, so a
//! forged one is told only that its form, its version, its key id or its
//! signature is wrong, each of which its maker can see for themselves. A
//! purpose, a time or an earlier use is said only of a token the
//! application signed.
//!
//! # Used once
//!
//! A token spent once, such as a magic link, is written to the caller's
//! store under its [`Spend`]'s key with a write that succeeds only where
//! nothing is there yet, such as the `Kv` port's `set_if` expecting none.
//!
//! That is one compare-and-set: a read and then a write would let two
//! claims that arrive together both find nothing and both succeed.
//!
//! The record is kept until [`Spend::until`], the token's expiry and the
//! leeway, after which the token is refused as expired whatever the store
//! holds. Nothing here reads or writes the store.
//!
//! # Kept as a hash
//!
//! An issuer that has to find or revoke a token, such as an invite, keeps
//! its [`Hash`](struct@Hash) and never the token, so a copy of the store opens nothing.
//! A token read later is found by [`Claims::hash`], the same value.
//!
//! # One-time codes
//!
//! A code is a few digits a person types from a mail, beside the link
//! that carries a token: [`DIGITS`] of them unless the caller asks for
//! [`FEWEST_DIGITS`] to [`MOST_DIGITS`].
//!
//! Each is drawn from [`DRAWN_BYTES`] random bytes read as a big-endian
//! number, as its remainder by ten to the power of the digits, with its
//! leading zeros; a draw in the last, shorter run of the remainders is
//! put back, so every code is as likely as any other.
//!
//! The application keeps its [`KeptCode`], never the code: the
//! HMAC-SHA-256 under the codes' key of [`CODE_LABEL`], the purpose, a line
//! feed, the code, a line feed and the subject, written [`KEPT_PREFIX`] and
//! 64 lowercase hex digits. A code is short, so a plain hash of it would be
//! undone by trying every code; under the key, a copy of the store opens
//! nothing, and a code kept for one person or purpose holds for no other.
//!
//! A presented code is checked in constant time, and one that is not as
//! many digits as the codes have holds nothing.
//!
//! A code carries no time and no count. What is kept of it lives in the
//! caller's store, which decides how long it holds and how often it is
//! tried, so the caller:
//!
//! - keeps the kept code a few minutes, under a time-to-live, and finds
//!   none once it is past;
//! - takes the kept code out at its first hold, with one compare-and-delete,
//!   so a code holds once;
//! - counts the tries per purpose and subject, across every code minted for
//!   them, and ends the code after a few: a new code does not start the
//!   count again, so a guesser is not given a fresh million each time.
//!
//! A token carries its expiry because nothing is looked up to read it. A
//! code is only ever checked against a record the caller looked up, which
//! holds its use and its tries as well, so its time is kept there too: a
//! time bound into the tag would leave the use and the count to the store
//! all the same, and add a clock to a check that needs none.
//!
//! # TOTP
//!
//! A TOTP code (RFC 6238) is the HMAC-SHA-1, under a secret shared with an
//! authenticator app, of the number of [`TOTP_STEP`]-second steps since
//! 1970 as eight big-endian bytes, truncated as RFC 4226 says.
//!
//! The low four bits of the tag's last byte say where four of its bytes are
//! read, the top bit of those is dropped, and the code is the number's
//! remainder by ten to the power of the digits, with its leading zeros. A
//! code is [`TOTP_DIGITS`] digits, or up to [`TOTP_MOST_DIGITS`] where the
//! caller asks.
//!
//! The secret is [`TOTP_FEWEST_SECRET_BYTES`] to [`TOTP_MOST_SECRET_BYTES`]
//! bytes, read and written in base32 (RFC 4648): written in capitals with
//! no padding, read in either case, with spaces anywhere and `=` only at
//! the end, and with no bits set past its last byte, so a secret has one
//! spelling.
//!
//! [`Totp::check`] holds a code of the step now or of [`TOTP_WINDOW`] step
//! either side, and answers the latest step it holds at. The caller keeps
//! that step and hands it back as `after`: a code at or before it holds
//! nothing, so each code is taken once.
//!
//! A step, worked out at or taken, is at most [`TOTP_MOST_STEP`], 2^53 − 1,
//! so every language holds it exactly; one past it is refused, never read
//! as another. Like a one-time code, it carries no count: the caller counts
//! the wrong tries and stops taking codes after a few.
//!
//! With the `problem` feature, which is off by default, an [`Error`]
//! explains itself as a `lunarlight_problem::Problem`.
//!
//! The answers are shared with any other implementation in
//! `vectors/token/`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod code;
mod error;
mod format;
mod hash;
mod keys;
mod mint;
#[cfg(feature = "problem")]
mod problem;
mod read;
#[cfg(test)]
mod tables;
#[cfg(test)]
mod testing;
mod token;
mod totp;

pub use code::{
    CODE_LABEL, Code, Codes, DIGITS, DRAWN_BYTES, FEWEST_DIGITS, KEPT_PREFIX, KeptCode,
    MOST_DIGITS, MOST_DRAWS, MintedCode,
};
pub use error::{Error, Kind};
pub use format::{
    ED25519_BYTES, HMAC_BYTES, LABEL, MOST_LIFE, MOST_NAME_BYTES, MOST_SECOND, MOST_SUBJECT_BYTES,
    MOST_TOKEN_BYTES, NONCE_BYTES, VERSION, VERSION_PREFIX,
};
pub use hash::{HASH_PREFIX, Hash};
pub use keys::{FEWEST_KEY_BYTES, Keys, Signing};
pub use mint::{Mint, Minted};
pub use read::{Claims, Expect, LEEWAY, Spend};
pub use token::{RANDOM_BYTES, Token};
pub use totp::{
    TOTP_DIGITS, TOTP_FEWEST_SECRET_BYTES, TOTP_MOST_DIGITS, TOTP_MOST_SECRET_BYTES,
    TOTP_MOST_STEP, TOTP_SECRET_BYTES, TOTP_STEP, TOTP_WINDOW, Totp,
};
