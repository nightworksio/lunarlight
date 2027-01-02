//! Layer 0, base: what was said to a person, before it is put into a
//! language.
//!
//! An error that is written into a sentence where it arises can be shown in
//! one language, and nobody after it can tell the sentence from the values
//! in it. So a value that a person reads carries what was said as an id and
//! its arguments beside the English, and whoever shows it decides the
//! language last.
//!
//! - [`Said`] is a message's id with its arguments, each by its name. It
//!   says nothing in any language.
//! - [`Argument`] is a value of a closed set: a text, a [`Phrase`] the
//!   application wrote itself, a whole number, a decimal as it is written,
//!   an instant, a length of time, a size in bytes, a list of texts, a name
//!   that is never translated, and another message.
//! - [`Marking`] says of each argument whether it is public. A private one
//!   leaves neither in [`Said::json`] nor in a `Debug`: a null stands in its
//!   place, or `[withheld]`.
//! - [`Said::fields`] is what was said as the fields of a line of a log and
//!   the attributes of a span, `message.id` and each public argument, each a
//!   [`Field`] written as the JSON writes it. A private one is left out.
//! - [`Message`] is a [`Said`] with its English, which its `Display` writes.
//! - [`Sentence`] is a [`Message`] with no private argument, for what leaves
//!   the program in English.
//! - [`Says`] is what a type implements that a message can be made of, and
//!   [`says!`] writes it, with the type's `Display`, from one method that
//!   answers the [`Message`].
//!
//! ```
//! use lunarlight_said::{Message, Says, Whole};
//!
//! let most = Whole::from(128_u8);
//! let long = Message::new("acme.name.too_long", format!("the name is longer than {most} bytes"))
//!     .public("most", most)
//!     .private("name", "Robert");
//! assert_eq!(long.to_string(), "the name is longer than 128 bytes");
//! assert_eq!(
//!     long.said().json(),
//!     r#"{"id":"acme.name.too_long","arguments":{"most":128,"name":null}}"#
//! );
//! ```
//!
//! # Words of the application's own
//!
//! A phrase an application words itself, from its own settings say, is a
//! [`Phrase`] and no [`Message`]. No catalog has it, and a message within a
//! sentence that no catalog has in the reader's language sends the whole
//! sentence to English. A phrase is written as it is in every language.
//!
//! # A credential is no argument
//!
//! A value becomes an [`Argument`] by a conversion of its own type, and no
//! type that holds a credential has one: `lunarlight-secret` says so of its
//! own in an example that does not compile. There is none from whatever has
//! a `Display`, which would take a credential's marker for a text.
//!
//! # The English
//!
//! The functions that make a crate's messages are written by
//! `lunarlight-catalog` from the crate's `messages/en.toml`, and never by
//! hand. What they write a value with is here, so that it is written the
//! same in each: [`Whole::grouped`] with a comma between each three digits,
//! and the `Display` of [`List`], [`Lasting`] and [`ByteSize`].
//!
//! # What several crates say alike
//!
//! A sentence many crates say is said by this crate's own catalog, once, so
//! that it is put into each language one way whichever crate said it:
//! [`joined`] joins what a crate said to why, or to where; [`refused`] holds
//! the refusals every reader of a text gives; [`explained`] what a problem
//! says of them. [`MESSAGES`] is the catalog, for an application to add.
//!
//! The crate names nothing. The TypeScript package answers the same cases,
//! in `vectors/said/`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

// The code written from the catalog names this crate as every crate's does.
extern crate self as lunarlight_said;

mod argument;
pub mod explained;
mod fields;
pub mod joined;
mod json;
mod message;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
pub mod refused;
mod said;
mod sentence;

pub use argument::{
    Argument, ByteSize, Decimal, Instant, Lasting, List, Name, Phrase, TimeUnit, Whole,
};
pub use fields::Field;
pub use message::{Message, Says};
pub use said::{Given, Marking, Said};
pub use sentence::{Open, Sentence};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts what
/// several crates say alike into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
