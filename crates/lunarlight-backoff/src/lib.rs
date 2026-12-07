//! Layer 1, values: how long to wait before trying again, and how a wait
//! is spread at random.
//!
//! A client that failed tries again, and each that tries again at once
//! makes the failure worse: a service that is struggling is asked as often
//! as it can answer, and clients that failed together, because the service
//! they share went down, all ask again together. Waiting longer each time,
//! and moving each wait by a random share, answers both. A request sent
//! again and a connection opened again are the same problem, so the rule
//! is written once here, and every language works it out alike.
//!
//! # What is here
//!
//! - [`Backoff`], a wait that doubles from a first to a longest, spread,
//!   where it is jittered, between half of it and all of it.
//! - [`Jitter`], a wait moved by a share of it either way.
//! - [`draw`], two random bytes read as a big-endian number, the draw every
//!   spread is worked out from, and [`share`], the part of a wait a draw
//!   is.
//!
//! Every wait is worked out in whole milliseconds from a draw of 16 bits,
//! so the same draw gives the same wait in every language. A draw that
//! cannot be made leaves a wait as it was: a spread only keeps clients
//! apart, and a client is not stopped for want of randomness.
//!
//! ```
//! use std::time::Duration;
//!
//! use lunarlight_backoff::{Backoff, Jitter, draw};
//! use lunarlight_testkit::FakeRandom;
//!
//! let random = FakeRandom::of([0x80, 0x00]);
//! let drawn = draw(&random);
//! assert_eq!(drawn, Some(32_768));
//! assert_eq!(Backoff::STANDARD.wait(2, drawn), Duration::from_secs(3));
//! assert_eq!(Jitter::TENTH.spread(Duration::from_secs(4), 0), Duration::from_millis(3_600));
//! ```

#![forbid(unsafe_code)]
// A wait is counted in milliseconds and doubled, and an overflow panics in
// a debug build and wraps in a release one. Each sum is checked or
// saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod backoff;
mod draw;
mod jitter;

pub use backoff::Backoff;
pub use draw::{draw, share};
pub use jitter::Jitter;
