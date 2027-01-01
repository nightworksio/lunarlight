//! Layer 3, edges, adapter: the key-value port over a Fastly KV store.
//!
//! # Warning: overwrite protection is not proven
//!
//! A [`Kv`](lunarlight_store::Kv) promises that of several writers that expect the
//! same versionstamp, one wins. **Here that rests on Fastly's documentation alone.**
//! Where a lost write would cost money or access, choose another store.
//!
//! - **What Fastly promises.** A write can name the generation of the item it
//!   replaces, and "should not be performed unless the current generation marker for
//!   that key matches". Fastly does not say that the check and the write are one step.
//! - **What its local runtime does.** Viceroy 0.23.0 checks, and then writes, as two
//!   steps. Of 2000 increments by 32 clients it lost 10 and reported every one as
//!   written. Of 300 keys that 16 clients each tried to make, 8 did not have exactly
//!   one winner. Do not trust a race there.
//! - **Reads may be stale.** Fastly calls its stores eventually consistent, so a
//!   [`get`](lunarlight_store::Kv::get) can answer what was there before the last
//!   write. So a [`FastlyKv`] is not [`Current`](lunarlight_store::Current), and
//!   what signs people in or runs workflows does not take it.
//! - **One write per second to each key.** Fastly refuses more, and the answer is
//!   [`FailedKind::Unavailable`](lunarlight_store::FailedKind::Unavailable): wait a second and
//!   try again. Nothing here tries again for you.
//!
//! `tests/service.rs` checks the promise on a real service, and says how to run it.
//! CI runs it in Viceroy, its writers one at a time: that proves what the adapter does
//! against a store, and not the race.
//!
//! # What is here
//!
//! [`FastlyKv`] is the store, over anything that has [`Items`]. `Fastly`, which exists
//! only where a Compute service runs (`wasm32-wasip1`), is a store of Fastly's, here
//! with the host's generator, which `lunarlight-rand` has with its `system` feature:
//!
//! ```ignore
//! let store = Fastly::open("sessions")?;
//! let kv = FastlyKv::overwrite_protection_unproven(store, SystemRandom);
//! ```
//!
//! A deleted key stays in the store for a day as an empty item, because Fastly has no
//! delete that names a generation: [`FastlyKv::remembering`] sets another time. Values
//! stay until they are deleted.
//!
//! A key of 341 bytes is kept whatever its parts hold, and not one of the 512 most stores
//! keep: Fastly names an item in 1024 bytes, and a byte of a key may be written as three. A
//! longer key is kept where its name fits.
//!
//! A page of the keys under a prefix is cut from the names of the items there, in the
//! order of the keys' parts, each compared byte by byte, as Fastly promises no order
//! of its own.
//!
//! The names are listed whole for each page, and the items of its own keys alone are
//! read. One that was deleted takes its place on the page and is left out, so a page
//! may hold fewer keys than it was asked for, and none.
//!
//! A store that another program writes is read in its own [`Layout`], which
//! [`FastlyKv::laid_out`] takes: the item at a key named by its parts joined with a
//! character, the versionstamp the generation Fastly gives each write, and another
//! text as the metadata of a deleted item. Every error names the store it is of.
//!
//! A store whose versionstamps are generations draws nothing, so
//! [`FastlyKv::generations_overwrite_protection_unproven`] makes one with no
//! generator: no `Random` is asked for, and no layout whose versionstamps are
//! drawn is taken.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

#[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
mod fastly;
mod items;
mod key;
mod kv;
mod layout;

#[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
pub use crate::fastly::Fastly;
pub use items::{Item, Items, Write};
pub use kv::FastlyKv;
pub use layout::{Layout, Names, Stamps};

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own.
pub use lunarlight_rand::Undrawn;
