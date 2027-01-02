//! Layer 2, engines: `ActivityPub` without a runtime. The documents a server
//! is found and known by, read within bounds; what an inbox checks of a
//! delivery before anything reads it; and a delivery, a fetch and a
//! discovery as requests, each sent by whatever client the caller holds.
//!
//! Nothing here sends a request or reads a clock it is not handed. A
//! request is a [`Request`](lunarlight_http::Request) to send through any
//! [`Http`](lunarlight_http::Http), and its answer is handed back to be
//! read. A request reaches a host a stranger named, so send it through a
//! client that reaches only public addresses, such as `lunarlight-egress`'s.
//!
//! A document is read as plain JSON, by the names Activity Streams gives
//! its members, once it names the Activity Streams context: no JSON-LD
//! processor runs, and no context is fetched. It is read whole within
//! [`Limits`] before any of it is used, and one in which an object has a
//! key twice is refused, as two readers could each keep a different one.
//!
//! What is here:
//!
//! - [`Ids`]: what an id may be, and the origin it is on. An id is taken
//!   only as the URL parser writes it, so ids are compared as they are
//!   written; [`Rules`] hold the ids, the [`Limits`] and the [`Context`] a
//!   document is read with, and whether the media type it is answered as
//!   is read strictly or leniently.
//! - [`Actor`], an actor's document, with its inbox and shared inbox held
//!   to its own origin; [`key`], what the document a signature's key id
//!   names says of that key, [`Found`] as [`Owned`] by an actor, or as
//!   [`Claimed`] by one whose own document must list it, and
//!   [`Owned::kept`], a key the caller keeps from an earlier delivery and
//!   vouches for; and [`Activity`], who sends an activity and what it is
//!   about.
//! - [`fetch`], the request for a document, and [`answered`], its answer
//!   read as one.
//! - [`Inbox`]: what an inbox checks of a [`Delivery`]. The signature
//!   covers the request's target, its host, the time it was made and its
//!   `Digest` or `Content-Digest`; it was made within the window of the
//!   clock; the `Host` is the inbox's own; every digest it carries is the
//!   body's; the key is held by the actor whose document lists it; the
//!   signature is the key's; and the activity names that actor as its own.
//!   The signature is read and checked by `lunarlight-signature`, through
//!   `lunarlight-crypto`'s [`Verifier`](lunarlight_crypto::Verifier): by
//!   RFC 9421, with its `message`, where the delivery carries a
//!   `Signature-Input`, and by the draft RFC 9421 came of, with its
//!   `cavage`, where it does not. A delivery it verified has a
//!   [`name`](Verified::name), by which one seen before is known.
//! - [`outbox`]: a delivery as a request, signed through a
//!   [`Signer`](lunarlight_crypto::Signer) by RFC 9421
//!   ([`sign_message`](outbox::sign_message)) or by the draft
//!   ([`sign`](outbox::sign)), and the inbox's answer read as an
//!   [`Outcome`](outbox::Outcome).
//! - [`webfinger`] (RFC 7033): an account asked about, and the answer read
//!   and written.
//! - [`nodeinfo`]: what software a server runs, found and read, and
//!   written, with metadata of the server's own.
//! - [`media`]: the media types documents are served as.
//!
//! Of RFC 9421's signatures, an inbox checks the first a delivery's
//! `Signature-Input` names, which names its key in `keyid` and says when it was
//! made in `created`.
//!
//! What an inbox demands is named as the draft names it, and each name stands
//! for what RFC 9421 calls it: `(request-target)` for `@method` and
//! `@target-uri`, or `@path` and, where the target has a query, `@query`;
//! `host` for `@target-uri` or `@authority`; `date` and `(created)` for
//! `created`; `(expires)` for `expires`; and any other name for the field it
//! names.
//!
//! A body is covered by `Content-Digest`, or by a `Digest` the signature covers
//! in its place.
//!
//! An inbox checks a delivery in two steps, so that a delivery that fails
//! what can be seen of it costs no fetch:
//!
//! ```
//! use jiff::Timestamp;
//! use lunarlight_activitypub::{Delivery, Inbox};
//! use lunarlight_http::Headers;
//! use lunarlight_testkit::StoppedClock;
//!
//! let headers = Headers::received([("Host", "social.example")]);
//! let delivery = Delivery { method: "POST", path: "/inbox", headers: &headers, body: b"{}" };
//! let clock = StoppedClock::at(Timestamp::UNIX_EPOCH);
//! let refused = Inbox::new("social.example").check(delivery, &clock).unwrap_err();
//! assert_eq!(refused.kind(), "unsigned");
//! // A delivery that is signed as the inbox demands names its key: send
//! // `signed.fetch(&rules, agent)`, read the answer with `answered` and
//! // `key`, and `signed.verify(&verifier, &owned, &rules).await`.
//! ```
//!
//! A key, a signature and a header are never shown by an error: an error
//! says what went wrong by its [`Kind`], with a server's status where that
//! is the reason. With the `problem` feature, which is off by default, an
//! [`Error`] explains itself as a `lunarlight_problem::Problem`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod activity;
mod actor;
mod error;
mod fetch;
mod id;
mod inbox;
pub mod media;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
pub mod nodeinfo;
pub mod outbox;
#[cfg(feature = "problem")]
mod problem;
mod read;
#[cfg(test)]
mod tables;
#[cfg(test)]
mod testing;
pub mod webfinger;
mod write;

pub use activity::{Activity, Object};
pub use actor::{ACTOR_TYPES, Actor, ActorKey, Claimed, Found, Owned, key};
pub use error::{DeliveryError, Error, Kind};
pub use fetch::{answered, fetch};
pub use id::{Ids, document_of};
pub use inbox::{COVERED, Delivery, Inbox, MOST_DIGEST, Presented, Signed, Verified};
pub use read::{Context, Limits, MOST_COUNT, Rules};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why a
/// document, a delivery or an answer is refused into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
