//! Layer 3, edges, host: a page of this machine's own, opened in the browser
//! of the person who sits at it.
//!
//! A command that serves a page on this machine, a preview or a sign-in that
//! comes back to a loopback address, wants it opened. That is one line in
//! most languages, and the line is often a shell: `cmd /c start` on Windows
//! reads a `&` in the address as the end of one command and the start of the
//! next. So the address is held to a page of this machine, and handed to the
//! platform's own opener as one argument that no shell reads.
//!
//! ```no_run
//! use lunarlight_open::{Page, open};
//!
//! let page = Page::new("http://127.0.0.1:8080/?code=1&state=2")?;
//! if let Err(none) = open(&page) {
//!     println!("{none}. Open this page yourself: {}", page.address());
//! }
//! # Ok::<(), lunarlight_open::PageError>(())
//! ```
//!
//! What is here:
//!
//! - [`Page`], an address read as a browser reads one and held to this
//!   machine: `http` or `https`, at `localhost`, a name under it, or a
//!   loopback address, with no login. [`PageError`] says why another is none.
//! - [`open`], which hands it to `open` on macOS, to the shell library's own
//!   handler of a URL through `rundll32` on Windows, and to `xdg-open`
//!   anywhere else.
//! - [`NoBrowser`], why none was opened. A command reached over SSH has no
//!   browser of the person's: one opened there would be on a screen they do
//!   not see. A machine with no display has none either, and one with no
//!   opener is told apart from one whose opener failed. Whoever asked prints
//!   the address in its place.
//! - With the `problem` feature, which is off by default, each of the two
//!   errors explains itself as a `lunarlight_problem::Problem`.
//!
//! # What it waits for
//!
//! [`open`] waits for the opener to say how it went, five seconds at most. An
//! opener that became the browser itself runs for as long as the browser
//! does, so one still running by then is taken to have opened the page. It
//! holds the thread it is called on: a program that serves the page from the
//! same thread calls it from another, such as one its runtime keeps for
//! blocking work.
//!
//! # What others on the machine see
//!
//! The address is an argument of a program, which every user of the machine
//! may read while it runs. A token in it is one that is used once and soon.
//! The `Debug` of a [`Page`] shows where it is served and leaves out its path
//! and its query.
//!
//! It is a host crate: it starts a process, so no core crate names it, and
//! nothing of it is of use on a wasm32 target.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod opener;
mod page;
#[cfg(feature = "problem")]
mod problem;

pub use opener::{NoBrowser, open};
pub use page::{Page, PageError};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why a
/// page was not opened into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
