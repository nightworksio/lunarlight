//! Layer 1, values: a three-way merge of two maps by their keys, and of two
//! texts by their lines, each with its conflicts named.
//!
//! Two copies of one thing are changed apart, and are to be one again: a
//! catalog two people edited, a configuration a tool and a person both
//! wrote, a file kept in two places. What both started from tells a change
//! from what was always so, and that is all a merge needs: what one side
//! changed is taken, and what both changed to something else is a conflict
//! for somebody to settle. Nothing is guessed.
//!
//! - [`merge`] merges two maps over the map both started from, key by key,
//!   into a [`Merged`]: every key that is settled, and a [`Conflict`] for
//!   each that is not. A [`Judge`] says what a change is, and [`Equal`] is
//!   the judge of values that are compared as they are.
//! - [`merge_text`] merges two texts over the text both started from, line
//!   by line, into a [`TextMerge`] of [`Hunk`]s, within [`Limits`].
//!   [`TextMerge::written`] writes it with each conflict between
//!   [`Markers`], as `git` does.
//!
//! # Keys
//!
//! For each key, a side changed it or did not, as the judge says. A key
//! one side changed is as that side holds it, whether it edited the value,
//! added the key or removed it.
//!
//! A key both changed is settled where both removed it or both came to the
//! same value, and is a conflict otherwise, of one of three kinds: both
//! edited it, both added it, or one edited it and the other removed it. A
//! key in conflict is in no side's favour: it is left out of the merged map
//! until somebody chooses.
//!
//! The base need not hold the values. Where it holds a digest of each, the
//! caller's judge compares the digest of a side's value with it, and the
//! merge needs no copy of what both sides started from.
//!
//! # Lines
//!
//! A line is its bytes up to and with its line end, `\n` or `\r\n`, so
//! every line of a merged text is a line of one of the three texts as it
//! was written, and a text of mixed line ends keeps them.
//!
//! Each side's changes are the runs of lines by which it differs from the
//! base, found as the shortest list of lines left out and put in, by Myers'
//! algorithm. Changes of the two sides with a line both kept between them
//! are both taken. Changes that share a line of the base, or that touch
//! with no such line between them, are a conflict, unless both sides have
//! the same lines there.
//!
//! The work of finding a shortest list grows with its length, so the lines
//! of a text and the length of the list are each bounded. Texts past a
//! bound are refused with an [`Error`] that names it. Nothing coarser is
//! tried in their place: a merge that matched fewer lines would report
//! conflicts the texts do not have.
//!
//! # Laws
//!
//! - A merge of one thing with itself over itself is that thing.
//! - A change on one side alone always survives: a merge of a side with
//!   the base, over the base, is that side.
//! - A merge with ours and theirs in each other's place settles the same
//!   and names the same conflicts, each seen from the other side.
//!
//! # Credentials
//!
//! A text may hold anything its author wrote, a credential included. The
//! `Debug` of a [`TextMerge`] and of a [`Hunk`] says how long each part is
//! and never what it says, and an [`Error`] holds numbers. A map's keys
//! and values are the caller's own types, shown as those types show
//! themselves.
//!
//! With the `problem` feature, which is off by default, an [`Error`]
//! explains itself as a `lunarlight_problem::Problem`.
//!
//! ```
//! use std::collections::BTreeMap;
//!
//! use lunarlight_merge::{Equal, Markers, TextOptions, merge, merge_text};
//!
//! let base = BTreeMap::from([("host", "a.example"), ("port", "80")]);
//! let ours = BTreeMap::from([("host", "b.example"), ("port", "80")]);
//! let theirs = BTreeMap::from([("host", "a.example"), ("port", "443")]);
//! let merged = merge(&base, &ours, &theirs, &Equal);
//! assert!(merged.is_clean());
//! assert_eq!(merged.merged, BTreeMap::from([("host", "b.example"), ("port", "443")]));
//!
//! let merged = merge_text("a\nb\n", "a\nours\n", "a\ntheirs\n", &TextOptions::new()).unwrap();
//! assert_eq!(
//!     merged.written(&Markers::new("HEAD", "incoming")),
//!     "a\n<<<<<<< HEAD\nours\n=======\ntheirs\n>>>>>>> incoming\n"
//! );
//! ```

#![forbid(unsafe_code)]
// A merge counts the lines of a stranger's text, and an overflow there
// panics in a debug build and wraps in a release one. Every count is of
// lines held in memory, so none reaches `usize::MAX`: each sum saturates,
// which says so and cannot panic.
#![deny(clippy::arithmetic_side_effects)]

mod diff;
mod error;
mod keyed;
mod limits;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
#[cfg(feature = "problem")]
mod problem;
#[cfg(test)]
mod tables;
mod text;

pub use error::{Error, Kind, Version};
pub use keyed::{Conflict, ConflictKind, Equal, Judge, Merged, Side, merge};
pub use limits::Limits;
pub use text::{
    Hunk, MARKER_BASE, MARKER_END, MARKER_OURS, MARKER_THEIRS, Markers, TextMerge, TextOptions,
    merge_text,
};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why three
/// texts are not merged into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
