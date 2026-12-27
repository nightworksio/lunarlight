//! Layer 1, values: an application's settings, read once at its start into
//! a type it wrote.
//!
//! An application that reads each setting where it needs it finds the
//! first that is missing when it starts, the second when it is started
//! again, and the third at night. So it reads them all in one place, into
//! a type of its own, and is told of every one that is missing or wrong at
//! once: each by its name and what is wrong with it, and never by its
//! value, which may be a credential.
//!
//! ```
//! use std::net::SocketAddr;
//!
//! use lunarlight_secret::{EnvSecrets, Secret, Secrets};
//! use lunarlight_settings::{Error, Reader};
//! use lunarlight_testkit::answered;
//!
//! struct Config {
//!     listen: SocketAddr,
//!     database: Secret<String>,
//!     workers: u8,
//!     region: Option<String>,
//! }
//!
//! impl Config {
//!     async fn read(secrets: &impl Secrets) -> Result<Self, Error> {
//!         let mut from = Reader::new(secrets);
//!         let listen = from.needed("LISTEN").await;
//!         let database = from.needed("DATABASE_URL").await;
//!         let workers = from.or("WORKERS", 4).await;
//!         let region = from.optional("REGION").await;
//!         from.finish(|| {
//!             Ok(Self {
//!                 listen: listen?,
//!                 database: database?,
//!                 workers: workers?,
//!                 region: region?,
//!             })
//!         })
//!     }
//! }
//!
//! let set = |vars: &[(&str, &str)]| {
//!     EnvSecrets::from_vars(vars.iter().map(|(name, value)| ((*name).into(), (*value).into())))
//! };
//! let given = set(&[("LISTEN", "127.0.0.1:8080"), ("DATABASE_URL", "postgres://app@db")]);
//! let config = answered(Config::read(&given))??;
//! assert_eq!((config.listen.port(), config.workers), (8080, 4));
//! assert_eq!(config.region, None);
//! assert_eq!(config.database.to_string(), "[REDACTED:DATABASE_URL]");
//!
//! let refused = answered(Config::read(&set(&[("LISTEN", "8080"), ("WORKERS", "many")])))?;
//! assert_eq!(
//!     refused.err().map(|error| error.to_string()).as_deref(),
//!     Some(
//!         "3 settings cannot be used: \
//!          LISTEN is not an address and a port, such as 127.0.0.1:8080; \
//!          DATABASE_URL is missing; \
//!          WORKERS is not a whole number from 0 to 255"
//!     )
//! );
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # What is here, and what is not
//!
//! - [`Reader`]: asks for each setting by its name, one that is
//!   [`needed`](Reader::needed), one that is
//!   [`optional`](Reader::optional), or one with a default, which is
//!   written where the setting is read ([`or`](Reader::or)). It goes on
//!   after one that is missing or wrong, and [`finish`](Reader::finish)
//!   gives the application's type only where none is.
//!   [`whole`](Reader::whole) does both for a function that asks for all.
//! - It reads through the [`Secrets`](lunarlight_secret::Secrets) port,
//!   which the application hands it: `EnvSecrets` over the environment and
//!   the files it names, a platform's bindings or a vault. Nothing here
//!   reads the environment, and nothing is kept once the settings are read.
//! - [`Setting`]: what a value is read as. Numbers, addresses, paths and
//!   text are settings, and an application writes the same few lines for a
//!   type of its own. A credential is one by its type, a `Secret`, which
//!   prints as its name.
//! - [`Fault`]: a setting that cannot be used, by its name and its
//!   [`FaultKind`]; [`Error`], all of them, in the order they were asked
//!   for. A setting the store could not answer for is a fault though it
//!   has a default: nobody can say that it is not set.
//! - [`Reader::given`] is told the names that are set, where the
//!   application can list them. A setting that is missing then names the
//!   one that was most likely meant, and [`Reader::misspelt`] finds one
//!   with a default whose name was written wrong, which nothing else would.
//! - With the `problem` feature, which is off by default, an [`Error`]
//!   explains itself as a `lunarlight_problem::Problem`.
//!
//! No attribute names a setting, and none is found by the name of a field:
//! the name an operator writes is in the code that reads it.
//!
//! The answers are data in `vectors/settings/`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod error;
#[cfg(feature = "problem")]
mod problem;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod reader;
mod setting;

pub use error::{Error, Fault, FaultKind};
pub use reader::{Misspelt, Reader};
pub use setting::Setting;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// which settings cannot be used, and why, into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
