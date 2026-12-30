//! The places each client of a server may hold at a time, counted by its
//! address, with no runtime and no clock.
//!
//! A process bounds how many connections it holds, and one client that
//! keeps connecting can then take every one of them. So a server that
//! clients reach with nothing in front of it bounds what each holds as
//! well.
//!
//! Two servers that count for themselves count differently: one takes
//! an IPv6 client for a new one with each address it draws, one forgets to
//! bound what it remembers, and one writes a line for the log with every
//! refusal, which whoever is refused then fills. It is written here once,
//! for every native server.
//!
//! - [`PerClient`]: how many places a client may hold, how much of an IPv6
//!   address is its client's, and how many clients are remembered.
//! - [`Clients`]: who holds a place. [`Clients::seat`] answers a [`Seat`],
//!   which gives the place back as it is dropped, or [`Crowded`], why there
//!   is none.
//! - [`Seldom`]: how often a line that comes up again and again is due, once
//!   a minute, and how many times it came up since.
//! - [`given_up`]: whether an accept failed as its own client gave up on
//!   it, after which the next is accepted at once.
//!
//! What is counted is the caller's to choose: a connection, a request that
//! is under way, a stream. So is what a client that is refused is told, and
//! the log a line is written to. The time is handed in, as how long ago some
//! moment of the caller's was, so nothing here reads a clock.
//!
//! A client is the address that connects. Behind a proxy that is the
//! proxy's for every client, and the caller counts by the address the
//! proxy names, where it trusts the proxy, or not at all.
//!
//! It needs no TLS and no runtime, so it is behind no feature.
//!
//! ```
//! use std::num::NonZeroU32;
//! use std::sync::Arc;
//! use std::time::Duration;
//!
//! use lunarlight_native::clients::{Clients, PerClient};
//!
//! let clients = Arc::new(Clients::new(PerClient::new(NonZeroU32::MIN)));
//! let now = Duration::ZERO;
//! let seat = clients.seat("2001:db8::1".parse()?, now);
//! assert!(seat.is_ok());
//!
//! // Another address of the same network is the same client.
//! let crowded = clients.seat("2001:db8::2".parse()?, now).unwrap_err();
//! assert_eq!(crowded.client.to_string(), "2001:db8::/64");
//! assert!(crowded.line().is_some(), "the first is told of");
//!
//! drop(seat);
//! assert!(clients.seat("2001:db8::2".parse()?, now).is_ok());
//! # Ok::<(), std::net::AddrParseError>(())
//! ```

// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod accept;
mod seats;
mod seldom;

pub use accept::given_up;
pub use seats::{Clients, Crowded, Full, PerClient, Seat};
pub use seldom::Seldom;
