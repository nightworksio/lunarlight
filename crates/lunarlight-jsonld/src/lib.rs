//! Layer 2, engines: the JSON-LD a web page holds, read within bounds as a
//! browser finds it, and written so that it cannot close its element.
//!
//! A page says what it is about in `<script type="application/ld+json">`
//! blocks: a recipe, a product, an organisation, a podcast's episode, as
//! schema.org names them.
//!
//! A reader of a stranger's page has to find those blocks where a browser
//! finds them, take the ones a careless writer broke without losing the
//! rest, and find each thing a block describes however the block is laid
//! out. A writer has to put data there that no value of it can end early.
//!
//! - [`read`] finds every block through `xml`'s HTML reader, so a block
//!   ends where a browser ends it: at its first `</script`, but for one
//!   that closes a `<script` written after a `<!--` in it. A `</script`
//!   written inside one of its strings so breaks it, and it is skipped.
//!   A block's text is read as a browser reads it, and only where that is
//!   not JSON does it have the references HTML writes read, as some
//!   writers escape it; a `&quot;` in a string of JSON so stays in it. A
//!   carriage return, a line feed or a tab written as it is inside one of
//!   its strings is taken as its escape, as writers leave them there. The
//!   page is read within the [`Limits`] of its
//!   [`Options`]: one of more bytes than they read is not read at all, and
//!   where one is too deep, or ends inside a tag, the [`Page`] says where
//!   reading stopped and keeps every block before it.
//! - [`Page::data`] reads each block as JSON, through `json`, within the
//!   limits of the options, and lists the ones that are not JSON. Its
//!   [`Data::nodes`] are the things the blocks describe: every object
//!   reached from a block's own value through arrays and `@graph`, which
//!   are flattened, and through the values of other members, each of which
//!   is a step deeper, to the depth the options allow. What `@context`
//!   holds is no node.
//! - [`Node::is`] matches a node's `@type` whether it is a string or an
//!   array of them, and whether it names a type by its name alone or by its
//!   full IRI in one of the vocabularies the options name, schema.org's by
//!   default: `Recipe`, `["Thing", "Recipe"]` and
//!   `https://schema.org/Recipe` are each a recipe.
//! - [`read_duration`] reads an ISO 8601 duration, such as a recipe's
//!   `PT1H30M` or an episode's `PT1H2M3.5S`, as a length of time, and
//!   [`write_duration`] writes one so.
//! - [`script`] and [`script_text`] write a JSON text into a script
//!   element with every `<` and every `&` escaped, so that nothing in the
//!   data can close the element, open a comment in it, or read as a
//!   reference to a reader that reads them.
//!
//! What a node of a given type holds, a recipe's ingredients or a product's
//! offers, is the caller's to read from its JSON: this reads JSON-LD as
//! data in a page, not as a graph a JSON-LD processor expands, and no
//! `@context` is fetched or applied.
//!
//! With the `problem` feature, which is off by default, a
//! [`DurationError`] and a [`Stop`] explain themselves as a
//! `lunarlight_problem::Problem`.
//!
//! Nothing here fails on a page: a block that is not JSON is skipped and
//! named, and a page cut short keeps what came before the cut. Time and
//! memory are linear in the page, times the depth of its HTML, and the
//! limits bound both.
//!
//! The answers are in `vectors/jsonld/`, for every implementation that
//! reads them.
//!
//! # A recipe read from a page, and a product written into one
//!
//! ```
//! use std::time::Duration;
//!
//! use lunarlight_json::{Limits, Step};
//! use lunarlight_jsonld::{Options, read, read_duration, script};
//!
//! // A page fetched from a stranger's site, with one block it broke.
//! let html = r#"<html><head>
//! <script type="application/ld+json">{"@type": "Recipe", "name": "Pancakes", "totalTime": "PT25M"}</script>
//! <script type="application/ld+json">{"@type": "Organization",</script>
//! </head></html>"#;
//!
//! let page = read(html, &Options::new());
//! let data = page.data();
//! // The broken block is skipped and named, and the recipe is still read.
//! assert_eq!(data.skipped().count(), 1);
//! for recipe in data.nodes().into_iter().filter(|node| node.is("Recipe")) {
//!     let field = |name| recipe.json().get(Step::Key(name)).and_then(|value| value.as_str());
//!     assert_eq!(field("name"), Some("Pancakes"));
//!     let time = field("totalTime").map(read_duration).transpose()?;
//!     assert_eq!(time, Some(Duration::from_secs(25 * 60)));
//! }
//!
//! // A product of the shop's own, written so that no value can end the element.
//! let block = script(r#"{"@type":"Product","name":"</script><b>"}"#, Limits::new())?;
//! assert!(!block.contains("</script><b>"));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

#![forbid(unsafe_code)]
// A reader of a stranger's page counts offsets, depths and lengths of
// time, and an overflow there panics in a debug build and wraps in a
// release one. Each sum is checked or saturating, and says why it cannot
// pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod data;
mod duration;
mod limits;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod options;
mod page;
#[cfg(feature = "problem")]
mod problem;
mod repair;
mod script;
mod stop;
#[cfg(test)]
mod tables;

pub use data::{Data, Node};
pub use duration::{DurationError, MOST_SECONDS, read_duration, write_duration};
pub use limits::{DEPTH, HTML_DEPTH, Limits, PAGE_BYTES};
pub use options::{Options, VOCABULARIES};
pub use page::{Block, Page, TYPE, read};
pub use script::{script, script_text};
pub use stop::{Stop, StopKind};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application says
/// why a page was not read to its end, or a duration refused, in its
/// reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
