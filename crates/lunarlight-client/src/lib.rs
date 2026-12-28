//! Layer 2, engines: what an application's own page asks its API, typed.
//!
//! An app in a browser asks one server, its own, in its own types. What goes
//! wrong between them is always the same: a form that shows "failed" where
//! the session ended, a save that is lost while the train is in a tunnel, a
//! list that shows the answer to the question before the last.
//!
//! This crate holds those once, over the `Http` port of `lunarlight-http`, so
//! it names no browser and no framework, and a test hands it a client that
//! answers as it is told.
//!
//! ```
//! use lunarlight_client::{Ask, Client, Either, Kind};
//! use lunarlight_http::{Base, Credential, Headers, Method, Plain, Response};
//! use lunarlight_secret::Secret;
//! use lunarlight_testkit::{ScriptedHttp, answered};
//! use serde::{Deserialize, Serialize};
//!
//! #[derive(Serialize, Deserialize, Debug, PartialEq)]
//! struct Note {
//!     text: String,
//!     version: u32,
//! }
//!
//! # let json = |status, body: &str| {
//! #     Response::new(status, Headers::received([("Content-Type", "application/json")]), body)
//! # };
//! # let note = "https://notes.example/api/notes/7";
//! # let ended = Headers::received([("Content-Type", "application/problem+json")]);
//! # let http = ScriptedHttp::default()
//! #     .answering(Method::Put, note, json(409, r#"{"text": "theirs", "version": 3}"#))
//! #     .answering(Method::Get, note, Response::new(401, ended, r#"{"kind": "session_idle"}"#));
//! let base = Base::new("https://notes.example", Plain::Refused)?;
//! let token = Credential::new(Secret::new("the page's token".to_owned()))?;
//! let client = Client::new(&http, base).csrf(token);
//!
//! // A save that another came before is answered with what is there: an
//! // answer, as the question says so, and not a failure.
//! let mine = Note { text: "mine".to_owned(), version: 2 };
//! let save = Ask::put("/api/notes/7").json(&mine)?.reads::<Note>().or::<Note>(409);
//! let answer = answered(client.ask(save))??;
//! assert_eq!(answer, Either::Other(Note { text: "theirs".to_owned(), version: 3 }));
//!
//! // A session that ended is told from every other refusal.
//! let show = Ask::get("/api/notes/7").reads::<Note>();
//! let error = answered(client.ask(show))?.err().ok_or("the session ended")?;
//! assert_eq!(error.reason(), Kind::Ended);
//! # http.finish()?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! - [`Ask`] is one question: a method, a path of the application's, a body,
//!   and what each status is read as. [`Reading`] is how an answer is read,
//!   JSON of a type unless an application writes its own.
//! - [`Client`] asks it, below one address and nowhere else.
//! - [`ClientError`] is why there is no answer, by its [`Kind`]: the session
//!   ended, the service refused, there is no network, nothing answered, or
//!   the answer is not of its type. [`Problem`] is what the service said,
//!   read back from an RFC 9457 document.
//! - [`Newest`] keeps the answer to the last question of a kind and drops
//!   the ones before it; [`Visit`] gives up every question of a page as the
//!   page is left.
//!
//! # A request from the application's own page
//!
//! A browser says of each request where it was sent from, and an application
//! that keeps Moth's rule takes one from its own page by that. A browser too
//! old to say so is told apart by the session's token, which
//! [`Client::csrf`] sends in [`CSRF_HEADER`] with each request that changes
//! anything, and never to an address that is not below the client's.
//!
//! # Giving a question up
//!
//! A future of this crate that is dropped is given up: the client under it
//! drops its request, which `lunarlight-egress-fetch` aborts. [`Newest`] and
//! [`Visit`] do that for the two reasons a page has. How long a question may
//! take is the client's under it, which counts the time.
//!
//! A change that was given up may have been made: an abort does not reach
//! back. [`ClientError::may_be_done`] says so of a failure, and an
//! [`Ask::idempotent`] question may be asked again without being done twice.
//!
//! # A client written from a contract
//!
//! `lunarlight-moth-contract` writes a client of an application's own
//! contract, over a transport of the caller's. A [`Client`] is an `Http`
//! itself, so it is that transport in a few lines, and what it adds to a
//! request it adds to that client's too. The two say the same of an answer
//! beside success: a status the caller reads is an answer, but where its
//! body is a problem.
//!
//! With the `problem` feature, which is off by default, a [`ClientError`]
//! explains itself as a `lunarlight_problem::Problem`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod ask;
mod client;
mod document;
mod error;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
#[cfg(feature = "problem")]
mod problem;
mod reading;
mod turns;

pub use ask::Ask;
pub use client::{CSRF_HEADER, Client, ENDED};
pub use document::{Place, Problem};
pub use error::{ClientError, Kind};
pub use reading::{Either, Json, Or, Reading};
pub use turns::{Newest, Until, Visit};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why a
/// question has no answer into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
