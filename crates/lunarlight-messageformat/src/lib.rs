//! Layer 2, engines: translated messages, in ICU's `MessageFormat` 1 (MF1) and
//! Unicode `MessageFormat` 2 (MF2), through one syntax tree.
//!
//! - [`Message::parse`] reads either [`Syntax`], and says of everything that
//!   is wrong where it is.
//! - [`Message::arguments`] is what a message needs, [`Message::check`] what is
//!   wrong with it in its language, and [`Message::compare`] what is wrong with
//!   it as a translation.
//! - [`Formatter`] writes a message, as text or in parts.
//! - [`PluralRules`] are those of every language in CLDR.
//!
//! The PHP and TypeScript implementations answer the same cases, in
//! `vectors/messageformat/`.

#![forbid(unsafe_code)]

mod arguments;
mod check;
#[cfg(feature = "dates")]
mod dates;
mod error;
mod format;
mod function;
mod locales;
mod localize;
mod markup;
mod mf1;
mod mf2;
mod name;
mod number;
mod numeric;
mod plural;
#[cfg(feature = "problem")]
mod problem;
mod reader;
mod tree;
mod valid;
mod value;

pub use arguments::{Argument, ArgumentKind};
pub use check::{Finding, FindingKind};
pub use error::{ErrorKind, MessageError};
pub use format::{Formatted, FormattedPart, Formatter};
pub use function::{Call, Direction, Functions, Options, Resolved};
pub use number::{NotANumber, Number};
pub use plural::{Category, PluralRules};
pub use tree::{
    Attribute, Declaration, Expression, Function, Key, Markup, MarkupKind, Message, Operand, Part,
    Pattern, Select, Setting, Span, Syntax, Text, Variant,
};
pub use value::{Arguments, Value};

#[cfg(test)]
mod testing;
