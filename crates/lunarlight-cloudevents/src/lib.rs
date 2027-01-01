//! Layer 1, values: an event as CloudEvents 1.0 writes one, read and
//! written as JSON, as a batch in JSON, and over HTTP.
//!
//! An event one system tells another needs an envelope both know: what
//! happened, where, when, and an id to tell it from the next.
//! [CloudEvents](https://github.com/cloudevents/spec/tree/v1.0.2) is the
//! standard one, which brokers, clouds and frameworks read already. This
//! crate is its format and its HTTP binding, and no transport: a queue, a
//! webhook or a test hands it bytes and headers, and is handed them.
//!
//! - [`Event`] is one event. [`Event::new`] takes the three attributes
//!   every event has, and each `with_…` one more, held to the
//!   specification's rule for it as it is given: so an [`Event`] there is
//!   can always be written.
//! - [`Event::from_json`] and [`Event::to_json`] are the JSON event format,
//!   and [`Event::batch_from_json`] and [`Event::batch_to_json`] its batch.
//!   [`Event::each_of_batch`] answers for each event of a batch by itself.
//! - [`Message`] is an event over HTTP, in its binary, its structured or
//!   its batched [`Mode`], and [`Received::read`] reads a request or a
//!   response in whichever it came.
//! - [`Event::with_trace`] and [`Event::trace`] carry the W3C Trace Context
//!   of the span an event was made in, as the distributed tracing extension
//!   has it, so a trace follows an event over any hop.
//!
//! # Attributes and extensions
//!
//! `id`, `source`, `type`, `datacontenttype`, `dataschema`, `subject` and
//! `time` are held to their types: a text without control characters or
//! code points that are none, a reference or an absolute URI of RFC 3986, a
//! media type, a moment of RFC 3339. A time is kept as it was written, and
//! [`Event::moment`] reads it.
//!
//! Any other attribute is an extension, and is kept whether anybody here
//! knows it or not: a [`Value`] that is a boolean, a whole number of 32 bits
//! or a text. A message in the binary mode has a text for each, so a
//! [`Value`] is asked for the type its definition gives it.
//!
//! # Data
//!
//! [`Data`] is a value of JSON, a text or bytes, as the media type says. A
//! value of JSON is the text that writes it, passed on byte for byte: a
//! number past what a double holds and the order of an object's members
//! come through unchanged, and an application reads it with the reader of
//! its choice. In HTTP's binary mode the body of any type but JSON's is
//! bytes, which a document then holds as `data_base64`.
//!
//! # A stranger's event
//!
//! What is read is bounded by [`Limits`]: its bytes, its depth, the
//! extensions of an event and the events of a batch. A name given twice is
//! refused, since two readers could read it as two events, and a batch is
//! read whole or not at all, unless it is read by [`Event::each_of_batch`].
//!
//! An [`Error`] says why by a [`Kind`], names the attribute it is about and
//! its event's place in a batch, and never a value: an event may carry a
//! credential. The `Debug` of an [`Event`], its [`Data`] and a [`Value`]
//! show names and lengths for the same reason. With the `problem` feature,
//! which is off by default, an [`Error`] explains itself as a
//! `lunarlight_problem::Problem`.
//!
//! ```
//! use lunarlight_cloudevents::{Data, Event, Limits, Message, Mode, Received};
//!
//! let limits = Limits::new();
//! let event = Event::new("7f3a", "/orders", "com.example.order.placed")?
//!     .with_time("2026-12-26T09:30:00Z")?
//!     .with_extension("tenant", "acme")?
//!     .with_json(None, r#"{"total":1250}"#, &limits)?;
//!
//! // Over HTTP, its attributes in headers and its data the body.
//! let message = Message::binary(&event)?;
//! assert_eq!(message.body, br#"{"total":1250}"#);
//!
//! let received = Received::read(&message.headers, &message.body, &limits)?;
//! assert_eq!(received.mode, Mode::Binary);
//! let read = &received.events[0];
//! assert_eq!(read.event_type(), "com.example.order.placed");
//! assert_eq!(read.content_type(), Some("application/json"));
//! assert_eq!(read.data(), Some(&Data::Json(r#"{"total":1250}"#.to_owned())));
//!
//! let refused = Event::from_json(br#"{"specversion":"1.0","id":"7f3a"}"#, &limits);
//! assert_eq!(
//!     refused.unwrap_err().to_string(),
//!     "source: a required attribute is missing"
//! );
//! # Ok::<(), lunarlight_cloudevents::Error>(())
//! ```

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod document;
mod error;
mod event;
mod limits;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod message;
#[cfg(feature = "problem")]
mod problem;
#[cfg(test)]
mod tables;
#[cfg(test)]
mod testing;
mod value;

pub use document::{BATCH_JSON, EVENT_JSON};
pub use error::{Error, Kind};
pub use event::{Data, Event, SPEC_VERSION};
pub use limits::Limits;
pub use message::{HEADER_PREFIX, Message, Mode, Received};
pub use value::{MOST_NAME_BYTES, Value};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why an
/// event is not read or not made into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
