//! Layer 3, edges, runtime adapter: what the backends over SQLite read
//! alike.
//!
//! A backend over SQLite names this crate for which result codes may work
//! later and which speak of the table alone, the messages that quote a
//! statement's own text, a statement held to being one, a statement's own
//! count of rows, and the refusal of a fraction. Each is
//! `lunarlight-store`'s, in its `sqlite` module, and is handed on here
//! under a name of its own.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

pub use lunarlight_store::sqlite::{
    Code, MAY_WORK_LATER, OF_THE_TABLE, changed, checked, fraction, may_work_later,
    may_work_later_named, may_work_later_said, moved, of_the_table, of_the_table_named,
    of_the_table_said, own_changes, quotes_the_text,
};
