//! Layer 1, values: the ports a connection is made through, beside the one
//! a request is sent through.
//!
//! Some protocols are no request and answer. A mail server is spoken to over
//! one connection, line by line, and is asked to turn it to TLS halfway; a
//! chat service's gateway keeps a WebSocket open for days and speaks first.
//! A component that speaks such a protocol is written against these ports,
//! so it names no runtime and serves a threaded server, a Worker and a test
//! alike, as one written against `Http` does.
//!
//! What is here:
//!
//! - [`Dialer`], which makes a [`Stream`] to the place a [`Dial`] names:
//!   bytes both ways, TLS from the first byte or turned on in place with
//!   [`Stream::start_tls`].
//! - [`WebSockets`], which opens a [`WebSocket`] as a [`Handshake`] says:
//!   text and binary messages, pings, and a close with a code, each read as
//!   a [`Received`]. A handshake says what of it cannot be sent and which
//!   sub-protocol a server may answer with, so every adapter refuses the
//!   same handshakes and the same answers, and where its URL leads, a
//!   [`Place`], so every adapter and the policy in front of them read the
//!   same host in it, or refuse it alike with a [`NotASocket`].
//! - [`Guarded`], a stream that writes no secret before it is secured
//!   unless its dial allowed that, for whatever stands in front of an
//!   adapter.
//! - [`frame`], a WebSocket's frames read and written as RFC 6455 has them,
//!   by a client or by a server, with no connection of their own, so every
//!   adapter that speaks WebSocket over bytes it reads itself keeps the
//!   same rules: a message no longer than its side takes, text that is
//!   UTF-8, a close with a code that is sent, a client's frames masked and
//!   a server's not, and every buffer that held a message wiped.
//! - The `Dyn…` twin of each port, for the caller that chooses one at run
//!   time.
//!
//! A connection fails in the four ways a request goes unanswered, so it
//! fails with `lunarlight_http`'s [`HttpError`]: refused, unconnected,
//! broken, or timed out. Its place is the dial's host and port, or the
//! WebSocket's URL, each shown without its secrets.
//!
//! No port here has a timeout but the connection's own opening. How long a
//! protocol waits for its next line is the protocol's to say, so a driver
//! races a read against its caller's timer with [`first`]: every read is
//! cancel-safe, and loses nothing when it is given up on.
//!
//! With the `problem` feature, which is off by default, a [`NotADial`], a
//! [`NotASocket`] and a [`frame::Fault`] each explain themselves as a
//! `lunarlight_problem::Problem`.
//!
//! This crate opens nothing. An adapter connects: `lunarlight-egress`
//! holds every connection to a policy as it holds every request, and its
//! adapters make them.
//!
//! [`HttpError`]: lunarlight_http::HttpError
//! [`first`]: lunarlight_port::first

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod dial;
pub mod frame;
mod guard;
mod handshake;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod place;
mod port;
#[cfg(feature = "problem")]
mod problem;
mod received;
#[cfg(test)]
mod tables;

pub use dial::{Dial, NotADial};
pub use guard::Guarded;
pub use handshake::Handshake;
pub use place::{NotASocket, Place};
pub use port::{
    Boxed, Dialer, DynDialer, DynStream, DynWebSocket, DynWebSockets, Stream, WebSocket, WebSockets,
};
pub use received::Received;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why no
/// connection is made, or what arrived over one is not read, into its
/// reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
