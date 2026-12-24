//! Layer 0, base: what Unicode says of a character, from one set of tables.
//!
//! A component that asks whether a character is a combining mark, and one
//! that asks what IDNA makes of it, read the same standard. Tables written
//! in two crates are of two versions within a year, and the two then
//! disagree on what a character is. So the tables are here once, every one
//! of them at the Unicode [`UNICODE`] names, and each component asks its
//! question of them:
//!
//! - [`is_mark`], whether a character is a combining mark, of any script.
//! - [`idna`], the properties IDNA2008's rules read of a character a label
//!   may hold: whether it is PVALID, its Bidi class, its joining type, its
//!   script, its canonical combining class, and the canonical composition
//!   NFC makes of two.
//! - [`uts46`], what UTS #46's mapping does to a character: keeps it,
//!   takes it out or writes it as others, and whether a label may hold it.
//!
//! ```
//! use lunarlight_unicode::{idna, is_mark, uts46};
//!
//! assert!(is_mark('\u{301}') && !is_mark('e'));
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
// An overflow panics in a debug build and wraps in a release one. Nothing
// here adds: a code point is only compared.
#![deny(clippy::arithmetic_side_effects)]

pub mod idna;
mod mark;
mod set;
#[cfg(test)]
mod testing;
pub mod uts46;

pub use mark::is_mark;

/// The version of Unicode every table is read at, which the first line of
/// each file of `data/` names too.
pub const UNICODE: &str = "17.0.0";

#[cfg(test)]
mod tests;
