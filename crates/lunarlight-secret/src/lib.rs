//! Layer 0, base: secret values and the port they are read through.
//!
//! A token that reaches a log is a token that has to be rotated, and it gets
//! there through a derived `Debug` nobody thought about. So a credential is
//! held in a type whose `Debug`, `Display` and `Serialize` write a marker
//! instead of the value, whose memory is zeroed when it is dropped, and
//! whose value leaves only through an explicit `expose`.
//!
//! Every other component that carries a credential carries it in one of
//! these types, which is why this crate is in the lowest layer. It names
//! the components that read a host's name and an address, which name none
//! themselves, the one that writes its port, and the one that withholds.
//!
//! A secret shows its name wherever it is printed, and its value only to
//! a caller that asks for it by name:
//!
//! ```
//! use lunarlight_secret::{EnvSecrets, Secret, Secrets};
//! use lunarlight_testkit::answered;
//!
//! let token: Secret<String> = Secret::named("API_TOKEN", "not-a-real-token");
//! assert_eq!(format!("{token:?}"), "[REDACTED:API_TOKEN]");
//! assert_eq!(format!("sent with {token}"), "sent with [REDACTED:API_TOKEN]");
//! assert_eq!(serde_json::to_string(&token)?, r#""[REDACTED:API_TOKEN]""#);
//! assert_eq!(token.expose(), "not-a-real-token");
//!
//! // A component asks the port for a secret by its name.
//! let vars = [("API_TOKEN".to_owned(), "from-the-environment".to_owned())];
//! let secrets = EnvSecrets::from_vars(vars);
//! let read = answered(secrets.get("API_TOKEN"))??;
//! assert_eq!(read.name(), Some("API_TOKEN"));
//! assert_eq!(read.expose(), "from-the-environment");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! A secret says where it may go. The code that reads a key binds it to
//! the hosts of the service it is for, and a request that would take it
//! anywhere else is refused, so a configuration that keeps the key's name
//! and writes another URL sends the key nowhere:
//!
//! ```
//! use lunarlight_secret::{MisdirectedKind, Secret};
//!
//! let key: Secret<String> = Secret::named("API_KEY", "not-a-real-key");
//! let key = key.only_to(["api.example"])?;
//! assert_eq!(key.misdirected(Some("api.example"), true), None);
//! let refused = key.misdirected(Some("api.evil.example"), true).expect("another host");
//! assert_eq!(refused.reason(), MisdirectedKind::Unlisted);
//! assert_eq!(
//!     refused.to_string(),
//!     "a secret bound to hosts goes to no other, and api.evil.example is not one of them, \
//!      in the secret API_KEY"
//! );
//! # Ok::<(), lunarlight_secret::BoundError>(())
//! ```
//!
//! What is here:
//!
//! - [`Secret`], one value, and [`SecretText`], a text with secrets in it,
//!   such as a URL or a header value. [`REDACTED`] is what either shows in
//!   place of a value, [`redaction`] what a secret of a name shows, and
//!   [`REDACTED_PREFIX`] what each opens with, so a redactor elsewhere
//!   writes and finds them without spelling the marker out.
//!   [`without_secrets`] takes known secrets out of a text that was never
//!   held in pieces. A secret issued for a time, such as a token minted
//!   for an hour, carries when it expires, which is no secret: the caller
//!   asks [`Secret::expired_at`] at the instant its clock tells, and the
//!   crate reads no time of its own.
//!   [`Secret::stand_in`] holds the place of a secret in a request that is
//!   written and never sent, a dry run's, with a value, [`STAND_IN`], that
//!   every rule a credential is held to takes and that is no credential.
//!   [`Secret::matches`] tells whether what a request presented is the
//!   value, and [`same`] whether any two values are, in time that tells
//!   neither where they differ nor how long the held one is.
//! - [`Bound`], the only hosts a secret may be sent to, each a [`Host`]
//!   read by the one strict grammar every list of hosts is held to: a host
//!   name as DNS writes it or an address, matched exactly, with no
//!   wildcard, whatever the port, and over `https` unless the binding
//!   takes plain `http`. [`Secret::only_to`] binds a secret where it is
//!   read and refuses an entry that is no host with a [`BoundError`];
//!   [`Secret::derived`] makes a value from a secret that keeps its name
//!   and its binding; and [`Secret::misdirected`] says why a secret may
//!   not go to a host, as a [`Misdirected`] that names the secret and the
//!   host and never the value. A request keeps a bound secret written
//!   into its bytes as a [`Carried`], its name and its hosts alone. The
//!   binding holds for every type that carries the secret, and ends where
//!   a value is exposed by hand.
//! - [`Secrets`], the port a component asks for a secret by name, with
//!   [`DynSecrets`] for the caller that needs it as a trait object, and
//!   [`SecretError`] for why a secret could not be read.
//! - [`EnvSecrets`], the port over a process's environment and the files it
//!   names. It is the one part of this crate that reads anything it is not
//!   handed, and `environment.rs` says what, and what that means on wasm32.
//! - [`withheld`], which takes credentials out of text that was never held
//!   in one of these types: a service's own words, quoted in an error.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod bound;
mod environment;
mod error;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod port;
mod secret;
mod text;

#[cfg(test)]
mod leak;
#[cfg(test)]
mod tables;
#[cfg(test)]
mod testing;

pub use bound::{Bound, BoundError, Carried, Host, HostFault, Misdirected, MisdirectedKind};
pub use environment::EnvSecrets;
pub use error::SecretError;
pub use lunarlight_port::Boxed;
/// The rules that take credentials out of text that was never held in one
/// of this crate's types, a component of its own that stands below it.
pub use lunarlight_withheld as withheld;
pub use port::{DynSecrets, Secrets};
pub use secret::{REDACTED, REDACTED_PREFIX, STAND_IN, Secret, redaction, same};
pub use text::{SecretText, Segment, without_secrets};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// why a secret was not read into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
