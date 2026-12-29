//! Layer 2, engines: a browser driven over the Chrome `DevTools` Protocol or
//! `WebDriver` `BiDi` as state machines that do no I/O, and screenshots of a
//! page's marked elements and marked texts on top.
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
//!   closes the tab. It is written once, over a seam of a few things asked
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
//! # The texts of a page
//!
//! `Plan::texts` has each page looked through for the texts that carry a
//! name in the markers of `lunarlight-textmark`, so that a translator is
//! shown where on a page the text of a key is.
//!
//! One function, `FIND`, reads the text of the page, of its open shadow
//! roots and of its frames of the same origin, and the attributes a person
//! meets: `placeholder`, `title`, `aria-label`, `alt`, and what a button
//! of a form says.
//!
//! Each that is seen is captured with some of what is around it, with a
//! box drawn around it in the browser's top layer, which moves nothing and
//! which no dialog covers. One that is hidden, or cut off by what it is
//! in, is kept and not shot.
//!
//! What a run cannot look into is counted, `PassedOver`, so that no text in
//! it is taken for one the page does not show: the frames of another origin,
//! the closed shadow roots, which only the browser can tell of, and the
//! markers a page cut or changed.
//!
//! A text covered by another element is taken for seen: whether it is, a
//! layout does not say.
//!
//! # Before the pages
//!
//! `Plan::prepared_by` has `Step`s carried out first, once, in a tab of their
//! own: an address gone to, a field filled, an element clicked, an element or
//! an address waited for. A sign-in done so holds for each page by what the
//! browser keeps of it.
//!
//! Each step waits for its element to be there and shown, asked again
//! every tenth of a second, within the time a page has. The steps end by
//! waiting, since what a click begins is not done when the click is.
//!
//! A step that cannot be carried out ends the run as `Unprepared`, with
//! each page failed: a page shot without its sign-in is a picture of the
//! wrong page.
//!
//! What a field is filled with is a `Secret`, whatever it is. It is handed to
//! the page's field as an argument, is in the frame that does so and nowhere
//! else, and one that is bound to its hosts is refused with the plan where
//! the tab was last sent to another.
//!
//! The page is asked its origin in the same call: where it led elsewhere
//! than the steps say, it is told nothing, and the step fails as
//! `Reason::Elsewhere`.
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
//!   argument. The function's text is one constant, `SCRIPT`, as each other
//!   function a run calls in a page is: no text of a plan, a selector and a
//!   value included, is ever written into one.
//! - **Names.** An element's name is the value of its marker: letters,
//!   digits, `.`, `_` and `-`, no dot first, 64 bytes at most, and no
//!   other element's of its page, so a caller may keep a shot under it.
//! - **Rectangles.** Each is whole CSS pixels within a bound no layout
//!   reaches. An element nothing wide or high, or with nothing of it on
//!   the page, is kept with why it was not shot. Any other is cut to the
//!   part of it that is on the page.
//! - **Counts and sizes.** A plan names 256 pages at most, a page marks
//!   64 elements and shows 256 marked texts at most unless the plan says
//!   otherwise, a capture is 16,384 CSS pixels a side at most, with the page said to be truncated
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
//! whatever the page showed. So an `Address` is shown without its query, a
//! `Step` without the value it fills in, and a `Frame`, a `Page`, an
//! `Element` and a `Text` by the length of what they hold.
//!
//! An `Error` holds a reason and a number alone. With the `problem`
//! feature, which is off by default, an `Error` and a `Reason` explain
//! themselves as a `lunarlight_problem::Problem`.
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
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod page;
mod plan;
#[cfg(feature = "problem")]
mod problem;
mod scripts;
mod shots;
mod step;
mod text;
mod wire;

pub use driven::{CLOSE, Driven, Event};
pub use error::{Error, Reason};
pub use frame::{Frame, Limits, Message, read};
pub use page::{Element, Page, Skipped};
pub use plan::{
    Address, LEAST_SCALE, MARGIN, MARKER, MOST_COORDINATE, MOST_ELEMENTS, MOST_MARGIN, MOST_MARKER,
    MOST_NAME, MOST_PAGES, MOST_SCALE, MOST_SIDE, MOST_TEXTS, MOST_URL, Plan, Rect, SCALE,
    VIEWPORT, WITHIN, Wait, is_marker, is_name,
};
pub use scripts::{ACT, FIND, HIGHLIGHT, HOSTS};
pub use shots::{Effect, Failed, POLL, Shots, Unprepared};
pub use step::{MOST_SELECTOR, MOST_STEPS, Step};
pub use text::{PassedOver, Place, Text};
pub use wire::{Protocol, SCRIPT, WORLD};

#[cfg(test)]
mod tables;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why a
/// frame was not read, a plan not made or a page not shot into its reader's
/// language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
