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
