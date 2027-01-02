//! Layer 2, engines: what the parts of a page do for a person who has no
//! mouse, or does not see them. It has no look.
//!
//! A list, a dialog, tabs and a field are written anew in each application,
//! and each time the same is forgotten: the focus that falls to the top of
//! the page with the row that had it, the arrow that goes the wrong way in
//! Arabic, the error that is seen beside a field and never read. The rules
//! are the ARIA Authoring Practices Guide's and WCAG 2.2's, and are here
//! once:
//!
//! - [`List`]: rows walked by keys with one tab stop, a few or a hundred
//!   thousand, of which only those near the view are drawn. A [`Mark`] of it
//!   is where a person was, for a list made anew when they come back. A step
//!   past an end is said, rows that hold links keep them links, and Shift
//!   chooses the rows it walks over.
//! - [`Plan`]: where the focus goes after an action, and where when that
//!   place is gone.
//! - [`Dialog`], [`Tabs`], [`Notices`] and [`Field`].
//! - [`Writing`]: the language and the direction of one element's text.
//! - [`Asking`]: an answer asked for while a person types.
//! - [`Leaving`]: one guard over every way out of a page that is not saved.
//! - [`Copying`]: why a text is not on the clipboard, and [`ByHand`], how it is
//!   selected instead.
//! - [`Shelf`]: the values a page keeps in a browser's storage, each within
//!   its bounds, and never one whose name names a credential.
//!
//! ```
//! use lunarlight_parts::{Key, List, Role, View, Walked};
//!
//! # fn main() -> Result<(), lunarlight_parts::Error> {
//! let rows = (0..5_000).map(|row| format!("row-{row}")).collect();
//! let mut list = List::new("messages", Role::Listbox, rows, 20)?;
//!
//! // Only what is near the view is drawn.
//! let view = View { top: 40_000, height: 600, beyond: 100 };
//! let drawn = list.draw(&view);
//! assert_eq!((drawn.first, drawn.end), (1_995, 2_036));
//!
//! // A key answers where the focus goes.
//! list.go("row-2000");
//! let walked = list.press(Key::Down, view.height);
//! let moved = walked.and_then(Walked::moved);
//! assert_eq!(moved.map(|to| to.id), Some("messages-row-2001".to_owned()));
//!
//! // The row that has the focus is taken away, and its neighbour gets it.
//! let mut left = list.keys().to_vec();
//! left.retain(|key| key != "row-2001");
//! let changed = list.change(left, view.top)?;
//! assert_eq!(changed.moved.map(|to| to.key), Some("row-2002".to_owned()));
//!
//! // The page is left and come back to, and the list is made anew.
//! let mark = list.mark(&view);
//! let mut anew = List::new("messages", Role::Listbox, list.keys().to_vec(), 20)?;
//! let back = anew.resume(&mark, view.height);
//! assert_eq!((back.top, anew.active()), (view.top, Some("row-2002")));
//! # Ok(())
//! # }
//! ```
//!
//! # Values in, values out
//!
//! The engine names no browser and no framework, and reads no clock. It is
//! handed a [`Key`], a scroll place, a height or a moment, and answers which
//! row is active, what has the focus and which [`Attribute`]s an element is
//! to have. An attribute with no value is one the element is to lose, so
//! whoever puts them on remembers nothing.
//!
//! # The browser's own element first
//!
//! Where HTML has an element that does the job, it is used and not written
//! again: `<dialog>` with `showModal`, which makes the rest of the page
//! `inert`, `<label>`, `<button>` for a tab, and `required`. What is here is
//! what they leave: names, places of the focus, and the parts HTML has none
//! for.
//!
//! # How it is styled
//!
//! By what it says, which is there for everyone: `[aria-selected="true"]`,
//! `[role="tab"]`, `[aria-invalid="true"]`, `:focus-visible`, `[hidden]`,
//! `dialog::backdrop`. It adds no class. What a style may not do is take the
//! outline of the focus away, or show by colour alone what an attribute says.
//!
//! The answers are in `vectors/parts/`, for every implementation that reads
//! them.

#![forbid(unsafe_code)]
// A height and a moment are a caller's numbers, and an overflow panics in a
// debug build and wraps in a release one, so each sum is saturating.
#![deny(clippy::arithmetic_side_effects)]

mod asking;
mod attribute;
mod copying;
mod dialog;
mod error;
mod field;
mod heights;
mod keeping;
mod leaving;
mod list;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod notice;
mod plan;
#[cfg(feature = "problem")]
mod problem;
mod step;
mod tabs;
mod writing;

#[cfg(test)]
mod tables;
#[cfg(test)]
mod tests;

pub use asking::{Asking, Does, State};
pub use attribute::{Attribute, id};
pub use copying::{ByHand, Copying, Uncopied};
pub use dialog::{Dialog, Name};
pub use error::{Error, Kind};
pub use field::Field;
pub use keeping::{Area, MOST_KEPT, MOST_NAME, MOST_PREFIX, Shelf, Unkept};
pub use leaving::{Leave, Leaving, Way};
pub use list::{
    Changed, Drawn, Focus, List, MOST_DRAWN, MOST_HEIGHT, MOST_ROWS, Mark, Move, Role, View, Walked,
};
pub use notice::{Notices, Urgency};
pub use plan::Plan;
pub use step::{Axis, Edge, Key, Pressed, Step};
pub use tabs::{Activation, Tabs, Turn};
pub use writing::Writing;

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own.
/// The way a text runs, `lunarlight-unicode`'s, which `lunarlight-locale`
/// answers for a language.
pub use lunarlight_unicode::Direction;
