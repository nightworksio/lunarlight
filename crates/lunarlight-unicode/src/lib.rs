//! Layer 0, base: what Unicode says of a character, from one set of tables.
//!
//! A component that asks whether a character is a letter, and one that
//! asks what IDNA makes of it, read the same standard. Tables written in
//! two crates are of two versions within a year, as a standard library's
//! and another language's engine's are, and the two then disagree. So the
//! tables are here once, every one at the Unicode [`UNICODE`] names, and
//! each component asks its question of them:
//!
//! - [`is_alphabetic`], [`is_lowercase`], [`is_numeric`],
//!   [`is_alphanumeric`] and [`is_white_space`], the classes a word is
//!   read by.
//! - [`is_mark`], whether a character is a combining mark, of any script.
//! - [`is_word_character`], whether a character is of a word where a text
//!   is looked through for whole words, and [`small_letter`], the small
//!   letter of a capital, by which a word is found in any case.
//! - [`grapheme`], where each extended grapheme cluster of a text ends, as
//!   UAX #29 says: what a reader takes for one character, which a limit
//!   set in characters counts and a text held to it is cut between.
//! - [`columns`], how many columns of a terminal a text takes: two for an
//!   ideograph or an emoji, none for a mark over another character.
//! - [`idna`], the properties IDNA2008's rules read of a character a label
//!   may hold: whether it is PVALID, its Bidi class, its joining type, its
//!   script, its canonical combining class, and the canonical composition
//!   NFC makes of two.
//! - [`uts46`], what UTS #46's mapping does to a character: keeps it,
//!   takes it out or writes it as others, and whether a label may hold it.
//! - [`Direction`], which way a text is read, left to right or right to
//!   left, by its name as HTML's `dir` writes it.
//!
//! ```
//! use lunarlight_unicode::{columns, grapheme, idna, is_alphabetic, is_mark, uts46};
//!
//! assert!(is_alphabetic('é') && !is_alphabetic('\u{301}'));
//! assert!(is_mark('\u{301}') && !is_mark('e'));
//! assert_eq!(grapheme::count("e\u{301}🇳🇱"), 2);
//! assert_eq!(columns("e\u{301}名"), 3);
//! assert_eq!(idna::Tables::get().composed('e', '\u{301}'), Some('\u{e9}'));
//! assert_eq!(uts46::Mapping::get().status('A'), uts46::Status::Mapped(&['a']));
//! ```
//!
//! Each table is a file of `data/`, read the first time it is asked for,
//! so a question never asked reads nothing. Every file is written by
//! `data/regenerate.py` from the Unicode Character Database and UTS #46's
//! mapping table of one version, so the tables are never of two.
//! `data/README.md` says what each line holds, and the same script writes
//! the copy a package in another language reads.
//!
//! It names no other crate.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one. A code
// point is only compared here, and a place in a text is counted on with a
// sum that stops at the largest number.
#![deny(clippy::arithmetic_side_effects)]

mod class;
mod direction;
pub mod grapheme;
pub mod idna;
mod mark;
mod set;
mod small;
#[cfg(test)]
mod testing;
pub mod uts46;
mod width;
mod word;

pub use class::{is_alphabetic, is_alphanumeric, is_lowercase, is_numeric, is_white_space};
pub use direction::Direction;
pub use mark::is_mark;
pub use small::small_letter;
pub use width::columns;
pub use word::is_word_character;

/// The version of Unicode every table is read at, which the first line of
/// each file of `data/` names too.
pub const UNICODE: &str = "17.0.0";

#[cfg(test)]
mod tests;
