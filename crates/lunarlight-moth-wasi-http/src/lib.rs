//! What every host of `wasi:http` components does alike for Moth, whatever
//! else its platform gives: a request of the incoming handler answered by
//! the application, its answer sent, and the work after it done before the
//! handler returns.
//!
//! A host of Moth over `wasi:http` is this and what its platform gives
//! beside it. `lunarlight-moth-wasi` gives nothing more, and
//! `lunarlight-moth-spin` gives Spin's triggers, databases and stores. Both
//! stand on this crate, and neither names the other.
//!
//! It reaches no runtime. Its lines are written on every target, and what
//! reaches the host is built for `wasm32-wasip2` alone, over `wasi:http`
//! through `wasip2`. Its row in the architecture table lists `http` and
//! `wasip2`.
//!
//! # A request
//!
//! A host's incoming handler calls `noting_panics` first, builds its
//! application over what it gives, hands it to `readied`, and starts it
//! with `started`, which answers why there is none: `Unbuilt`, `Unstarted`
//! or `Waited`, each a line for the log. `answer` then makes the `Exchange`
//! the handler `send`s, or `Exchange::unserved` one where there is no
//! application.
//!
//! A request with no `Host` gains one of the authority it was sent to. The
//! client is named only in a header the host names in its
//! `TrustedHeaders`, as `wasi:http` says none beside the request.
//!
//! A body is read no further than one byte past the application's limit,
//! and not at all where its `Content-Length` announces more, so that the
//! application refuses it `413`. One that cannot be handed over is answered
//! `400`; one that broke off or came too late is the application's to
//! refuse.
//!
//! A body its handler takes as a `BodyStream` is asked of the host a piece
//! at a time, and an answer of an `AnswerStream` is written to it so. A
//! component has no timer, so each call waits in the host no longer than
//! the time of `Limits::reading` or `Limits::writing` leaves it, and a
//! client that reads nothing holds no instance.
//!
//! # After the answer
//!
//! `Exchange::send` hands the answer over, writes its body and finishes it.
//! Then it does the work the application does once it has answered, as all
//! that is held, since the instance ends with the handler. Work that waits
//! for what never comes is cut, and `worked` says so in a line.
//!
//! A job an answer wakes is not run, as a component waits for no instant past
//! its answer, and the application logs so; a host whose platform calls it
//! again later takes the job with `Exchange::woken` first, and keeps it.
//! One that work left through a `Leave` wakes is logged alike.
//!
//! The work a handler leaves through a `Leave` is started among it, and cut
//! at its deadline. Each piece the instance's end leaves undone is named by
//! `unfinished`, a line each, and told so before the handler returns.
//!
//! # Its lines
//!
//! Each line the host writes of itself passes through the application's
//! redactor, or through one of the rules that ship, `shipped`, where there
//! is no application. `write` writes them as JSON lines, an object each, to
//! the standard error, which the host keeps in its log. A panic is such a
//! line, `panicked`, before the instance traps.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod notes;
// How much of a body is asked for, which compiles for a component and for
// the tests, which run it off it.
#[cfg(any(test, all(target_os = "wasi", target_env = "p2")))]
mod reading;

#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod component;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod exchange;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod until;

pub use notes::{shipped, started, unfinished, worked, write};

#[cfg(all(target_os = "wasi", target_env = "p2"))]
pub use component::{noting_panics, panicked, readied};
#[cfg(all(target_os = "wasi", target_env = "p2"))]
pub use exchange::{Exchange, answer};
