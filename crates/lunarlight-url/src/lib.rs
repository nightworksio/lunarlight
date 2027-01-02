//! Layer 1, values: a URL read as the WHATWG URL Standard reads one.
//!
//! A browser, a Worker's `fetch`, Node and every client built on them read
//! a URL by the URL Standard, and RFC 3986 reads some texts otherwise: to
//! the standard a `\` in an `https` URL is a `/`, a tab anywhere is
//! dropped, `0x7f.1` is `127.0.0.1` and `EXAMPLE.com` is `example.com`.
//!
//! A service that judges a URL by one reading and sends it by the other
//! sends it somewhere it did not judge. This crate reads it as the standard
//! does, state for state, so what it judges is where the request goes:
//!
//! - [`Url::parse`] reads a URL on its own and [`Url::join`] against a
//!   base, as a link is read against its page: the special schemes and
//!   their default ports, each part percent-encoded by its own set, `.` and
//!   `..` taken out of a path, a `file` URL's drive letter kept.
//! - [`Host`] is a domain, an IPv4 address, an IPv6 address, an opaque
//!   host or the empty host. A domain is percent-decoded and read through
//!   UTS #46 as a browser reads it, by `lunarlight-idna`; a name that ends
//!   in a number is an IPv4 address in any form a browser takes; an IPv6
//!   address is written with its longest run of zeros as `::`.
//! - [`Position`] names the places between a URL's parts, and
//!   [`Url::slice`] takes the run of text between any two, as each part is
//!   held as a run of the one text the URL is.
//! - [`Url::origin`] is the scheme, host and port a browser keeps apart.
//!
//! A text longer than [`MOST_URL_BYTES`] is refused before it is read, as
//! the URL a check is asked about is often one a stranger wrote.
//!
//! A URL's login may be a credential, as `https://<token>@host/` holds
//! one, so it is shown by nothing but a method whose name starts with
//! `expose`. A query may hold one as well: a URL's `Debug` and `Display`
//! write both as `[REDACTED]`, and [`Url::expose_href`] is the whole text.
//!
//! The answers are in `vectors/url/`, the web-platform-tests' cases among
//! them, for every implementation that reads them.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod error;
mod host;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod origin;
mod parse;
mod percent;
#[cfg(feature = "problem")]
mod problem;
mod url;

pub use error::Error;
pub use host::Host;
pub use origin::Origin;
pub use parse::{MOST_URL_BYTES, SPECIAL_SCHEMES, default_port};
pub use url::{Position, Url, Userinfo};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// a refused URL into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];

#[cfg(test)]
mod tables;
