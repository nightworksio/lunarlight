//! Layer 3, edges, runtime adapter: what the backends over Postgres read
//! alike.
//!
//! A backend over Postgres names this crate for which of the server's
//! errors may work later, how an error is worded and kept, how many
//! parameters a statement has, the refusal of a column of a type no value
//! holds, and the longest timeout. Each is `lunarlight-store`'s, in its
//! `postgres` module, and is handed on here under a name of its own.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

pub use lunarlight_store::postgres::{
    MAY_WORK_LATER, MOST_TIMEOUT, MOST_TIMEOUT_SIGNED, QUOTED, Quoting, Reported, bound, checked,
    may_work_later, named, quoted, told, typed, uncontrolled,
};
