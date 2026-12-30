//! Layer 3, edges: a mailer a program builds once, over an SMTP server where
//! its host opens connections and over a provider's HTTP API where it does
//! not, the mail an application composes, and the wording of the notices it
//! sends.
//!
//! A message, its addresses, its bounds, the SMTP dialogue and each
//! provider's request and answer are `lunarlight-mail`'s, which does no I/O;
//! this crate sends them: one value that dates, names and hands over each
//! mail, on every host alike.
//!
//! ```
//! use lunarlight_http::{Headers, Method, Response};
//! use lunarlight_mailer::{Api, Apis, Mail, Mailbox, Mailer};
//! use lunarlight_secret::Secret;
//! use lunarlight_testkit::{FakeRandom, ScriptedHttp, StoppedClock, answered};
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
//!     StoppedClock::default(),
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
//! - [`Ways`]: a mailer set up by its program's environment. The program
//!   names what it can send through, a server, a provider's API or either,
//!   and `MAIL_THROUGH` which of them it does. Each variable is asked of the
//!   `Reader` of `lunarlight-settings` that reads the program's others, so
//!   every one that is missing or wrong is told in one error, by its name
//!   and never by its value.
//! - [`Template`]: what a mail says, written once, with [`LINK_MARK`]
//!   where a link goes, which is written escaped into its HTML part.
//! - [`MailError`]: why a mailer was not made or a mail not sent, its
//!   [`MailErrorKind`], whether the same mail may pass later, the wait a
//!   provider asked for, and whether the mail may have arrived all the
//!   same. [`MailError::failure`] answers it as a queue's handler and a
//!   workflow's step answer a try.
//! - [`Wording`]: what each notice of a sign-in says, a link's addressed at
//!   the application's own callback, and [`Worded`], one that leaves none
//!   out, which writes each as a [`Mail`]. A notice with no wording is
//!   refused as the program starts, and never as it is sent; a program that
//!   has none of a kind, such as no passkeys, says so.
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
//! With the `problem` feature, which is off by default, a [`MailError`]
//! explains itself as a `lunarlight_problem::Problem` under the
//! application's code, its own sentence the detail.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod apis;
mod error;
mod mail;
mod mailer;
#[cfg(feature = "problem")]
mod problem;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod settings;
mod smtp;
mod template;
mod transport;
mod wording;

#[cfg(test)]
mod testing;

pub use apis::Apis;
pub use error::{MailError, MailErrorKind};
pub use mail::{MOST_MESSAGE_BYTES, Mail};
pub use mailer::Mailer;
pub use settings::{AnyTransport, Ways};
pub use smtp::{OverSmtp, SMTP, Smtp};
pub use template::{LINK_MARK, NAME_MARK, Template};
pub use transport::{Carried, DynTransport, Outgoing, Transport};
pub use wording::{TOKEN_PARAMETER, Worded, Wording};

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own.
pub use lunarlight_mail::vendors::Api;
pub use lunarlight_mail::{Auth, Mailbox, Opening, Waits};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// why a mail was not sent and what a setting has to be into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
