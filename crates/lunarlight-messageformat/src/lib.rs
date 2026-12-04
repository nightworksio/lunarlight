//! Layer 2, engines: translated messages, in ICU's `MessageFormat` 1 (MF1) and
//! Unicode `MessageFormat` 2 (MF2), through one syntax tree.
//!
//! - [`Message::parse`] reads either [`Syntax`], and says of everything that
//!   is wrong where it is.
//!
//! The PHP and TypeScript implementations answer the same cases, in
//! `vectors/messageformat/`.

#![forbid(unsafe_code)]

mod error;
mod mf1;
mod mf2;
mod name;
mod number;
mod plural;
mod reader;
mod tree;
mod valid;

pub use error::{ErrorKind, MessageError};
pub use number::{NotANumber, Number};
pub use plural::{Category, PluralRules};
pub use tree::{
    Attribute, Declaration, Expression, Function, Key, Markup, MarkupKind, Message, Operand, Part,
    Pattern, Select, Setting, Span, Syntax, Text, Variant,
};

#[cfg(test)]
mod testing;
