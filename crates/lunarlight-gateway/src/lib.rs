//! Layer 2, engines: Discord's Gateway and Slack's Socket Mode as state
//! machines that do no I/O.
//!
//! A bot that takes its events over a WebSocket rather than over webhooks
//! has to hold the connection: greet the platform as it asks, beat on time,
//! acknowledge each delivery, take a dropped session up where it left off,
//! wait longer each time the platform will not have it, and stop where
//! reconnecting cannot help.
//!
//! Each piece is small and each is easy to get wrong, and a socket library
//! or a runtime does none of it. Here each is answered once, with the
//! WebSocket, the timer and the HTTP client left to the caller, so the same
//! session runs under tokio, in a Worker and in a test that hands it frames.
//!
//! - [`discord::Session`]: identifies with the bot's token, beats at the
//!   interval Discord's greeting names, the first beat at a random share of
//!   it, tracks the sequence number, reconnects where a beat goes
//!   unacknowledged or Discord asks, resumes where Discord allows it and at
//!   the address Discord named for it, identifies afresh where it does not,
//!   and stops on the close codes reconnecting cannot help. What the caller
//!   sends is held to Discord's rate limit, with room kept for the beats,
//!   and what a session needs to be resumed is handed over, so a process
//!   that restarts takes the session up where the last one left it.
//! - [`slack::Session`]: asks `apps.connections.open` for an address with
//!   the app-level token, as a request the caller sends through any
//!   `Http`, connects there, hands over each envelope for the caller to
//!   acknowledge, opens the next connection before Slack ends the one it
//!   holds and switches over once Slack greets it, connects again when
//!   Slack asks it to, waits as Slack's rate limit says, and stops where
//!   Slack refuses the token or Socket Mode is turned off.
//!
//! # How a session is driven
//!
//! A session is told the time with each call, and answers with the effects
//! to carry out, in their order: a WebSocket to open, a frame to send, a
//! connection to close, an event for the caller, a lost connection with
//! the wait before the next, or a stop.
//!
//! The caller opens and closes the WebSocket, hands over each text frame it
//! receives and the close code it ended with, and calls `tick` at the time
//! `deadline` names. That is when the next beat is due, when a connection
//! the platform has not greeted is given up, or when the wait before
//! connecting again is over. Nothing waits inside a session, so a caller
//! may hold many on one thread.
//!
//! # Driving a session over sockets
//!
//! [`discord::Driven`] and [`slack::Driven`] do that driving over the
//! sockets a `lunarlight_socket::WebSockets` opens, and for Slack the
//! requests an `Http` sends, every wait by the caller's clock and timer.
//! Each opens and closes sockets as its session says, hands it every frame
//! and every end of a connection, ticks it when its deadline comes, and
//! answers the caller with the next event.
//!
//! Or `serve(handler)` hands each event to a [`discord::Handler`] or a
//! [`slack::Handler`] until it answers [`Flow::Stop`]: a Discord bot is told
//! each place its session can be taken up from as a dispatch it handled
//! moves it on, and each envelope a Slack app answers is acknowledged at
//! once, with the payload the app gave.
//!
//! A socket that cannot be opened or breaks off is a lost connection to the
//! session. One that says nothing for [`SILENCE`] is pinged and given up
//! after as long again, so a connection that died without a word is found
//! without waiting for the session's next deadline.
//!
//! A host whose sockets cannot ping finds one by the session alone.
//! `slack::Session` holds a connection for an hour at most, or what
//! `slack::Settings::lasts_at_most` says, and Discord's beats go
//! unanswered over one that died.
//!
//! Each wait before connecting again is handed to the caller with what led
//! to it, a [`Lost`], and how long it is: the socket's failure where it
//! could not be opened or broke off, the close code, or the platform's own
//! word. So a check of whether a bot can reach its platform answers at once
//! with why not, and a server's log holds the cause of each wait.
//!
//! Nothing is spawned and no runtime is named, so a driven session runs in
//! a threaded server, in a Worker's Durable Object and in a test on fake
//! time alike.
//!
//! # Waits
//!
//! A session waits before each connection after the first as [`Backoff`]
//! says: a second, doubled each time the platform did not take the session
//! up, to a minute, each wait spread between half of it and all of it by a
//! draw from a [`Random`](lunarlight_rand::Random). A wait the platform
//! names, as Slack does when it limits how often a connection is asked
//! for, is waited in full.
//!
//! A caller with a loop of its own keeps the wait itself: a Discord session
//! whose settings are [`caller_waits`](discord::Settings::caller_waits)
//! tells each loss with no wait and connects when it is next ticked. It
//! asks the session how often it beats
//! ([`beat_every`](discord::Session::beat_every)) and whether Discord
//! took it up ([`taken_up`](discord::Session::taken_up)).
//!
//! Each platform greets a connection with its first frame. One that is not
//! greeted within the bound of the session's settings is closed, and the
//! session connects again after a wait, as it does for one that was lost:
//! twenty seconds for Discord, which hands a resumed session every event it
//! missed, and ten for Slack, which tries an event it could not deliver
//! again for a few minutes and then drops it.
//!
//! # Credentials
//!
//! Every token is a `Secret`. A frame that carries one, Discord's
//! identification and resumption, is a `SecretText` whose `Debug` and
//! `Display` show the token as `[REDACTED]`. Slack's request carries the
//! app-level token the same way, and the address Slack answers with keeps
//! its ticket the same way too.
//!
//! An event's data holds whatever the platform put in it, an interaction's
//! token among it, so its `Debug` shows its length alone.
//!
//! # Reading frames
//!
//! A frame is read as one JSON object within [`Limits`], and one that names
//! a member twice is refused, because two readers read it two ways. An
//! [`Error`] says why and at which byte, and never quotes the frame. With
//! the `problem` feature, which is off by default, it explains itself as a
//! `lunarlight_problem::Problem`.
//!
//! ```
//! use jiff::Timestamp;
//! use lunarlight_gateway::discord::{Effect, Identify, Session, Settings};
//! use lunarlight_secret::Secret;
//! use lunarlight_testkit::FakeRandom;
//!
//! let token = Secret::new("bot-token");
//! let identify = Identify::new(1 << 9).properties("linux", "my-bot", "my-bot");
//! let mut session = Session::new(token, identify, Settings::new(), FakeRandom::of([128, 0]));
//! let at = |seconds| Timestamp::from_second(seconds).unwrap();
//!
//! assert_eq!(
//!     session.start(at(0)),
//!     [Effect::Connect("wss://gateway.discord.gg/?v=10&encoding=json".to_owned())]
//! );
//! let greeted = session.received(at(0), r#"{"op":10,"d":{"heartbeat_interval":40000}}"#)?;
//! let [Effect::Send(identify)] = greeted.as_slice() else { unreachable!() };
//! assert!(identify.to_string().contains("\"token\":[REDACTED]"));
//! // The first beat falls at the share of the interval the draw is.
//! assert_eq!(session.deadline(), Some(at(20)));
//! assert_eq!(
//!     session.tick(at(20)),
//!     [Effect::Send(r#"{"op":1,"d":null}"#.into())]
//! );
//! # Ok::<(), lunarlight_gateway::Error>(())
//! ```

#![forbid(unsafe_code)]
// A session counts frames, milliseconds and failures, and an overflow there
// panics in a debug build and wraps in a release one. Each sum is checked
// or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod address;
#[cfg(test)]
mod cut;
pub mod discord;
mod driven;
mod error;
mod frame;
mod lost;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
#[cfg(feature = "problem")]
mod problem;
pub mod slack;

pub use driven::{Flow, SILENCE};
pub use error::{Error, Reason};
pub use frame::Limits;
pub use lost::Lost;

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own.
/// How long a session waits before it connects again, as its settings
/// name it, so a caller names it from the crate it configures.
pub use lunarlight_backoff::Backoff;

#[cfg(test)]
mod tables;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why a
/// gateway's frame was not read or sent, or its session stopped or lost its
/// connection, into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
