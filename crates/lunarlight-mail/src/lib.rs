//! Layer 2, engines: mail as values. A message written as RFC 5322 writes
//! one, and an SMTP dialogue (RFC 5321) that hands out the bytes to send
//! and reads the bytes received, so it runs over any stream on any runtime
//! and against a recording.
//!
//! ```
//! use jiff::Timestamp;
//! use lunarlight_mail::{Dialogue, Mailbox, Message, MessageId, Opening, Recipients, Step};
//!
//! let from = Mailbox::parse("Releases <releases@example.org>")?;
//! let to = Recipients::new(vec![Mailbox::parse("ops@example.org")?], vec![], vec![])?;
//! let id = MessageId::new("1a2b3c", "example.org")?;
//! let written = Message::new(from, to, id, Timestamp::UNIX_EPOCH)
//!     .subject("Version 2.0 is out")
//!     .text("Read all about it.")
//!     .written(256 * 1024)?;
//! assert!(written.text().contains("\r\nSubject: Version 2.0 is out\r\n"));
//!
//! let (message, envelope) = written.into_parts();
//! let mut dialogue = Dialogue::sending("client.example.org", Opening::Tls, envelope, &message)?;
//! let step = dialogue.receive(b"220 smtp.example.org ESMTP\r\n")?;
//! assert!(matches!(&step, Step::Send(line) if line.expose().as_str() == "EHLO client.example.org\r\n"));
//! // Write each line a `Step::Send` holds, and hand each reply to
//! // `receive`, until `Step::Quit`.
//! # Ok::<(), lunarlight_mail::Error>(())
//! ```
//!
//! What is here:
//!
//! - [`Address`], `local@domain` as a header and an envelope write it, and
//!   [`Mailbox`], an address with the name it is shown by, each read from
//!   what a person types: a dot-atom local part, in ASCII or, for SMTPUTF8,
//!   beyond it, and a domain of host-name labels. Such a domain alone, as
//!   a configuration names an SMTP server's host or the domain mail is
//!   sent as, is told by `lunarlight-idna`'s
//!   [`is_host_name`](lunarlight_idna::host::is_host_name), so the last
//!   label is no number, which an address is written in brackets for.
//! - [`Message`], written with its date, its sender, its recipients
//!   ([`Recipients`]), a subject, a plain-text body and an HTML alternative
//!   in the quoted-printable encoding, its [`MessageId`], what it replies
//!   to, fields of the caller's own, and [`Attachment`]s, each a part of
//!   its own after the text with its media type, its name as RFC 2231
//!   writes it (and as RFC 2047 does, for the readers that read it nowhere
//!   else) and its bytes in base64. An inline part
//!   ([`Attachment::inline`]) is one the HTML shows by its content id, as
//!   `<img src="cid:…">`, written beside the HTML in a `multipart/related`
//!   part (RFC 2387), so a reader of the plain text lists none of them;
//!   [`Message::written`] draws the whole structure. [`Written`] is the
//!   message and its [`Envelope`]. A name or a subject that is not plain
//!   ASCII is written as RFC 2047 encoded-words, and every field is folded
//!   within the 78 characters RFC 5322 asks for. [`unstructured_field`],
//!   [`address_field`], [`quoted_printable`], [`date`] and
//!   [`Attachment::part`] write one part alone.
//! - [`Dialogue`], one SMTP session: `EHLO`, STARTTLS as a [`Step`] the
//!   caller performs, `AUTH` by [`Auth`] (`PLAIN`, `LOGIN` or `XOAUTH2`),
//!   `MAIL FROM`, `RCPT TO` and `DATA` with its lines dot-stuffed
//!   ([`stuffed`]). [`Replies`] reads a server's [`Reply`]s from its bytes.
//! - [`deliver`], which carries a dialogue over a connection a dialer
//!   makes, within the [`Waits`] of each stage.
//!
//! No text a message is handed adds a field, a recipient or a part:
//!
//! - an address holds no space, comma, quote, bracket or control character;
//! - a name holds none that ends a line or a quoted string;
//! - an attachment's name, media type and content id hold none that ends a
//!   line, closes a parameter or names a boundary;
//! - every other text is written so that it ends no line.
//!
//! A message over the bound [`Message::written`] is given is refused before
//! its attachments are written in base64. A message to send holds no CR or
//! LF outside a CRLF pair, so no server reads its end where another does
//! not.
//!
//! A password and a token are [`Secret`](lunarlight_secret::Secret)s, and
//! the `AUTH` lines that carry them hold them as secrets, so no `Debug` or
//! error shows one. An error says what went wrong by its [`Kind`], with
//! the stage of the dialogue, the server's codes and a recipient's place
//! where they are part of it, and never the server's words, which may
//! repeat what the client said.
//!
//! Nothing here opens a connection but [`deliver`], and it only through
//! the `lunarlight_socket::Dialer` it is handed. A caller that holds its own
//! stream drives a [`Dialogue`] itself.
//!
//! [`deliver`] carries a dialogue to its end over a connection to the
//! server's host and port ([`Opening::port`]), TLS from the first byte or
//! begun in place when the dialogue asks, nothing read ahead of TLS and no
//! credential written before it.
//!
//! It waits at each stage as long as RFC 5321 §4.5.3.2 asks, or as its
//! [`Waits`] say, by the caller's clock and timer, so it runs on any runtime
//! and in a test that moves time itself. A connection that fails or a
//! server that falls silent is [`Kind::Unanswered`], and one that fell
//! silent after the whole message was written says that the message may
//! have arrived.
//!
//! With the `vendors` feature, which is off by default, `vendors` hands a
//! message to a mail provider's HTTP API, for a host that cannot open the
//! connection SMTP needs. It is apart from the rest, which names no
//! provider.
//!
//! - Postmark and Resend take its parts as JSON.
//! - Mailgun takes it whole as a file of a form.
//! - Microsoft Graph takes it whole in base64.
//! - Gmail takes it whole as an upload.
//! - Amazon SES takes it whole in a request the caller signs with
//!   `lunarlight_aws`.
//!
//! Each provider's bounds on recipients and size are kept before a request
//! is written. Each answer is read as the message sent, with the provider's
//! id for it, or as a refusal of a known kind: a rejected recipient, a rate
//! limit with the wait asked for, a message too large, a credential
//! refused, a provider that is down.
//!
//! Resend writes each message's `Message-ID` itself, and is asked for it
//! after, so the next message replies to it.
//!
//! A list of providers is asked in turn, the next where one refuses the
//! message for a reason another may not share or leaves it unanswered. Each
//! step hands out the request to send, and the outcome names each provider
//! that may have sent it without saying so.
//!
//! With the `problem` feature, which is off by default, an [`Error`]
//! explains itself as a `lunarlight_problem::Problem`, and so does a
//! `vendors::Error` where `vendors` is on too.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod address;
mod attachment;
mod auth;
mod body;
mod deliver;
mod dialogue;
mod error;
mod header;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod message;
#[cfg(feature = "problem")]
mod problem;
mod reply;
#[cfg(test)]
mod tables;
#[cfg(feature = "vendors")]
pub mod vendors;

