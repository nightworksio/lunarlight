//! Layer 2, engines: a feed, RSS 2.0, RSS 1.0, Atom or JSON Feed, read
//! into one model.
//!
//! An application that follows a site reads its feed, and the four
//! formats say the same few things in their own words: a title, a link,
//! and entries, each with an identifier, a link, a title, a summary or its
//! full text, and when it was published or changed. [`read`] tells which
//! format a text is in and reads it into a [`Feed`] of [`Entry`]s, whatever
//! it is.
//!
//! - A text is given as the feed declares it, as a [`Text`] that says
//!   whether it is plain, HTML or XHTML. Turning HTML into anything else is
//!   the caller's.
//! - A relative link is read against its `xml:base` and the address the
//!   feed was fetched from, which [`Options::address`] names, and only a
//!   link that is then a web address is given.
//! - A date is read in any format a feed writes it in, and one that cannot
//!   be read is missing, as a field written empty is. Feeds leave out much,
//!   so every field may be missing, and [`Entry::identity`] and
//!   [`Entry::time`] fall back from one field to the next as readers do.
//!
//! Nothing is fetched: the caller fetches the feed and hands over its
//! bytes.
//!
//! The bytes are read as XML tells its encoding: UTF-8, or UTF-16 by
//! its mark or its first `<`. White space before the XML declaration, which
//! XML does not allow and real feeds have, is passed over, and so is a
//! comment that holds `--`. An old site's feed that declares
//! ISO-8859-1, windows-1252 or US-ASCII and is not UTF-8 is read as
//! Windows-1252, as a browser reads it. JSON Feed is UTF-8 alone.
//!
//! A feed a reader follows is polled: [`Poll`] is a
//! [`Flow`](lunarlight_http::Flow) that asks for each page and sends
//! nothing itself, reading the feed back to where the poll that left a
//! [`Cursor`](lunarlight_http::Cursor) stopped, through `lunarlight_http`'s
//! [`ReadBack`](lunarlight_http::ReadBack).
//!
//! Its address is asked only for what changed, then, where it is paged,
//! each [next](Feed::next) page while the last held no entry read before,
//! up to the most pages the caller reads.
//!
//! It finds the entries the poll before had not read, `lunarlight_http`'s
//! [`Polled`] with the next cursor and whether the read was cut, each entry
//! told by its identifier or its link as written, never by its times, which
//! its author writes. Beside them, as a [`Found`], are the feed's [`Head`],
//! its title and link as its first page says them, and the first page's
//! `Date`.
//!
//! How deep an entry's markup nests is its author's: one past the limits is
//! passed over and counted ([`Feed::unreadable`]), and costs no other.
//!
//! A feed is a stranger's text, so [`Limits`] bound its size and its depth,
//! [`Options::entries`] how many entries it holds, and no entity a document
//! declares is ever expanded. HTML's named references, which feeds write as
//! if XML had them, read as HTML reads them.
//!
//! An [`Error`] says what is wrong, where, and on which line, and never
//! quotes the feed. With the `problem` feature, which is off by default, it
//! explains itself as a `lunarlight_problem::Problem`.
//!
//! ```
//! use lunarlight_feed::{Format, Markup, Options, read};
//!
//! let text = r#"<rss version="2.0"><channel><title>Notes</title>
//!   <item><guid>n-1</guid><title>Hello &amp; welcome</title><link>/hello</link>
//!     <description>&lt;p&gt;Hi&amp;nbsp;there&lt;/p&gt;</description>
//!     <pubDate>Sat, 31 Oct 2026 12:00:00 GMT</pubDate></item>
//! </channel></rss>"#;
//! let options = Options::new().address("https://notes.example/feed.xml");
//! let feed = read(text.as_bytes(), &options)?;
//! assert_eq!(feed.format(), Format::Rss);
//! let entry = &feed.entries()[0];
//! assert_eq!(entry.identity(), Some("n-1"));
//! assert_eq!(entry.title().map(|title| title.as_str()), Some("Hello & welcome"));
//! assert_eq!(entry.link(), Some("https://notes.example/hello"));
//! let body = entry.body().expect("it has a description");
//! assert_eq!((body.markup(), body.as_str()), (Markup::Html, "<p>Hi&nbsp;there</p>"));
//! assert_eq!(entry.time().map(|time| time.to_string()).as_deref(), Some("2026-10-31T12:00:00Z"));
//! # Ok::<(), lunarlight_feed::Error>(())
//! ```

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod error;
mod feed;
mod json;
mod link;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod options;
mod poll;
#[cfg(feature = "problem")]
mod problem;
mod read;
#[cfg(test)]
mod testing;
mod when;
mod xml;

pub use error::{Error, Kind};
pub use feed::{Entry, Feed, Format, Head, Markup, Text};
pub use options::{Limits, Options};
pub use poll::{ACCEPT, Found, Poll, PollError};
pub use read::read;

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own.
pub use lunarlight_http::Polled;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// a refused feed into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
