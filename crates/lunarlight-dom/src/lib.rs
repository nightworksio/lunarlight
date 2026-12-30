//! Layer 2, engines, runtime adapter: a browser's page, for the engines of
//! shortcuts and of a page's parts.
//!
//! `lunarlight-shortcuts` and `lunarlight-parts` read values and answer
//! values. This crate reads those values from the page, and does to the page
//! what is answered. It decides nothing itself and names no framework, so an
//! application that uses one, or none, puts the same calls where it likes.
//!
//! For the shortcuts:
//!
//! - `platform` says which keyboard the person is at.
//! - `press` reads one `KeyboardEvent`, with whether a text is typed where it
//!   was pressed, inside a shadow root too.
//! - `listen` asks for the answer to each press on a target, and says what
//!   is to be done. The `Listener` it answers listens until it is dropped.
//!
//! ```ignore
//! let window = web_sys::window().ok_or("no window")?;
//! let on = lunarlight_dom::platform(&window.navigator());
//! let shortcuts = Rc::new(RefCell::new(Shortcuts::new(on, 1_000, scopes, listed)?));
//! let answering = Rc::clone(&shortcuts);
//! let listener = lunarlight_dom::listen(
//!     &window,
//!     move |press, now_ms| answering.borrow_mut().press(press, now_ms),
//!     move |does| app.handle(does),
//! )?;
//! ```
//!
//! An event another listener has kept from the browser already is that
//! listener's, and is passed over: a part of the page that uses a key of
//! its own wins over the page's shortcuts.
//!
//! For the parts:
//!
//! - `dress` gives an element its attributes, and takes from it those it is
//!   to lose.
//! - `pressed` reads the key a part may answer, with Shift or alone, and
//!   `direction` the way the part is shown.
//! - `view`, `height` and `scroll` are for a list that draws only the rows
//!   near its view. `mark_value` and `mark_of` are where a person was in
//!   one, as an object the browser keeps until they come back.
//! - `open` and `closed` are for a `<dialog>`, and `settle` puts the focus
//!   where a plan says after any other action. `Waited` tells whether the
//!   focus is still the page's to move once content has come that it was to
//!   go to. `settle_drawn` moves it once what was just drawn is there, at the
//!   browser's next frame, and `Drawn` does anything else then.
//! - `say` has a notice read aloud. `moment` reads an event's time, and
//!   `Timer` waits for a person to pause.
//! - `ask_before_closing` and `stay` hold a page whose text is not saved.
//! - `push` puts an address in the address bar as a place to go back to,
//!   and `replace` puts one in place of the address that is there.
//! - `copy` puts a text on the clipboard and answers why where it did not, with
//!   a field's text selected for the person to copy, which `select` does alone.
//! - `storage`, `keep`, `kept`, `forget` and `names` hold the values of a
//!   `Shelf` in the browser's storage, and answer why where they cannot.
//! - `moment_in` and `language_in` write a moment and a language's name in
//!   the reader's words, which `languages` says, by the browser's own `Intl`.
//!
//! What only a browser does, such as moving the focus by Tab, is asked of
//! one: `.github/scripts/page.sh` opens the page in `examples/` in Chrome. A
//! person tries the same page with a screen reader.
//!
//! It exists on `wasm32-unknown-unknown`, beside the page: anywhere else
//! this crate is empty.

#![forbid(unsafe_code)]
#![deny(clippy::arithmetic_side_effects)]

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod copying;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod drawn;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod keeping;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod keys;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod listener;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod mark;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod page;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod timer;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod words;

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use copying::{NotCopied, copy, select};
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use drawn::{Drawn, settle_drawn};
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use keeping::{forget, keep, kept, names, storage};
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use keys::{listen, moment, platform, press};
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use listener::Listener;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use mark::{mark_of, mark_value};
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use page::{
    Waited, ask_before_closing, closed, direction, dress, height, open, pressed, push, replace,
    say, scroll, settle, stay, view,
};
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use timer::Timer;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use words::{Length, language_in, languages, moment_in};
