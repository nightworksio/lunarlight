//! Layer 2, engines: a cookie session's core, with no store and no cookie:
//! its opaque id and the hash it is kept under, its idle and absolute
//! limits, and the check that a request carrying it came from the
//! application's own pages.
//!
//! A session in a cookie is held by the browser as an id and by the
//! application as a record under that id's hash. What decides whether a
//! request is let in is all here, so every language and every framework
//! that keeps a session answers alike; where the record is kept, and how
//! the cookie is written, are the caller's.
//!
//! ```
//! use std::time::Duration;
//!
//! use lunarlight_session::{Carried, CrossSite, Limits, SessionId, SessionKey, Standing};
//! use lunarlight_testkit::FakeRandom;
//!
//! // At sign-in: a new id for the cookie, and the key the store keeps it by.
//! // An application draws it from `SystemRandom`, and this from a fake.
//! let id = SessionId::draw(&FakeRandom::seeded(1))?;
//! let key = id.key();
//! assert!(key.to_string().starts_with("sha256:"));
//!
//! // On each request: the cookie's id is looked up by its key alone.
//! assert_eq!(SessionKey::of(id.expose()), key);
//! let limits = Limits::new().idle(Duration::from_hours(1));
//! let (signed_in, now) = (1_800_000_000, 1_800_000_120);
//! assert_eq!(limits.standing(signed_in, signed_in, now), Standing::Touch);
//!
//! // And before anything is changed: the browser says where it was sent from.
//! let site = CrossSite::new(["https://notes.example"])?;
//! let refused = site.check("POST", Carried::One("cross-site"), Carried::One("https://evil.example"), None);
//! assert_eq!(refused.unwrap_err().kind(), "cross_origin");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! What is here:
//!
//! - [`SessionId`], an opaque id of [`ID_BYTES`] random bytes in
//!   base64url, drawn through `rand`'s [`Random`](lunarlight_rand::Random)
//!   at every sign-in and every change of the session's rights, which never
//!   prints; and [`SessionKey`], the SHA-256 of an id, written
//!   [`KEY_PREFIX`] and 64 lowercase hex digits, which the store keeps the
//!   session under.
//! - [`Limits`], how long a session is kept unused ([`IDLE`] unless the
//!   caller says) and at all ([`ABSOLUTE`]), and [`Limits::standing`],
//!   whether a session signed in to and last used at given times is
//!   [`Standing::Live`], to be written as used again
//!   ([`Standing::Touch`], at most every [`TOUCH`]), [`Standing::Idle`] or
//!   [`Standing::Expired`].
//! - [`CrossSite`], the check that a request which changes something was
//!   sent by the application's own pages: [`CrossSite::sent`] reads the
//!   browser's `Sec-Fetch-Site` and `Origin`, each as [`Carried`], and
//!   [`CrossSite::check`] holds a request that says neither to its
//!   session's [`FormToken`], drawn as an id is and apart from it, which
//!   [`FormToken::form`] pairs with what the request carried back as a
//!   [`Form`].
//! - [`Error`], whose [`Kind`] tells a request sent by another site and
//!   one without its form token from the caller's own mistakes.
//!
//! # The id and its key
//!
//! The cookie holds the id and nothing else, so there is nothing in it to
//! read or to forge, and a session is ended by removing its record, which
//! a signed cookie cannot be. The store keeps the record under the id's
//! SHA-256, so a copy of the store names no session a browser could
//! present.
//!
//! An id is drawn anew at every sign-in, and the one the browser carried
//! before is ended, so an id somebody planted in the browser before the
//! person signed in, or one copied from it, is not the one they are signed
//! in under; it is drawn anew too where a session's rights change.
//!
//! Nothing presented is ever taken as an id: [`SessionKey::of`] hashes
//! whatever a cookie carries, and one the store does not hold is refused,
//! never begun.
//!
//! # Its limits
//!
//! Each time is counted in whole seconds since the Unix epoch, as the
//! store keeps it. A session is [`Standing::Expired`] from its sign-in and
//! its absolute lifetime on, which is asked first, so a session used all
//! along still ends, and [`Standing::Idle`] from its last use and its idle
//! time on.
//!
//! A live one is [`Standing::Touch`] where its last use was written
//! [`TOUCH`] ago or more, or half its idle time where that is less, so its
//! use is written about once a minute and not on every request.
//! [`Limits::left`] says how long its cookie is kept.
//!
//! # The cross-site check
//!
//! A request of a safe method changes nothing and is let through. Of any
//! other, a `Sec-Fetch-Site` of `same-origin` or `none` is the
//! application's own; then an `Origin` is its own where it is one of the
//! application's origins, and another site's where it is not, `null`
//! among them; a `Sec-Fetch-Site` with no `Origin` is another site's.
//!
//! A request that says neither is let through where it carries no
//! session, and else where it carries back its session's form token,
//! compared in constant time; an empty form token is none, and is
//! carried back by no request.
//!
//! A header sent twice, or whose value is not visible ASCII, is none
//! a browser sent.
//!
//! With the `problem` feature, which is off by default, an [`Error`]
//! explains itself as a `lunarlight_problem::Problem`.
//!
//! The answers are shared with any other implementation in
//! `vectors/session/`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod error;
mod id;
mod limits;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
#[cfg(feature = "problem")]
mod problem;
mod site;
#[cfg(test)]
mod tables;

pub use error::{Error, Kind};
pub use id::{FormToken, ID_BYTES, KEY_PREFIX, SessionId, SessionKey};
pub use limits::{ABSOLUTE, IDLE, Limits, Standing, TOUCH};
pub use site::{Carried, CrossSite, Form, SAFE_METHODS, Sent};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// a refused request into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];

/// Every kind, in the order it is declared: the refusals of a request
/// first.
#[cfg(test)]
pub(crate) const KINDS: [Kind; 5] = [
    Kind::CrossOrigin,
    Kind::FormToken,
    Kind::BadKey,
    Kind::BadOrigin,
    Kind::Unrandom,
];
