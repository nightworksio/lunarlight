//! Layer 0, base: sizes in bytes, read and written in decimal and in
//! binary units, each by its own symbol, and lengths of time and rates in
//! words.
//!
//! A disk's label, a download limit and a quota are written as a number
//! and a unit, and two units go by near the same name: a gigabyte, 1000³
//! bytes, and a gibibyte, 1024³. A copy that divides by 1024 and still
//! writes `GB` shows 1.5 GB as 1.4 GB, and a reader that takes `GB` as
//! 1024³ reads a disk 7% larger than it is. Here each unit has one size
//! and one symbol, so a figure means one count whoever reads it:
//!
//! - [`write`](fn@write) and [`Written`]: a count of bytes in the largest unit of a
//!   [`System`] it fills, `1.5 GB` or `1.4 GiB`, to as many [`Places`] as
//!   asked, rounded to the nearest, a half up.
//! - [`read`]: a number and a unit's symbol, `1.5 GB`, `512 KiB` or
//!   `4096`, to the nearest byte. A spelling that could mean another size
//!   is refused: `KB`, `kb`, `Mb`, `kib`, and a bare `G` unless the caller
//!   says, through [`Bare`], what the program it reads from means by one.
//! - [`time`]: lengths of time and rates, `30m`, `14d` and `120/m`, read and
//!   written by the same rules: one symbol a unit, a symbol in another case
//!   refused, since `M` is a month to some programs, and a slip of one refused
//!   with the symbol it meant; and a number of a unit read as a length of time
//!   exactly as it is written in decimal, `2500.5` milliseconds, as a service
//!   names a wait ([`time::decimal`]); and a duration as ISO 8601 writes one,
//!   `P1DT2H30M`, walked into its parts for a reader that holds them to its own
//!   rules, and written as `PT1H30M` (`time::iso8601`).
//!
//! ```
//! use lunarlight_units::{Bare, Error, Places, System, read, write};
//!
//! assert_eq!(write(1_500_000_000, System::Decimal, Places::ONE), "1.5 GB");
//! assert_eq!(write(1_500_000_000, System::Binary, Places::ONE), "1.4 GiB");
//! assert_eq!(read("1.5 GB", Bare::Refused), Ok(1_500_000_000));
//! assert_eq!(read("1.5 GiB", Bare::Refused), Ok(1_610_612_736));
//! assert_eq!(read("1.5 KB", Bare::Refused), Err(Error::Ambiguous));
//! assert_eq!(read("10G", Bare::Binary), Ok(10_737_418_240));
//! ```
//!
//! Every step is worked in whole numbers, never in floating point, so a
//! size is rounded the same in every language: a size exactly between two
//! that can be written is the larger, as a person rounds one.
//!
//! A size is at most [`MOST_BYTES`], the most a signed count of 64 bits
//! holds, which is what a file's size is on every system and what PHP's
//! integer holds, so no language reads a size another cannot.
//!
//! Every text is held to [`MOST_TEXT_BYTES`] before it is read, a number
//! read by [`time::decimal`] to [`time::MOST_DECIMAL_BYTES`], and an
//! error is the kind of fault alone, holding nothing of the text.
//!
//! The answers are in `vectors/units/`, for every implementation that
//! reads them.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum and product is checked or saturating, and says why it cannot pass
// its bound.
#![deny(clippy::arithmetic_side_effects)]

mod error;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod read;
pub mod time;
mod unit;
mod write;

pub use error::Error;
pub use read::{Bare, MOST_BYTES, MOST_FRACTION_DIGITS, MOST_TEXT_BYTES, read};
pub use unit::{System, Unit};
pub use write::{MOST_PLACES, Places, Written, write};

#[cfg(test)]
mod tables;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why a
/// text is no size, length of time or rate into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
