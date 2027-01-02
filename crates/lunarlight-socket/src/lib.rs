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
//!   same host in it, or refuse it alike with a [`PlaceError`].
//! - [`Guarded`], a stream that writes no secret before it is secured
//!   unless its dial allowed that, for whatever stands in front of an
//!   adapter.
//! - [`frame`], a WebSocket's frames read and written as RFC 6455 has them,
//!   by a client or by a server, with no connection of their own, so every
//!   adapter that speaks WebSocket over bytes it reads itself keeps the
//!   same rules: a message no longer than its side takes, text that is
//!   UTF-8, a close with a code that is sent, a client's frames masked and
//!   a server's not, and every buffer that held a message wiped.
//! - [`Session`], one WebSocket after its handshake, a client's side or a
//!   server's: what it answers of itself, what may be sent and when it is
//!   over, with no connection of its own. An adapter is the loop that reads
//!   and writes its bytes.
//! - The `Dyn…` twin of each port, for the caller that chooses one at run
//!   time.
//!
//! A connection fails in the four ways a request goes unanswered, so it
//! fails with a [`SocketError`]: refused, unconnected, broken, or timed
//! out, as `lunarlight_http` names how far a request got. Its place is the
//! dial's host and port, or the WebSocket's URL, each shown without its
//! secrets.
//!
//! No port here has a timeout but the connection's own opening. How long a
//! protocol waits for its next line is the protocol's to say, so a driver
//! races a read against its caller's timer with [`first`]: every read is
//! cancel-safe, and loses nothing when it is given up on.
//!
//! With the `problem` feature, which is off by default, a [`DialError`], a
//! [`PlaceError`], a [`SocketError`] and a [`frame::FrameError`] each explain
//! themselves as a `lunarlight_problem::Problem`.
//!
//! This crate opens nothing. An adapter connects: `lunarlight-egress`
//! holds every connection to a policy as it holds every request, and its
//! adapters make them.
//!
//! [`first`]: lunarlight_port::first
//!
//! # A protocol written against the port
//!
//! A mailer says who it is to a server's submission port and turns the
//! connection to TLS. Written against `Dialer`, it runs over any adapter:
//!
//! ```
//! use std::error::Error;
//!
//! use lunarlight_socket::{Dial, Dialer, DynStream, Stream as _};
//! use lunarlight_testkit::{ScriptedDialer, ScriptedStream};
//!
//! /// A connection to `host`'s submission port, secured by `STARTTLS`.
//! async fn secured(dialer: &impl Dialer, host: &str) -> Result<Box<dyn DynStream>, Box<dyn Error>> {
//!     let mut stream = dialer.dial(Dial::plain(host, 587)?).await?;
//!     replied(&mut stream, "220").await?;
//!     stream.write("EHLO app.example\r\n".into()).await?;
//!     replied(&mut stream, "250").await?;
//!     stream.write("STARTTLS\r\n".into()).await?;
//!     replied(&mut stream, "220").await?;
//!     stream.start_tls().await?;
//!     Ok(stream)
//! }
//!
//! /// Whether the server's next reply has `code`.
//! async fn replied(stream: &mut Box<dyn DynStream>, code: &str) -> Result<(), Box<dyn Error>> {
//!     let mut reply = [0; 512];
//!     let read = stream.read(&mut reply).await?;
//!     if !reply[..read].starts_with(code.as_bytes()) {
//!         return Err(format!("the server did not reply {code}").into());
//!     }
//!     Ok(())
//! }
//! # fn main() -> Result<(), Box<dyn Error>> {
//! # lunarlight_testkit::answered(async {
//!
//! // An application hands in the dialer of `lunarlight-egress-tokio`. This
//! // hands in a server scripted as a test scripts one, so nothing is opened.
//! let server = ScriptedStream::default()
//!     .answers("220 mail.example ESMTP\r\n")
//!     .expects("EHLO app.example\r\n")
//!     .answers("250-mail.example\r\n250 STARTTLS\r\n")
//!     .expects("STARTTLS\r\n")
//!     .answers("220 Ready to start TLS\r\n")
//!     .upgrades();
//! let dialer = ScriptedDialer::default().opening(&Dial::plain("mail.example", 587)?, server);
//! let stream = secured(&dialer, "mail.example").await?;
//! # drop(stream);
//! # assert_eq!(dialer.finish(), Ok(()));
//! # Ok::<(), Box<dyn Error>>(())
//! # })
//! # .map_err(|_| "a scripted server answers at once")?
//! # }
//! ```

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod dial;
mod error;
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
mod session;
#[cfg(test)]
mod tables;

pub use dial::{Dial, DialError};
pub use error::SocketError;
pub use guard::Guarded;
pub use handshake::Handshake;
pub use place::{Place, PlaceError};
pub use port::{
    Dialer, DynDialer, DynStream, DynWebSocket, DynWebSockets, Stream, WebSocket, WebSockets,
};
pub use received::Received;
pub use session::{Session, Step};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why no
/// connection is made, or what arrived over one is not read, into its
/// reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
