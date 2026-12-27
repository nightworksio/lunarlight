//! Layer 2, engines: the keyboard shortcuts of an application, as one list
//! of typed values.
//!
//! Shortcuts written where they are used, a listener here and a listener
//! there, clash without anyone noticing, act while a person types a name,
//! and are found by nobody. Here an application lists all of them in one
//! place, and the list answers each press of a key:
//!
//! - A [`Shortcut`] says its [`Keys`], what it does, in the application's
//!   own type, and the [`Scope`] it holds in, such as an open dialog.
//! - [`Shortcuts::new`] refuses a list in which two shortcuts of a scope
//!   clash, or one takes a key it may not have.
//! - [`Shortcuts::press`] answers a [`Press`]: what to do, and whether the
//!   browser may have the key.
//! - [`Shortcuts::help`] writes the whole list as each platform writes
//!   keys, with the names a screen reader says.
//!
//! ```
//! use lunarlight_shortcuts::{
//!     Answer, Keys, Modifier, Platform, Press, Scope, Shortcut, Shortcuts, Way,
//! };
//!
//! # fn main() -> Result<(), lunarlight_shortcuts::Error> {
//! #[derive(Debug, Clone, Copy, PartialEq)]
//! enum Does {
//!     Save,
//!     GoHome,
//! }
//!
//! let mut shortcuts = Shortcuts::new(
//!     Platform::Apple,
//!     1_000,
//!     vec![Scope::over("page"), Scope::alone("dialog")],
//!     vec![
//!         Shortcut::new(Does::Save, "Save", "page", Keys::read("Primary+s")?).takes_over(),
//!         Shortcut::new(Does::GoHome, "Go home", "page", Keys::read("g h")?)
//!             .character(Way::Setting),
//!     ],
//! )?;
//!
//! let save = Press::new("s", "KeyS").holding(Modifier::Meta);
//! assert_eq!(shortcuts.press(&save, 0), Answer::Act(Does::Save));
//! assert_eq!(shortcuts.press(&Press::new("g", "KeyG"), 10), Answer::Begun);
//! assert_eq!(shortcuts.press(&Press::new("h", "KeyH"), 20), Answer::Act(Does::GoHome));
//! # Ok(())
//! # }
//! ```
//!
//! # What a key is
//!
//! A key is matched by what it writes ([`Key::Written`]) or by where it is
//! ([`Key::Placed`]), and the application says which. A letter that stands
//! for a word, `s` for save, is matched by what it writes, so that it is
//! under the key that shows an S on every keyboard. Keys chosen for where
//! the fingers are, such as W, A, S and D, are matched by their place.
//!
//! A keyboard that writes another script writes no `s` at all: a shortcut
//! that is to hold there too is given a second set of keys, by place, with
//! [`Shortcut::or`].
//!
//! [`Modifier::Primary`] is the platform's own modifier: Command on an
//! Apple keyboard and Control on any other.
//!
//! # What is not taken in silence
//!
//! [`keeper`] says who else uses a stroke. One the system or a screen
//! reader keeps is refused. One a browser uses, such as `Primary+s`, is
//! refused until the shortcut says that it [takes it
//! over](Shortcut::takes_over).
//!
//! A shortcut of letters, digits, punctuation or symbols alone is one a
//! person who speaks to their computer sets off by talking. WCAG 2.2, 2.1.4
//! (Character Key Shortcuts), asks that it can be turned off or given other
//! keys, or that it holds only while its part of the page has the focus.
//! Such a shortcut is refused until it says which [`Way`] it keeps that,
//! and [`Shortcuts::turn`] and [`Shortcuts::remap`] are there to offer.
//!
//! # While a text is typed
//!
//! In a field a shortcut holds where its first stroke carries a modifier,
//! and is silent where it does not, unless it says otherwise ([`Typing`]).
//! A `<select>` keeps the arrows whatever is held with them, since Alt with
//! one opens it ([`Input`]). While an input method composes nothing acts at
//! all.
//!
//! The engine names no browser and no framework, and reads no clock: a
//! press and its moment are handed in. The answers are in
//! `vectors/shortcuts/`, for every implementation that reads them.

#![forbid(unsafe_code)]
// A sum of moments is a caller's number, and an overflow panics in a debug
// build and wraps in a release one, so each is saturating.
#![deny(clippy::arithmetic_side_effects)]

mod error;
mod field;
mod kept;
mod platform;
mod press;
#[cfg(feature = "problem")]
mod problem;
mod registry;
mod shortcut;
mod stroke;
mod written;

#[cfg(test)]
mod tables;
#[cfg(test)]
mod tests;

pub use error::{Error, Kind};
pub use field::Input;
pub use kept::{Keeper, keeper};
pub use platform::Platform;
pub use press::Press;
pub use registry::{Answer, MOST_SHORTCUTS, Shortcuts};
pub use shortcut::{Scope, Shortcut, Typing, Way};
pub use stroke::{Key, Keys, MOST_STROKES, Modifier, Stroke};
pub use written::{Help, Written, english, written};
