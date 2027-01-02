//! Layer 2, engines: a site's robots.txt and its sitemaps, read as a polite
//! crawler reads them, within bounds, and sitemaps written.
//!
//! A crawler asks a site's `/robots.txt` before anything else: which paths
//! it may fetch, how long to wait between two requests, and where the
//! sitemaps are that list the site's pages. [`Robots`] reads it as RFC 9309
//! does, and [`Sitemap`] reads and writes the sitemaps and sitemap indexes
//! of the sitemap protocol.
//!
//! - [`Robots::answered`] reads the answer to `/robots.txt` by its status,
//!   as RFC 9309 says: a success is read, a 4xx is no file, so every path is
//!   allowed, and a 5xx, a 429 or no answer at all says the site cannot say,
//!   so nothing is.
//! - [`Robots::agent`] gathers the rules that apply to a crawler by its
//!   product token. By default these are RFC 9309's: the groups that name
//!   it, merged into one, or the groups of `*` where none does.
//!   [`Grouping::Merged`] reads them as some crawlers do, the named groups
//!   and those of `*` together.
//! - [`Agent::check`] says what the rules say of a path: the most specific
//!   rule that matches decides, the one with the most bytes once a path and
//!   a rule are percent-encoded alike, and an `Allow` wins a tie. `*` is any
//!   run of bytes and a `$` that ends a rule the end of the path.
//!   [`Agent::crawl_delay`] is the largest `Crawl-delay` of those groups.
//!
//! A robots.txt is written by the site it guards, which may want a crawler
//! to spend its time there. Each rule is matched with one place to go back
//! to, so it costs at most its length times the path's, never the time a
//! regular expression built from it could take.
//!
//! [`Limits`] caps the bytes that are read, the rules, a rule's length and
//! wildcards, a path's length and the steps a question takes. A rule past
//! its caps is not read, and a path past its cap, or a question that spends
//! its steps, is disallowed: what was not read to its end has not said yes.
//!
//! A sitemap is read through `lunarlight-xml`, an element at a time, so no
//! document type and no entity it declares is ever read. A sitemap is
//! written with each address once and every text escaped, so that nothing
//! an address holds can close its element.
//!
//! Reading keeps every address a sitemap lists, and [`Sitemap::within`] says
//! whether one is within the sitemap's own site, as the sitemap protocol
//! holds it: a site may list another's pages where that site's robots.txt
//! names the sitemap, so whoever fetches what it lists decides.
//!
//! Nothing is fetched: the caller fetches each file and hands over what it
//! answered. An [`Error`] says why a sitemap was refused and on which line,
//! and never quotes it. With the `problem` feature, which is off by default,
//! it and a [`WriteError`] explain themselves as a
//! `lunarlight_problem::Problem`.
//!
//! ```
//! use std::time::Duration;
//!
//! use lunarlight_crawl::{Entry, Grouping, Limits, Robots, Sitemap};
//!
//! let text = "User-agent: *\nDisallow: /cart\nCrawl-delay: 2\n\nSitemap: https://shop.example/sitemap.xml\n";
//! let robots = Robots::answered(200, text, Limits::new());
//! let agent = robots.agent("ExampleBot/1.0", Grouping::Named);
//! assert!(agent.allows("/products/1"));
//! assert!(!agent.allows("/cart?add=1"));
//! assert_eq!(agent.crawl_delay(), Some(Duration::from_secs(2)));
//! assert_eq!(robots.sitemaps(), ["https://shop.example/sitemap.xml"]);
//!
//! let written = Sitemap::urls(vec![Entry::new("https://shop.example/a?x=1&y=2")]).write()?;
//! let read = Sitemap::read(written.as_bytes(), Limits::new())?;
//! assert_eq!(read.entries()[0].loc(), "https://shop.example/a?x=1&y=2");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one. Every
// count here is of bytes held in memory or of steps bounded by a limit, so
// each sum saturates, which says so and cannot panic.
#![deny(clippy::arithmetic_side_effects)]

mod error;
mod limits;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod path;
#[cfg(feature = "problem")]
mod problem;
mod robots;
mod sitemap;
#[cfg(test)]
mod tables;

pub use error::{Error, Kind, WriteError};
pub use limits::{ENTRIES, Limits, SITEMAP_BYTES};
pub use robots::{Agent, Availability, Grouping, MOST_CRAWL_DELAY_SECONDS, Robots, Rule, Verdict};
pub use sitemap::{
    Entry, IMAGE_NAMESPACE, MOST_DEPTH, MOST_ENTRIES, MOST_IMAGES, MOST_SITEMAP_BYTES, NAMESPACE,
    Sitemap,
};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// a refused sitemap into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
