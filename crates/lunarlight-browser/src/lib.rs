//! Layer 2, engines: a browser driven over the Chrome `DevTools` Protocol or
//! `WebDriver` `BiDi` as state machines that do no I/O, and screenshots of a
//! page's marked elements on top.
//!
//! A design review, a visual test and a manual's pictures all want the
//! same thing of a browser: this page, whole, and each of the parts
//! somebody marked, cut out. A browser does it, told over a WebSocket,
//! in one of two protocols, a command at a time; and whatever tells it
//! has to keep ids, sessions and tabs apart, wait for a page that may
//! never load, and trust nothing the page says of itself.
//!
//! Here that is answered once, with the WebSocket and the timer left to
//! the caller, so the same run is carried under tokio, in a Worker and in
//! a test that hands it frames.
//!
//! - `cdp`: the Chrome `DevTools` Protocol's frames, which Chrome, Chromium
//!   and Edge speak. A command is written with its id and the session it
//!   is for, and a reply, an error or an event is read. A page is tried by
//!   it as by a person: a key pressed, a text composed by an input method,
//!   and the role, name and states of each element as a screen reader is
//!   handed them.
//! - `bidi`: `WebDriver` `BiDi`'s frames, which Firefox speaks, and a driver
//!   of any browser. A command is written with its id, and a success, an
//!   error or an event is read.
//! - `Shots`: the run. For each page of a `Plan` it opens a tab of its
//!   own, sets the viewport and the device scale, goes to the page and
//!   waits for it as the plan says, measures the marked elements, captures
//!   the whole page and then each element with a clip of its own, and
//!   closes the tab. It is written once, over a seam of four things asked
//!   of a browser, and each protocol answers them its own way: the effects
//!   and the results are the same whichever is spoken.
//! - `Driven`: the run carried over a `lunarlight_socket::WebSockets`,
//!   every wait by the caller's `Clock` and `Timer`.
//!
//! Safari speaks neither protocol over a WebSocket of its own: it is
//! driven through `safaridriver`'s HTTP, which this crate does not speak.
//!
//! # How a run is driven
//!
//! A run is told the time with each call, and answers with the effects to
//! carry out, in their order: a frame to send, a page that was shot, a
//! page that failed with its reason, the end, and last, while it goes on,
//! the time to wait until. The caller hands over each text frame it
//! receives, calls `tick` at that time, and says so where the connection
//! ended. Nothing waits inside a run.
//!
//! # What a page is held to
//!
//! A page is loaded by the browser, and what it answers is a stranger's:
//!
//! - **Addresses.** A plan takes `http` and `https` addresses with a host
//!   and no login, read as a browser reads them, and no other scheme: no
//!   `file:`, no `chrome:`, no `javascript:`. The browser still loads
//!   whatever address it is given from wherever it runs, a server on its
//!   own network included, so a plan made from what a stranger wrote
//!   needs the browser itself kept from what it must not reach.
//! - **The marker.** It is an attribute's name of lower-case letters,
//!   digits and hyphens, and is handed to the measuring function as an
//!   argument. The function's text is one constant, `SCRIPT`.
//! - **Names.** An element's name is the value of its marker: letters,
//!   digits, `.`, `_` and `-`, no dot first, 64 bytes at most, and no
//!   other element's of its page, so a caller may keep a shot under it.
//! - **Rectangles.** Each is whole CSS pixels within a bound no layout
//!   reaches. An element nothing wide or high, or with nothing of it on
//!   the page, is kept with why it was not shot. Any other is cut to the
//!   part of it that is on the page.
//! - **Counts and sizes.** A plan names 256 pages at most, a page marks
//!   64 elements at most unless the plan says otherwise, a capture is
//!   16,384 CSS pixels a side at most, with the page said to be truncated
//!   where it is larger, and a frame is read within `Limits`.
//! - **Time.** A page has 30 seconds, unless the plan says otherwise, from
//!   its tab being asked for to its last capture.
//! - **Captures.** The browser crops. Each capture is read from strict
//!   base64 and held to begin as a PNG does; nothing else of it is read.
//!
//! A page that breaks one of these fails with a `Reason`, and the run goes
//! on to the next page in a new tab. A frame that cannot be read fails the
//! page the run is at, since it may have been the answer waited for.
//!
//! # What may be printed
//!
//! A page's address may hold a token in its query, and a shot shows
//! whatever the page showed. So an `Address` is shown without its query,
//! a `Frame`, a `Page` and an `Element` show the length of what they
//! hold, and an `Error` holds a reason and a number alone. With the
//! `problem` feature, which is off by default, an `Error` and a `Reason`
//! explain themselves as a `lunarlight_problem::Problem`.
//!
//! ```
//! use jiff::Timestamp;
//! use lunarlight_browser::{Effect, Plan, Protocol, Shots};
//!
//! let plan = Plan::new(["https://app.example/pricing?token=t-1"])?;
//! let mut shots = Shots::new(plan, Protocol::Cdp);
//! let effects = shots.start(Timestamp::UNIX_EPOCH);
//! let [Effect::Send(open), Effect::Wait(until)] = effects.as_slice() else { unreachable!() };
//! assert_eq!(
//!     open.as_str(),
//!     r#"{"id":1,"method":"Target.createTarget","params":{"url":"about:blank"}}"#
//! );
//! // The page has thirty seconds.
//! assert_eq!(until.as_second(), 30);
//! assert!(!format!("{shots:?}").contains("t-1"));
//! # Ok::<(), lunarlight_browser::Error>(())
//! ```

#![forbid(unsafe_code)]
// A run counts ids, pixels and pages, and an overflow there panics in a
// debug build and wraps in a release one. Each sum is checked or
// saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

pub mod bidi;
pub mod cdp;
mod driven;
mod error;
mod frame;
mod page;
mod plan;
#[cfg(feature = "problem")]
mod problem;
mod shots;
mod wire;

pub use driven::{CLOSE, Driven, Event};
pub use error::{Error, Reason};
pub use frame::{Frame, Limits, Message, read};
pub use page::{Element, Page, Skipped};
pub use plan::{
    Address, LEAST_SCALE, MARKER, MOST_COORDINATE, MOST_ELEMENTS, MOST_MARKER, MOST_NAME,
    MOST_PAGES, MOST_SCALE, MOST_SIDE, MOST_URL, Plan, Rect, SCALE, VIEWPORT, WITHIN, Wait,
    is_marker, is_name,
};
pub use shots::{Effect, Failed, Shots};
pub use wire::{Protocol, SCRIPT, WORLD};

#[cfg(test)]
mod tables;
