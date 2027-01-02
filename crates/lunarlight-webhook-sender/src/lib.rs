//! Layer 3, edges: an application's webhooks, each signed, sent only to a
//! public address, tried again by itself, written down, and given up on by
//! a rule.
//!
//! An application that tells other systems what happened in it sends the
//! same event to addresses it does not know. One of them is down, one is
//! slow, one leads into the application's own network, and one has moved.
//! [`Webhooks`] sends each its own, from the application's database:
//!
//! ```
//! use lunarlight_egress::{Egress, Policy};
//! use lunarlight_queue::{Envelope, MessageId};
//! use lunarlight_rand::Undrawn;
//! use lunarlight_secret::Secret;
//! use lunarlight_store::Dialect;
//! use lunarlight_testkit::{
//!     StoppedClock, FakeResolver, FakeSubscribers, ScriptedHttp, ScriptedSql,
//! };
//! use lunarlight_webhook_sender::{Subscriber, SubscriberId, Webhooks};
//! # use lunarlight_json::{New, Node};
//! # use lunarlight_queue::{Message, Unfit};
//! # struct Placed;
//! # impl Message for Placed {
//! #     fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
//! #         write(&New::Null)
//! #     }
//! #     fn read(_: Node<'_>) -> Result<Self, Unfit> {
//! #         Ok(Self)
//! #     }
//! # }
//!
//! // Who is sent them, which an application reads from its own database.
//! let billing = SubscriberId::new("billing")?;
//! let subscriber = Subscriber::new("https://billing.example/hooks", Secret::new("whsec_AAAA"));
//! let subscribers = FakeSubscribers::default().with(billing.clone(), subscriber);
//!
//! // The client and the database of its host. Here `lunarlight-testkit`'s
//! // fakes stand in for them, so nothing is sent.
//! let http = ScriptedHttp::default();
//! let client = Egress::new(&http, FakeResolver::default(), Policy::STANDARD);
//! let sql = ScriptedSql::new(Dialect::Postgres);
//! let webhooks = Webhooks::new(&subscribers, client, &sql, StoppedClock::default(), Undrawn)?;
//!
//! // An event, written in the transaction that saves the order it tells of.
//! let placed = Envelope::new("https://shop.example/orders", "example.shop.order.placed")?;
//! let event = placed.outgoing(MessageId::new("order-7-placed")?, &Placed)?;
//! assert_eq!(webhooks.statements([&billing], &event)?.len(), 1);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! What is here:
//!
//! - [`Webhooks`], which writes an event for each of its subscribers with
//!   [`Webhooks::statements`], in the application's own transaction, and
//!   sends what is due with [`Webhooks::run`], from a job. [`Ran`] is what a
//!   run came to and [`RunError`] why it ended early. [`Unsignable`] is an
//!   event whose id cannot be signed.
//! - [`Subscribers`], the port an application answers with its subscribers
//!   and is told a [`Notice`] through, with [`DynSubscribers`] for the
//!   caller that needs it as a trait object. A [`SubscriberId`] names one, of
//!   at most [`MOST_SUBSCRIBER_BYTES`], and a [`Subscriber`] is its address
//!   and its keys. [`signing_key`] draws a key.
//! - [`TRIES`], how often a delivery is tried, and [`Rule`], when a
//!   subscriber is switched off, with [`OffKind`], why.
//! - [`Record`], what is written down of a delivery, and [`RecordState`],
//!   what came of it.
//! - [`PolicyError`], why a client is one no webhook is sent through.
//!
//! # What is sent
//!
//! The event, as the JSON of CloudEvents 1.0, in a `POST` signed by
//! Standard Webhooks: `webhook-id`, `webhook-timestamp` and
//! `webhook-signature`. The id is the event's, the same on every try and
//! for every subscriber, so a receiver does it once. The time is that of
//! the try, as a receiver refuses an old one.
//!
//! While a key is replaced, a delivery carries the signature of both, and
//! a receiver that holds either takes it.
//!
//! # Where it is sent
//!
//! A subscriber writes its own address, so it may be any. Each request
//! goes through `lunarlight-egress`, under a policy [`Webhooks::new`] holds
//! to: an address inside the network is refused, written out or behind a
//! name, and a redirect is a failure and never followed. The address is
//! `https`.
//!
//! On a host that looks names up itself, as a Worker does, a name that
//! leads inside is for that host's network to refuse, as `egress` says of
//! its `NamesUnchecked`. A client that has a resolver is refused under it.
//!
//! # One that is down
//!
//! Each subscriber's deliveries wait in a queue of its own, in the table of
//! `lunarlight-queue`, and a run sends to many subscribers at once. So one
//! that is slow holds up its own alone. Spin sends one request at a time, so
//! there it holds up the others for as long as that one takes, which the
//! client's policy keeps short.
//!
//! One that does not answer, or
//! answers `5xx`, `408` or `429`, rests: no other of its deliveries spends
//! a try on finding that out.
//!
//! A delivery is taken by an answer of `2xx`. Any other is tried again
//! after a growing wait, or the one its `Retry-After` names where that is
//! longer. After its last try it is given up on, and kept:
//! [`Webhooks::resend`] sends it again.
//!
//! A subscriber that fails for as long as the [`Rule`] lets it, or answers
//! `410 Gone`, is switched off. What waits for it is set aside, until the
//! application switches it on. The application is told of each of the two.
//!
//! # What is kept
//!
//! A delivery is sent at least once: one whose run stopped half way is sent
//! again. Its record holds the state, the number of its tries, the last
//! status and how that answer began, at most 512 characters with every
//! credential in them withheld. It holds no address, no key and no event.
//!
//! An application keeps its subscribers' keys itself. Nothing here writes
//! one to a table, prints one or puts one in an error.
//!
//! With the `problem` feature, which is off by default, each error explains
//! itself as a `lunarlight_problem::Problem` under the application's code.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod answered;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod policy;
mod pool;
#[cfg(feature = "problem")]
mod problem;
mod record;
mod rule;
mod signed;
mod subscriber;
mod webhooks;

pub use policy::PolicyError;
pub use record::{Record, RecordState};
pub use rule::Rule;
pub use signed::signing_key;
pub use subscriber::{
    DynSubscribers, MOST_SUBSCRIBER_BYTES, Notice, OffKind, Subscriber, SubscriberId, Subscribers,
};
pub use webhooks::{Ran, RunError, TRIES, Unsignable, Webhooks};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why a
/// webhook was not sent into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
