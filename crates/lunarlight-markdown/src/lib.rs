//! Layer 2, engines: Markdown and MDX documents, read with the bytes every
//! node is written in, and their front matter changed with every other byte
//! left as it was.
//!
//! A tool that changes a document, to translate it or to fix a link,
//! replaces the bytes of one part and leaves the rest as its author wrote
//! it. So [`parse`] hands back the parser's tree with each node's place in
//! the text, and a [`FrontMatter`] knows where each of its fields is and
//! writes a new value in the field's own style.
//!
//! - [`parse`] reads `CommonMark`, with GitHub's additions, as MDX, or
//!   both, as [`Options`] say.
//! - [`FrontMatter::find`] finds YAML or TOML front matter,
//!   [`FrontMatter::fields`] reads its text values, and
//!   [`FrontMatter::set`] changes one. YAML is read and set by
//!   `lunarlight-yaml`, and what it refuses, such as a tag, a merge key or
//!   a key written twice, is refused as [`Kind::Yaml`].
//! - [`chat`] writes Markdown in the markup a chat target reads, as the
//!   caller's [`chat::Profile`] describes it, and cuts it into messages
//!   that each fit the target.
//! - With the `html` feature, which is off by default, `html` reads HTML
//!   from anyone into Markdown or plain text.
//!
//! The tree is `markdown-rs`'s, re-exported as [`mdast`] and [`unist`], so
//! a caller matches on it without a dependency of its own. `markdown-rs` is
//! the one parser in Rust that reads `CommonMark`, GFM and MDX with the
//! bytes of every node and builds for wasm. It stops the process on some
//! documents rather than refuse them, and on wasm that cannot be caught:
//! [`parse`] refuses each such document before the parser sees it, and a
//! fuzz target holds it to that. Its time grows faster than the text for
//! some shapes, so [`Limits`] bound the size and the depth of what is read.
//!
//! An [`Error`] says what is wrong and where, and never quotes the
//! document. With the `problem` feature, which is off by default, it
//! explains itself as a `lunarlight_problem::Problem`.
//!
//! ```
//! use lunarlight_markdown::{Options, parse};
//!
//! let text = "---\ntitle: Hello\n---\n# Hello *world*\n";
//! let options = Options::new().gfm().front_matter();
//! let document = parse(text, &options)?;
//! let heading = document.tree().children().and_then(|blocks| blocks.first());
//! let at = heading.and_then(|heading| heading.position()).map(|at| at.start.offset);
//! assert_eq!(at, Some(21));
//!
//! let front = document.front_matter().expect("it has front matter");
//! let fields = front.fields(text, &options)?;
//! assert_eq!(fields[0].value(), "Hello");
//! let changed = front.set(text, &["title"], "Hallo: wereld", &options)?;
//! assert_eq!(changed, "---\ntitle: 'Hallo: wereld'\n---\n# Hello *world*\n");
//! # Ok::<(), lunarlight_markdown::Error>(())
//! ```

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

pub mod chat;
mod error;
mod escape;
mod esm;
mod front;
mod guard;
#[cfg(feature = "html")]
pub mod html;
mod line;
mod options;
mod parse;
#[cfg(feature = "problem")]
mod problem;
mod tree;

pub use error::{Error, Kind};
pub use front::{Field, FrontMatter, Language, Style};
/// The tree a document is read into: `markdown-rs`'s syntax tree.
pub use markdown::mdast;
/// Where a node is written: `markdown-rs`'s points and positions.
pub use markdown::unist;
pub use options::{Limits, Options};
pub use parse::{Document, parse};
