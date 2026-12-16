//! Layer 0, base: how long to wait before trying again, how a wait is
//! spread at random, when to stop asking a service that keeps failing, and
//! how fast requests may come.
//!
//! A client that failed tries again, and each that tries again at once
//! makes the failure worse: a service that is struggling is asked as often
//! as it can answer, and clients that failed together, because the service
//! they share went down, all ask again together.
//!
//! Waiting longer each time, and moving each wait by a random share, answers
//! both. A request sent again and a connection opened again are the same
//! problem, so the rule is written once here, and every language works it
//! out alike.
//!
//! # What is here
//!
//! - [`Backoff`], a wait that doubles from a first to a longest, spread,
//!   where it is jittered, between half of it and all of it.
//! - [`Jitter`], a wait moved by a share of it either way.
//! - [`share`], the part of a wait a draw is.
//! - [`Breaker`], a circuit breaker: a plain value a store can hold, which
//!   opens after a [`Trip`]'s failures in a row, pauses for its `Backoff`'s
//!   waits, and lets one request at a time through as a trial once a pause
//!   is over, each answered with its [`Outcome`]. A failure about the
//!   [`Target`] counted last is not counted again, and a refusal for a rate
//!   limit opens it at once.
//! - [`Bucket`], a token bucket of a [`Rate`]: a plain value a store can
//!   hold, which lets a burst of requests through at once and one more
//!   each interval, and says of a request it refuses how long until it
//!   would be let through, as [`Taken`]. It is kept as one instant, when
//!   it is full again, so processes that share no memory share one bucket
//!   through a store.
//!
//! Every wait is worked out in whole milliseconds from a draw of 16 bits,
//! so the same draw gives the same wait in every language. The draw is the
//! caller's: two random bytes read as a big-endian number, as
//! `lunarlight-rand`'s `draw` takes them, so the rule itself needs no
//! source and names no other component.
//!
//! A draw that cannot be made leaves a wait as it was: a spread only keeps
//! clients apart, and a client is not stopped for want of randomness.
//!
//! A breaker and a bucket read no clock: each call is handed the time, in
//! every language, and each is kept as the same JSON in each, so processes
//! in different languages can keep one in one store.
//!
//! Each instant is kept in whole milliseconds since 1970, as [`instant_ms`]
//! writes a timestamp and [`at_ms`] reads one back, for a crate that keeps
//! an instant of its own beside them.
//!
//! ```
//! use std::time::Duration;
//!
//! use lunarlight_backoff::{Backoff, Jitter};
//!
//! assert_eq!(Backoff::STANDARD.wait(2, Some(32_768)), Duration::from_secs(3));
//! assert_eq!(Backoff::STANDARD.wait(2, None), Duration::from_secs(4));
//! assert_eq!(Jitter::TENTH.spread(Duration::from_secs(4), 0), Duration::from_millis(3_600));
//! ```

#![forbid(unsafe_code)]
// A wait is counted in milliseconds and doubled, and an overflow panics in
// a debug build and wraps in a release one. Each sum is checked or
// saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod backoff;
mod breaker;
mod bucket;
mod draw;
mod jitter;
#[cfg(test)]
mod tables;
mod target;
mod trip;

pub use backoff::Backoff;
pub use breaker::{Admission, AdmissionKind, Breaker, MOST_INSTANT_MS, Outcome, at_ms, instant_ms};
pub use bucket::{Bucket, Rate, Taken};
pub use draw::share;
pub use jitter::Jitter;
pub use target::Target;
pub use trip::Trip;