pub use address::{Address, MOST_ADDRESS, MOST_DOMAIN, MOST_LABEL, MOST_LOCAL, MOST_NAME, Mailbox};
pub use attachment::{
    Attachment, MIXED_BOUNDARY, MOST_ATTACHMENTS, MOST_BASE64_LINE, MOST_FILENAME, MOST_MEDIA_TYPE,
    RELATED_BOUNDARY,
};
pub use auth::{Auth, Mechanism};
pub use body::{MOST_QUOTED_LINE, quoted_printable};
pub use deliver::{MOST_BLOCK_BYTES, MOST_READ, Waits, deliver};
pub use dialogue::{Dialogue, MOST_LINE, Opening, QUIT, Step, stuffed};
pub use error::{Error, Kind, Stage};
pub use header::{
    MOST_ENCODED_LINE, MOST_ENCODED_WORD, MOST_FIELD_NAME, MOST_HEADER_LINE, address_field,
    unstructured_field,
};
pub use message::{
    BOUNDARY, Envelope, List, MOST_MESSAGE_ID, MOST_RECIPIENTS, Message, MessageId, Position,
    Recipients, Written, date, one_line,
};
pub use reply::{MOST_REPLY, MOST_REPLY_LINE, MOST_REPLY_LINES, Replies, Reply};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// why an address, a mail or a dialogue is refused into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
