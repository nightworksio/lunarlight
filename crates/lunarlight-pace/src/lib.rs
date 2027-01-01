//! Layer 3, edges: how fast and how many outbound requests may go, and
//! which are sent again.
//!
//! A run that probes a service sends as fast as its loop turns, and a loop
//! that goes wrong sends without end. [`Pace`] holds the requests of a run
//! to a [`Rate`], and refuses them once its [`Budget`] is spent, in front
//! of any [`Http`](lunarlight_http::Http).
//!
//! [`AtOnce`] holds them to so many under way at once, [`Retrying`] sends
//! one again where it failed in a way that may pass, and [`Breaking`] stops
//! asking a service that keeps failing. Where a request may go is the
//! egress policy's to say; these say how fast, how many and how often.
//!
//! What is here:
//!
//! - [`Pace`], [`AtOnce`], [`Retrying`] and [`Breaking`], each of which
//!   wraps any `Http` and is one itself, so it is a `DynHttp` too. A
//!   `Retrying` holds a [`NoClock`] in place of a clock where its host
//!   sets no deadline, and then a deadline cannot be set on it.
//! - [`Rate`], a token bucket, and [`Budget`], the most a run may send and
//!   read, with [`Spent`] for the limit a refused request met.
//! - [`Allowance`], what a run may spend in a [`Currency`] the caller names,
//!   tokens, characters, requests or bytes, reserved at an estimate before
//!   a piece of work starts and settled to what it came to, with
//!   [`Overdrawn`] for a piece of work it cannot pay for. A text is
//!   counted in the [`Measure`] its limit counts in.
//! - [`Retry`], how many attempts in all and after how long a request is sent,
//!   [`Hint`], where a service names in its answer's body how long to
//!   wait or that it refused for its rate limit, and [`Jitter`], how far a
//!   wait the sender chose is moved at random. A refusal for the rate limit
//!   is waited for as long as it names, and where it names nothing, a
//!   `429` is not sent again and a refusal in the body is backed off as a
//!   failure of the server's own is. [`Heard`] is what a sending came to
//!   for a caller whose client is not an `Http`: a status and headers, or
//!   how nothing answered, which a `Retry` decides over as it does over a
//!   `Response`. A [`Decision`] is what [`Retrying`] asks, `Retry` unless
//!   the caller gives a rule of its own, which answers a [`Wait`] the
//!   answer named or the sender chose.
//! - [`Breaker`] and [`Trip`], `lunarlight-backoff`'s circuit breaker, which
//!   [`Breaking`] keeps through a [`Kept`]: in memory with [`Held`], or in
//!   whatever store the caller's processes share. [`outcome`] says what an
//!   answer is to it, and [`Tripped`] why it refused a request; a breaker
//!   whose store fails refuses every request.
//! - [`Gate`], what [`AtOnce`] holds: so many through at once, the rest
//!   waiting their turn in the order they came, and with room for one, a
//!   lock held across an `await` for work that has no runtime to lend it
//!   one. [`Entering`] waits for room, and [`Inside`] holds it.
//! - [`Failure`], why a piece of work was not done and whether trying again
//!   may do it: what a queue's handler and a workflow's step answer, made
//!   of a reason or, by [`Failure::answered`], of the answer to a request
//!   as a `Retry` would decide it. [`Tries`], how many times work is tried
//!   and how far apart, says how long it waits before it is tried again,
//!   or the [`GivenUp`] that says why it is not, so that whatever tries
//!   work again does so by one rule, each with its own standard tries.
//!
//! With the `problem` feature, which is off by default, a [`Spent`], an
//! [`Overdrawn`], a [`Tripped`], a [`KeptError`] and a [`Failure`] explain
//! themselves as a `lunarlight_problem::Problem`.
//!
//! # With the egress policy
//!
//! The two do not name each other. Put the pace inside the policy, as
//! `Egress::new(Pace::new(client, clock, timer, rate, budget), resolver,
//! policy)`: then each hop of a redirect waits its turn and counts, as
//! every request on the wire does, and a request the policy refuses spends
//! nothing.
//!
//! # In which order
//!
//! A request that is sent again is sent through the rest each time, so
//! [`Retrying`] goes outside: `Retrying::new(Breaking::new(AtOnce::new(
//! Egress::new(Pace::new(client, …), resolver, policy), most), clock, kept,
//! trip), clock, timer, retry)`.
//!
//! Each sending is then let through or refused by the breaker and counted
//! by it, takes a place, is checked by the policy, waits its turn and counts
//! against the budget. A request waiting to be sent again holds no place,
//! and one the breaker refuses takes none and spends nothing.
//!
//! # A pace per host
//!
//! One pace keeps one bucket and one budget. A run that is to be polite to
//! each host apart keeps a pace per host, each around a borrowed pace that
//! holds the run's budget and no rate, so the budget is spent across all of
//! them. Which host a request is for is the caller's to read, with the URL
//! reader its policy uses, so that the two cannot disagree.
//!
//! # Example
//!
//! ```
//! use std::time::Duration;
//!
//! use lunarlight_http::{Headers, Http, Method, Request, Response, UnansweredKind};
//! use lunarlight_pace::{Budget, Pace, Rate, Spent};
//! use lunarlight_testkit::{ScriptedHttp, StoppedClock, StoppedTimer};
//!
//! # lunarlight_testkit::StoppedTimer::default().ran(async {
//! let notes = "https://api.example/notes";
//! let answer = || Response::new(200, Headers::new(), "[]");
//! let http = ScriptedHttp::default()
//!     .answering(Method::Get, notes, answer())
//!     .answering(Method::Get, notes, answer());
//! let clock = StoppedClock::default();
//! let timer = StoppedTimer::new(&clock);
//! // One request a second, and two in all.
//! let rate = Rate::every(Duration::from_secs(1));
//! let pace = Pace::new(&http, &clock, &timer, rate, Budget::UNLIMITED.requests(2));
//!
//! let get = || Request::new(Method::Get, notes.into());
//! timer.run(async {
//!     assert!(pace.send(get()).await.is_ok());
//!     assert!(pace.send(get()).await.is_ok());
//!     let refused = pace.send(get()).await.unwrap_err();
//!     assert_eq!(refused.unanswered(), UnansweredKind::Refused);
//! })
//! .await;
//! // The second waited its turn; the third was never sent.
//! assert_eq!(timer.waits(), [Duration::from_secs(1)]);
//! assert_eq!(pace.spent(), Some(Spent::Requests(2)));
//! assert!(http.finish().is_ok());
//! # }).unwrap();
//! ```

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod allowance;
mod at_once;
mod breaking;
mod budget;
mod failure;
mod gate;
mod hint;
mod kept;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod pace;
#[cfg(feature = "problem")]
mod problem;
mod retry;
mod retrying;
mod said;
mod tries;

