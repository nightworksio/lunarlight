//! Layer 2, engines: reading the statement files a bank exports into one
//! model.
//!
//! CAMT.053, MT940, CODA and each bank's CSV say the same things in
//! different dialects, and every bank bends its dialect a little. The
//! readers turn each into one [`Statement`], which can be
//! [checked](Statement::check) against the balances it states. Amounts are
//! whole minor units and a currency code, never a float. It reads files a
//! person exported. It logs in nowhere.
//!
//! An MT940 statement of two pages, read, and checked against its balances:
//!
//! ```
//! use lunarlight_statement::{Direction, Format, Options, Verdict, read};
//!
//! let file = "\
//! :20:PAGED
//! :25:NL45LUNA0000000001
//! :28C:9/1
//! :60F:C260601EUR100,00
//! :61:2606020602D10,00NTRFNONREF
//! :86:Eerste blad
//! :62M:C260602EUR90,00
//! -
//! :20:PAGED
//! :25:NL45LUNA0000000001
//! :28C:9/2
//! :60M:C260602EUR90,00
//! :61:2606030603D5,00NTRFNONREF
//! :86:Tweede blad
//! :62F:C260603EUR85,00
//! -
//! ";
//! // MT940 writes a date without its century, so the reader is told the year.
//! let (format, statements) = read(file.as_bytes(), &Options::in_year(2026))?;
//! assert_eq!(format, Format::Mt940);
//!
//! // The pages of one statement are read as the one statement.
//! assert_eq!(statements.len(), 1);
//! let statement = &statements[0];
//! assert_eq!(statement.entries.len(), 2);
//! let entry = &statement.entries[0];
//! assert_eq!(entry.amount.minor(), -1_000);
//! assert_eq!(entry.amount.currency().to_string(), "EUR");
//! assert_eq!(entry.direction, Direction::Debit);
//! assert_eq!(entry.remittance.as_deref(), Some("Eerste blad"));
//! assert_eq!(statement.check(), Ok(Verdict::Balanced));
//! # Ok::<(), lunarlight_statement::Error>(())
//! ```
//!
//! # What a reader promises
//!
//! - **It does not panic and it does not grow without bound.** A file is
//!   untrusted. Every reader holds it to [`Limits`], counts amounts with
//!   checked arithmetic, and answers anything it cannot read with an
//!   [`Error`].
//! - **It says where, never what.** An [`Error`] carries a line number or a
//!   limit and no content of the file, so it can be shown or logged as it
//!   is.
//! - **It adds nothing.** What a file does not state is `None`. Deciding
//!   what kind of payment an entry is, or tidying a narrative, is the
//!   application's work.
//!
//! The PHP extension and the TypeScript package answer the same cases,
//! in `vectors/statement/`.
//!
//! With the `problem` feature, which is off by default, an [`Error`] and an
//! [`Unbalanced`] explain themselves as a `lunarlight_problem::Problem`.

#![forbid(unsafe_code)]
// A reader of a stranger's file counts its lines, entries and amounts, and
// an overflow there panics in a debug build and wraps in a release one. Each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod amount;
pub mod camt;
mod check;
pub mod coda;
pub mod csv;
mod date;
mod error;
mod format;
mod limit;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod model;
mod money;
pub mod mt940;
pub mod paypal;
#[cfg(feature = "problem")]
mod problem;
#[cfg(test)]
mod tables;
#[cfg(test)]
mod testing;
mod text;

pub use check::{Unbalanced, Unchecked, Verdict};
pub use error::Error;
pub use format::{Format, NoSuchFormat, detect, read};
pub use limit::{Limits, NoSuchLimit, NotALimit, Options, YearOutOfReach};
pub use model::{Account, Balance, Counterparty, Direction, Entry, Period, Remark, Statement};
pub use money::{Currency, Money};

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own: what separates
// the cells of a profile's export, one a spreadsheet writes and
// `lunarlight-csv` reads.
pub use lunarlight_csv::Delimiter;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// a refused file into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
