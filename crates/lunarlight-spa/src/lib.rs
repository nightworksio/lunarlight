//! Layer 2, engines: a built single-page app served from memory.
//!
//! A single-page app is one page and the files it loads, made by a build.
//! Serving it is a dozen rules that each go wrong in silence: a page that is
//! kept names scripts that are gone, a script that is not kept is fetched on
//! every visit, an address that leads nowhere is answered with the page and
//! a `200`, a policy strict enough to matter stops the app's own module.
//! They are settled here once, for any server.
//!
//! ```
//! use lunarlight_http::Headers;
//! use lunarlight_spa::{Asset, Coding, Page, Spa};
//!
//! let page = concat!(
//!     "<!doctype html><title>Notes</title>",
//!     "<link rel=\"preload\" as=\"fetch\" href=\"/notes-3f9c2a1b_bg.wasm\">",
//!     "<script type=\"module\">import start from \"/notes-3f9c2a1b.js\"; start();</script>",
//! );
//! let site = Spa::new(Page::new(page.as_bytes()))
//!     .asset(
//!         Asset::hashed("/notes-3f9c2a1b.js", "text/javascript", &b"export default () => {}"[..])
//!             .packed(Coding::Brotli, &b"made by the build"[..]),
//!     )
//!     .asset(Asset::hashed("/notes-3f9c2a1b_bg.wasm", "application/wasm", &b"\0asm"[..]))
//!     .path("/")
//!     .path("/notes/{id}")
//!     .site()?;
//!
//! // The page may run its own inline script and its own module, and nothing
//! // else that is inline.
//! let answer = site.answer("GET", "/notes/7", &Headers::new()).ok_or("a path of the app's")?;
//! let policy = answer.header("content-security-policy").ok_or("a policy")?;
//! assert!(policy.contains("script-src 'self' 'wasm-unsafe-eval' 'sha256-"));
//! assert!(!policy.contains("unsafe-inline"));
//!
//! // A script is answered as it was packed, for a client that reads that.
//! let asked = Headers::received([("Accept-Encoding", "gzip, br")]);
//! let script = site.answer("GET", "/notes-3f9c2a1b.js", &asked).ok_or("a file")?;
//! assert_eq!(script.header("content-encoding"), Some("br"));
//! assert_eq!(script.header("vary"), Some("Accept-Encoding"));
//!
//! // What is none of the app's is not answered with its page.
//! assert!(site.answer("GET", "/api/nothing", &Headers::new()).is_none());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! - [`Spa`] is the app as it is handed over: its [`Page`], each [`Asset`],
//!   and the paths that are its own. [`Spa::site`] checks it whole.
//! - [`Site`] answers a request with an [`Answer`]: a status, headers, and
//!   bytes that are not copied.
//! - [`List`] is what a build writes of the files it made, and what
//!   [`Spa::of`] reads: one definition, so what is built is what is served.
//! - [`Error`] is why an app is not served, found before a request is
//!   answered: a file the page names and nobody gave, a path given twice, a
//!   name with no hash that would be kept for a year, a handler in an
//!   attribute or a script of another origin that the page's own policy
//!   would stop.
//!
//! # How long each is kept
//!
//! A file whose name holds the hash of what it is, an [`Asset::hashed`], is
//! kept for a year and never asked after: `immutable` (RFC 8246). The page
//! names those files, so it is asked for again each time, `no-cache`, and
//! costs a `304` where it has not changed. A build that is put in place is
//! seen by the next visit.
//!
//! # Its encodings
//!
//! Each file is handed over packed beforehand, in brotli, in gzip or in
//! neither, and none is packed while a request waits. Each form has an
//! `ETag` of its own, strong, as its bytes are its own; a part of one is
//! never joined to a part of another.
//!
//! # What a server gives
//!
//! The method, the path and the headers of a request, and nothing else: no
//! clock, no store and no source of random bytes. `lunarlight-moth-spa` joins
//! it to a Moth application.
//!
//! A platform that serves static files itself, from a place near the
//! visitor and with no program run, does the hashed files better than any
//! program does. An app may give them to it and keep the page here, for the
//! policy that is made of it.
//!
//! With the `problem` feature, which is off by default, an [`Error`]
//! explains itself as a `lunarlight_problem::Problem`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod answer;
mod asset;
mod content;
mod error;
mod list;
mod outside;
mod page;
#[cfg(feature = "problem")]
mod problem;
mod site;
mod spa;

pub use answer::{Answer, Kept, Whole};
pub use asset::{Asset, Keeping, LEAST_HASH, media_of};
pub use content::Coding;
pub use error::{Error, Kind};
pub use list::{Entry, List, VERSION};
pub use page::Page;
pub use site::Site;
pub use spa::Spa;
