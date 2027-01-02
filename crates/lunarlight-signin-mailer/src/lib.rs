//! Layer 3, edges: the notices of a sign-in sent as mail, each written from
//! the application's own wording.
//!
//! `lunarlight-signin` hands what a person is sent to a port, and
//! `lunarlight-mailer` sends mail over an SMTP server or a provider's API.
//! Each works without the other, and [`Notifier`] is the one over the
//! other: the `Notices` a program makes its `Outbox` over.
//!
//! It writes each notice of a password's work, of a second factor and of an
//! access key from the application's `Wording`, and sends a sign-in link's
//! mail as it was worded. A program that signs people in by links alone and
//! has neither of the others words nothing, and takes
//! [`Notifier::lettering`].
//!
//! A notice names the language of its reader, where the application or the
//! request said one. [`Notifier::also`] words every notice in another.
//!
//! What was not sent is answered as `NoticesError`, which holds nothing. Why is
//! told by the notice's kind to what [`Notifier::telling`] names.
//!
//! ```
//! use lunarlight_mailer::{Mailbox, Mailer};
//! use lunarlight_signin::Outbox;
//! use lunarlight_signin_mailer::Notifier;
//! use lunarlight_testkit::{FakeRandom, FakeTransport, StoppedClock};
//!
//! let mailer = Mailer::new(
//!     Mailbox::parse("Notes <hello@notes.example>")?,
//!     "notes.example",
//!     FakeTransport::default(),
//!     StoppedClock::default(),
//!     FakeRandom::seeded(7),
//! )?;
//!
//! // Why a mail was not sent is the notifier's to say, and that a notice was
//! // cut or had no place the outbox's.
//! let notifier = Notifier::lettering(mailer)
//!     .telling(|kind, error| eprintln!("the notice `{kind}` was not sent: {error}"));
//! let outbox = Outbox::new(notifier, |lost| eprintln!("{lost}"));
//! assert!(outbox.finish().is_none());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! With the `problem` feature, which is off by default, a mail that was not
//! sent explains itself as a `lunarlight_problem::Problem` under the
//! application's code.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod notifier;

pub use notifier::Notifier;
