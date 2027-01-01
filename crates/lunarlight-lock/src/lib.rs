//! Layer 0, base: an async lock with no runtime, fair and safe to cancel,
//! and one lock for each key.
//!
//! Work that reads something, waits, and writes it back must not be
//! interleaved with the same work for the same thing. A lock of the
//! standard library blocks its thread while it waits, which a host with
//! one thread, a Worker or a component, cannot afford, and a runtime's
//! lock brings the runtime. So the wait here is a future over the standard
//! library's wakers alone, and the crate builds wherever a component does.
//!
//! # What is here, and what is not
//!
//! - [`Lock`], which holds a value for one holder at a time. `lock` waits
//!   for the turn and `try_lock` takes it only where it is free. The turn
//!   is let go of as its [`Guard`] is dropped.
//! - [`Keyed`], a lock for each key, which holds no value: `lock` waits
//!   for the turn of one key, and the turns of two keys never wait for
//!   each other. A key is kept only while it is held or waited for, so the
//!   keys nobody asks about take no memory. The turn is let go of as its
//!   [`KeyGuard`] is dropped.
//! - [`Line`], the line both stand on, for a caller that counts something
//!   else: it lets so many hold a turn at once, one for a lock, and the
//!   rest wait in the order they came. [`Entering`] waits for a turn and
//!   [`Turn`] holds it.
//! - [`Limits`], the most keys held or waited for at once, [`MOST_KEYS`]
//!   unless the caller says otherwise, and [`TooManyKeys`], the refusal of
//!   a key past it. A key often comes from a request, so without a bound
//!   whoever sends the requests chooses how much is kept.
//! - No lock for many readers, no lock that blocks a thread, and no guard
//!   that outlives a borrow of its lock.
//! - No timeout. A wait is given up on by dropping it, so a caller races it
//!   against its own timer, as `lunarlight-port`'s `first` does.
//!
//! # First come, first served
//!
//! Each wait stands in a line, in the order it was first polled. A holder
//! that lets go wakes the head of the line alone, which takes the turn
//! when it is next polled. Nobody else may take it in between: a newcomer
//! takes a turn only where nobody waits, and stands at the back otherwise,
//! so no wait is overtaken however often others ask.
//!
//! # Safe to cancel
//!
//! A wait that is dropped gives up its place and the others move up. One
//! that was woken for the turn and is dropped before it took it wakes the
//! next in its place, so a wait given up on at a deadline never leaves
//! the others waiting for a turn nobody holds.
//!
//! # Between the requests of a Worker
//!
//! An isolate of Cloudflare Workers takes many requests at once, and its runtime
//! ends one that waits for another alone as code that hangs, lets none run in
//! another's turn, and drops nothing of one it cuts, a guard among it. So a lock
//! that several requests share is waited for inside `apart` of
//! `lunarlight-moth-fetch-handler`, which the hosts of `lunarlight-moth` run every
//! event through.
//!
//! # No poisoning
//!
//! A holder that panics lets go as its guard is dropped, and the next
//! holder finds the value as the first left it. The standard library's
//! lock refuses every later holder instead, which turns one failed request
//! into a failure of every request after it. What a half-made change
//! means is the value's own to say, so a holder that makes one in steps
//! leaves it whole at each.
//!
//! # The value, without `unsafe`
//!
//! A guard that lent `&mut T` for as long as it lives would need `unsafe`,
//! which this crate forbids. The value is therefore kept in a lock of the
//! standard library, and [`Guard::value`] lends it for a stretch of code
//! that does not wait. The guard itself is held across a wait, and that
//! is what keeps the others out. A value that must itself be held across
//! one is kept as an `Option`, taken out and put back.
//!
//! ```
//! use std::future::Future;
//! use std::pin::pin;
//! use std::task::{Context, Poll, Waker};
//!
//! use lunarlight_lock::Lock;
//!
//! let lock = Lock::new(vec![1]);
//! let mut context = Context::from_waker(Waker::noop());
//!
//! // Free, so whoever asks first holds it.
//! let mut held = lock.try_lock().expect("a free lock is taken");
//! held.value().push(2);
//!
//! // Held, so the next waits, and has the turn once the first lets go.
//! let mut next = pin!(lock.lock());
//! assert!(next.as_mut().poll(&mut context).is_pending());
//! drop(held);
//! let Poll::Ready(mut held) = next.as_mut().poll(&mut context) else {
//!     panic!("the turn was left to it");
//! };
//! assert_eq!(*held.value(), [1, 2]);
//! ```
//!
//! A lock for each key, bounded:
//!
//! ```
//! use lunarlight_lock::{Keyed, Limits};
//!
//! let locks = Keyed::within(Limits::new().keys(1));
//! let held = locks.try_lock("notes/1").expect("one key fits");
//! assert!(held.is_some());
//!
//! // A second key is one too many, and is refused without being kept.
//! let refused = locks.try_lock("notes/2").expect_err("the bound is one key");
//! assert_eq!(refused.kind(), "too_many_keys");
//!
//! // Let go of, the key is forgotten.
//! drop(held);
//! assert_eq!(locks.keys(), 0);
//! ```

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so the
// one sum here, a wait's ticket, wraps by name and says why that is sound.
#![deny(clippy::arithmetic_side_effects)]

mod keyed;
mod limits;
mod line;
mod lock;
mod queue;

pub use keyed::{KeyGuard, Keyed, TooManyKeys};
pub use limits::{Limits, MOST_KEYS};
pub use line::{Entering, Line, Turn};
pub use lock::{Guard, Lock};