#[cfg(test)]
mod tables;
#[cfg(test)]
mod testing;

pub use allowance::{Allowance, Currency, Overdrawn, Reserved};
pub use at_once::AtOnce;
pub use breaking::{Breaking, Tripped, outcome};
pub use budget::{Budget, Spent};
pub use failure::{Failure, GivenUp, GivenUpKind};
pub use gate::{Entering, Gate, Inside};
pub use hint::Hint;
pub use kept::{Boxed, DynKept, Held, Kept, KeptError};
/// How far a wait the sender chose is moved, as [`Retrying::jittered`]
/// takes it, so a caller names it from the crate it configures.
pub use lunarlight_backoff::Jitter;
/// The token bucket a [`Pace`] holds its requests to, as a caller names it
/// from the crate it configures; it is `lunarlight-backoff`'s, where a
/// store's bucket of requests coming in is kept by the same rate.
pub use lunarlight_backoff::Rate;
/// The breaker [`Breaking`] keeps, when it opens and the pause it waits,
/// and what a request came to, as a caller names them from the crate it
/// configures.
pub use lunarlight_backoff::{Admission, AdmissionKind, Backoff, Breaker, Outcome, Target, Trip};
/// How a text is counted, as a limit counts it, for a run whose allowance
/// is in characters, so a caller names it from the crate it configures.
pub use lunarlight_lines::Measure;
pub use pace::Pace;
pub use retry::{Decision, Heard, Retry, Wait};
pub use retrying::{MOST_SENDINGS, NoClock, Retrying};
pub use tries::Tries;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why a
/// request was not sent, or a piece of work not done, into its reader's
/// language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
