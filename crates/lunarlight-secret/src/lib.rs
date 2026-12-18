//! Layer 0, base: secret values and the port they are read through.
//!
//! A token that reaches a log is a token that has to be rotated, and it gets
//! there through a derived `Debug` nobody thought about. So a credential is
//! held in a type whose `Debug`, `Display` and `Serialize` write a marker
//! instead of the value, whose memory is zeroed when it is dropped, and
//! whose value leaves only through an explicit `expose`.
//!
//! Every other component that carries a credential carries it in one of
//! these types, which is why this crate is in the lowest layer and depends
//! on no other component.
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

mod environment;
mod error;
mod port;
mod secret;
mod text;
pub mod withheld;

#[cfg(test)]
mod leak;
#[cfg(test)]
mod tables;
#[cfg(test)]
mod testing;

pub use environment::EnvSecrets;
pub use error::SecretError;
pub use lunarlight_port::Boxed;
pub use port::{DynSecrets, Secrets};
pub use secret::{REDACTED, REDACTED_PREFIX, STAND_IN, Secret, redaction, same};
pub use text::{SecretText, Segment, without_secrets};
