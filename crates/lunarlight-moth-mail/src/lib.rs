//! Moth's mail: a mailer an application builds once, over an SMTP server
//! where its host opens connections and over a provider's HTTP API where
//! it does not, the mail an application composes, and the notices of its
//! sign-in written from its own wording.
//!
//! A message, its addresses, its bounds, the SMTP dialogue and each
//! provider's request and answer are `lunarlight-mail`'s, which any
//! service takes; this crate hands them to an application: one value in
//! its context that sends, on every host alike.
//!
//! ```
//! use lunarlight_http::{Headers, Method, Response};
//! use lunarlight_moth_mail::{Api, Apis, Mail, Mailbox, Mailer};
//! use lunarlight_secret::Secret;
//! use lunarlight_testkit::{FakeClock, FakeRandom, ScriptedHttp, answered};
//!
//! const POSTMARK: &str = "https://api.postmarkapp.com/email";
//! let json = Headers::received([("Content-Type", "application/json")]);
//! let taken = Response::new(200, json, r#"{"MessageID":"b7bc2f4a"}"#);
//! let http = ScriptedHttp::default().answering(Method::Post, POSTMARK, taken);
//!
//! let api = Api::postmark(Secret::named("POSTMARK_TOKEN", "server-token".to_owned()))?;
//! let mailer = Mailer::new(
//!     Mailbox::parse("Notes <hello@notes.example>")?,
//!     "notes.example",
//!     Apis::new(vec![api], &http)?,
//!     FakeClock::default(),
//!     FakeRandom::seeded(7),
//! )?;
//!
//! let mail = Mail::new("ada@example.test", "Your export is ready", "It waits for you.")?;
//! let carried = answered(mailer.send(mail))??;
//! assert_eq!(carried.by(), "postmark");
//! assert_eq!(carried.id(), Some("b7bc2f4a"));
//! assert_eq!(http.finish(), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # What is here
//!
//! - [`Mailer`]: whom the application's mail is from, the domain its
//!   messages' ids are written at, and the transport it leaves through,
//!   with the host's clock and random bytes. Each mail is dated, known by
//!   an id of 128 random bits, and held to [`MOST_MESSAGE_BYTES`] unless
//!   the application says another.
//! - [`Mail`]: a mail the application composed, its recipients, its
//!   subject, its text and its HTML part.
//! - [`Transport`], the port a written message leaves through, with
//!   [`DynTransport`], the [`Outgoing`] message it is handed and the
//!   [`Carried`] it answers. Two are here, and an application may write
//!   its own.
//! - [`Smtp`]: a server mail is submitted to, with TLS from the first
//!   byte, STARTTLS or a plain session as its [`Opening`] says, signing
//!   in by an [`Auth`], waiting as its [`Waits`] say. [`Smtp::over`]
//!   hands it the host's dialer, clock and timer.
//! - [`Apis`]: the [`Api`]s of Postmark, Resend, Mailgun, Microsoft
//!   Graph and Gmail over the host's HTTP client, the next asked where
//!   one refuses the mail for a reason another may not share, or does
//!   not answer.
//! - [`Template`]: what a mail says, written once, with [`LINK_MARK`]
//!   where a link goes, which is written escaped into its HTML part.
//! - [`MailError`]: why a mailer was not made or a mail not sent, its
//!   [`MailErrorKind`], whether the same mail may pass later, the wait a
//!   provider asked for, and whether the mail may have arrived all the
//!   same. [`MailError::failure`] answers it as a queue's handler and a
//!   workflow's step answer a try.
//! - With the `auth` feature, which is off by default, `Notifier`: the
//!   `Sender` of `lunarlight-moth-auth` over a mailer, which writes each
//!   notice of a password's work from the application's `Wording` and
//!   sends a sign-in link's mail as it was worded.
//!
//! # What a mail may hold
//!
//! Every address is read as `lunarlight-mail` reads a mailbox: one
//! address, with no line break, comma or second address in it. A subject
//! is written as one line, and every other text so that it ends no line.
//! So no text an application hands over, a person's address among them,
//! adds a field, a recipient or a part.
//!
//! A mail names at most the recipients `lunarlight-mail` lets a message
//! name, each once, and is refused where it is written longer than the
//! mailer's bound. A provider's own bounds on recipients and size hold
//! beside them.
//!
//! # Credentials
//!
//! A password, a token and a provider's key are each a
//! `lunarlight_secret::Secret`, held by the [`Auth`] or the [`Api`] the
//! application makes with it. No `Debug` here shows one.
//!
//! A credential bound to hosts signs in to those hosts alone: where the
//! SMTP server is not one of them, nothing is dialed. Over a plain
//! session no credential is sent at all.
//!
//! A provider's credential is written into the requests of its own API
//! and no other. Amazon SES signs each request with keys of its own, so
//! its API is refused here: an application sends through SES by its SMTP
//! interface, or by a [`Transport`] of its own that signs.
//!
//! # What is not printed
//!
//! A mail holds a sign-in link as often as anything, and an address
//! names a person. So the `Debug` of a [`Mail`] and of an [`Outgoing`]
//! message shows lengths and counts alone.
//!
//! A [`MailError`] says what went wrong by its kind, with the stage of
//! the SMTP dialogue, the server's codes, the provider and its status,
//! and never an address, a link or what a server said. Its `Display` and
//! its `Debug` are written to a log as they are.
//!
//! # Hosts
//!
//! The transport is the host's to give. A native process dials its SMTP
//! server through the dialer of its host. A host that opens no such
//! connection, a Worker among them, sends through a provider's API with
//! its HTTP client. Either way the port is handed over through
//! `lunarlight-egress`, which holds it to the application's policy.
//!
//! A feature crate is a part an application may leave out, builds for
//! both wasm32 targets, and reaches no runtime. This one names the
//! components, `pace` for the failure a job answers among them. Its row
//! in the architecture table lists no outside crate.
//!
//! With its `auth` feature it names `lunarlight-moth-auth` too, whose
//! port it implements. It is the one feature crate that names another:
//! it stands a rank above the others in the table, and
//! `lunarlight-moth-auth` does not return the edge.
//!
//! With the `problem` feature, on by default as Moth's core has it, a
//! [`MailError`] explains itself as a `lunarlight_problem::Problem`
//! under the application's code, its own sentence the detail.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod apis;
mod error;
mod mail;
mod mailer;
#[cfg(feature = "auth")]
mod notice;
#[cfg(feature = "problem")]
mod problem;
mod smtp;
mod template;
mod transport;

#[cfg(test)]
mod testing;

pub use apis::Apis;
pub use error::{MailError, MailErrorKind};
pub use lunarlight_mail::vendors::{Api, Provider};
pub use lunarlight_mail::{Auth, Mailbox, Opening, Waits};
pub use mail::{MOST_MESSAGE_BYTES, Mail};
pub use mailer::Mailer;
#[cfg(feature = "auth")]
pub use notice::{Notifier, TOKEN_PARAMETER, Wording};
pub use smtp::{OverSmtp, SMTP, Smtp};
pub use template::{LINK_MARK, Template};
pub use transport::{Carried, DynTransport, Outgoing, Transport};
