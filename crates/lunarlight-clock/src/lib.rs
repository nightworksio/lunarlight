//! Layer 0, base: the ports a component reads the time and waits through.
//!
//! A component that asks the operating system for the time cannot be tested
//! at a chosen instant, and cannot run where there is no operating system to
//! ask, as in a Worker. So the time is handed in through [`Clock`]. Waiting is
//! a separate port, [`Timer`], because most components only read the time, and
//! one that never sleeps should not need a host that can.
//!
//! # What is here, and what is not
//!
//! - [`Clock`] and [`Timer`], the two ports, and [`DynTimer`], which is
//!   `Timer` as a trait object for the caller that chooses one at run time.
//! - [`whole_second`], the whole second an instant is in, rounded down on
//!   either side of 1970, as a time written in whole seconds counts it, and
//!   [`whole_seconds`], the whole seconds a duration lasts, as such a time
//!   adds them.
//! - [`later`], the instant a wait from now ends at, held to the last
//!   instant there is, and [`wait_until`], the wait a timer makes until
//!   such an instant comes by a clock, which never ends where there is none.
//! - [`Timeout`], how long something is waited for: more than no time, and
//!   held to a ceiling where the one who waits has one, as [`NoTimeout`]
//!   refuses it otherwise, and told in whole milliseconds rounded up, so a
//!   timer or a setting is never told one of none. Each adapter that waits
//!   holds its work to one; the wait itself is the adapter's.
//! - [`MESSAGES`], the crate's catalog, in which `NoTimeout` says why a
//!   timeout could not be made, its ceiling an argument.
//! - [`SystemClock`], the host's own clock. It is the one thing in this crate
//!   that reaches outside the process, which is why the crate carries a
//!   `clippy.toml` of its own.
//! - No timer. Waiting without blocking the thread needs an executor's timer
//!   wheel, the host's `setTimeout` or `wasi:clocks`, and each of those
//!   belongs to a runtime this crate does not name. The application's adapter
//!   implements [`Timer`] over the one it runs on, in a few lines.
//! - No fakes. A clock that stands still, `StoppedClock`, and a timer that never
//!   waits, `StoppedTimer`, are in `lunarlight-testkit`. The TypeScript
//!   package carries its own of the same names, as there is no TypeScript
//!   testkit.
//!
//! # `SystemClock` on wasm32
//!
//! `wasm32-wasip2` has a clock, and `SystemClock` reads it there as it does
//! natively. `wasm32-unknown-unknown` has none: the standard library's
//! `SystemTime::now` panics on it.
//!
//! So on that target `SystemClock` does not exist unless the `js` feature is
//! on, and with it on the time is read from the JavaScript host's
//! `Date.now()`. A component built for that target without the feature
//! fails to compile where it names `SystemClock`, rather than panicking the
//! first time it asks for the time. The ports themselves are on every
//! target.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod clock;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod second;
#[cfg(any(
    not(all(target_family = "wasm", target_os = "unknown")),
    feature = "js"
))]
mod system;
#[cfg(test)]
mod testing;
mod timeout;
mod timer;
mod until;

pub use clock::Clock;
// What a clock answers, so a clock is written without naming jiff.
pub use jiff::Timestamp;
pub use lunarlight_port::Boxed;
pub use second::{whole_second, whole_seconds};
#[cfg(any(
    not(all(target_family = "wasm", target_os = "unknown")),
    feature = "js"
))]
pub use system::SystemClock;
pub use timeout::{NoTimeout, Timeout};
pub use timer::{DynTimer, Timer};
pub use until::{later, wait_until};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why a
/// timeout could not be made into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
