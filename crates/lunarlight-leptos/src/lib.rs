//! Layer 2, engines, runtime adapter: the engines of shortcuts and of a
//! page's parts in an application of Leptos.
//!
//! The engines are values, so an application keeps each in a signal of its
//! own and reads it as it reads any other: its help page follows a shortcut
//! that was given other keys, and a row follows its list. What is left to
//! join is time. A listener ends, a scope closes and a wait is dropped when
//! the part of the page that asked for it is taken away, which Leptos tells
//! an owner's cleanups.
//!
//! - `use_shortcuts` answers the presses on a target by the list in a
//!   signal, for as long as the owner that called it lives. A page that has
//!   nothing to do for one at that moment answers `Acted::Declined`, and the
//!   browser has the key.
//! - `use_scope` opens a scope for as long: a dialog calls it, and its
//!   shortcuts hold while it is shown.
//! - `use_asking` waits for a person who types to pause, and says which
//!   question to ask.
//! - `use_unsaved` guards a text that is not saved, and has the browser ask
//!   before the tab closes only while there is one.
//!
//! What needs no time, the attributes of a row or where the focus goes, is
//! asked of `lunarlight-parts` and `lunarlight-dom` as they are.
//!
//! ```ignore
//! let shortcuts = RwSignal::new_local(Shortcuts::new(on, 1_000, scopes, listed)?);
//! use_shortcuts(&window(), shortcuts, move |does| handle(does))?;
//!
//! // In the component of a dialog:
//! use_scope(shortcuts, "dialog");
//! ```
//!
//! # Which Leptos
//!
//! It is written over `reactive_graph` 0.2, the crate of signals, effects
//! and owners that Leptos 0.8 is built on and re-exports, so a signal of the
//! one is a signal of the other. It names that crate and not `leptos`: what
//! it asks of the framework is there, and an application takes nothing it
//! has not.
//!
//! It exists on `wasm32-unknown-unknown`, beside the page: anywhere else
//! this crate is empty.

#![forbid(unsafe_code)]
#![deny(clippy::arithmetic_side_effects)]

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod keys;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod typed;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod unsaved;

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use keys::{Acted, use_scope, use_shortcuts};
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use typed::use_asking;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use unsaved::{Unsaved, use_unsaved};
