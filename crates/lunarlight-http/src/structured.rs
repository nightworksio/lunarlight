//! Structured field values (RFC 9651): the one grammar newer fields are
//! written in, read and written as RFC 9651 says, so that a field read here
//! and written back is the field a peer wrote.
//!
//! A field is a list, a dictionary or an item, and which one is a property
//! of the field, not of its text: the caller names it by calling
//! [`parse_list`], [`parse_dictionary`] or [`parse_item`]. The value of a
//! field sent on several lines is those lines joined by `, `, as
//! [`Headers::all`](crate::Headers::all) gives them.
//!
//! Reading takes time and memory linear in the text, and a key named twice
//! is found through an index, not by a search of what came before. A text
//! that is not wholly in the grammar is refused whole, as RFC 9651 asks:
//! the field is then ignored, never half-read.
//!
//! A value may be anything its writer put there, a credential included, so
//! the `Debug` of a string, a token or a byte sequence shows its length and
//! not what it holds.

use std::fmt;

use lunarlight_secret::REDACTED;

use crate::response::bytes;

mod parse;
mod write;

pub use parse::{parse_dictionary, parse_item, parse_list};
pub use write::{write_dictionary, write_list};

/// The largest integer RFC 9651 writes, 15 digits: what a double holds
/// exactly, so every implementation reads the same number.
pub const MOST_INTEGER: i64 = 999_999_999_999_999;

/// The most thousandths a decimal holds: 12 digits before its point and 3
/// after.
const MOST_THOUSANDTHS: i64 = 999_999_999_999_999;

/// One bare item: a value without its parameters.
#[derive(Clone, PartialEq, Eq)]
pub enum Bare {
    /// An integer, at most [`MOST_INTEGER`] either side of zero.
    Integer(i64),
    /// A decimal of up to 12 digits before its point and 3 after it.
    Decimal(Decimal),
    /// A string of printable ASCII, from space to `~`.
    String(String),
    /// A token: a name written without quotes, such as `sha-256`.
    Token(String),
    /// A byte sequence, written in base64 between colons.
    Bytes(Vec<u8>),
    /// A boolean, `?1` or `?0`.
    Boolean(bool),
    /// A date, in seconds since the Unix epoch, written `@` and the
    /// integer.
    Date(i64),
    /// A string of any Unicode text, written `%"…"` with each byte that is
    /// not printable ASCII percent-encoded.
    DisplayString(String),
}

/// The value's kind, and its length for what may hold a credential.
impl fmt::Debug for Bare {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let hidden = |f: &mut fmt::Formatter<'_>, kind: &str, length: usize| {
            write!(f, "{kind}({REDACTED}, {length} {})", bytes(length))
        };
        match self {
            Self::Integer(number) => write!(f, "Integer({number})"),
            Self::Decimal(decimal) => write!(f, "Decimal({decimal})"),
            Self::String(text) => hidden(f, "String", text.len()),
            Self::Token(token) => hidden(f, "Token", token.len()),
            Self::Bytes(bytes) => hidden(f, "Bytes", bytes.len()),
            Self::Boolean(flag) => write!(f, "Boolean({flag})"),
            Self::Date(seconds) => write!(f, "Date({seconds})"),
            Self::DisplayString(text) => hidden(f, "DisplayString", text.len()),
        }
    }
}

/// A decimal as RFC 9651 holds one: a whole number of thousandths, so it is
/// exact and is written as it was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Decimal(i64);

impl Decimal {
    /// The decimal of `thousandths`, such as `1500` for `1.5`, where it has
    /// at most 12 digits before its point.
    #[must_use]
    pub const fn from_thousandths(thousandths: i64) -> Option<Self> {
        if thousandths.unsigned_abs() > MOST_THOUSANDTHS.unsigned_abs() {
            None
        } else {
            Some(Self(thousandths))
        }
    }

    /// The decimal in thousandths.
    #[must_use]
    pub const fn thousandths(self) -> i64 {
        self.0
    }
}

/// As RFC 9651 writes it: at least one digit after the point, and no zero
/// after the last that is not.
impl fmt::Display for Decimal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let magnitude = self.0.unsigned_abs();
        let fraction = format!("{:03}", magnitude % 1000);
        let fraction = fraction.trim_end_matches('0');
        let fraction = if fraction.is_empty() { "0" } else { fraction };
        write!(f, "{sign}{}.{fraction}", magnitude / 1000)
    }
}

/// The parameters of an item or an inner list, in the order they were
/// written, each key once.
pub type Parameters = Vec<(String, Bare)>;

/// An item: a bare item with its parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// The value.
    pub bare: Bare,
    /// Its parameters.
    pub parameters: Parameters,
}

impl Item {
    /// `bare`, without parameters.
    #[must_use]
    pub const fn new(bare: Bare) -> Self {
        Self {
            bare,
            parameters: Vec::new(),
        }
    }

    /// The value of the parameter `key`, where it has one.
    #[must_use]
    pub fn parameter(&self, key: &str) -> Option<&Bare> {
        parameter(&self.parameters, key)
    }
}

/// An inner list: items within parentheses, with the list's own
/// parameters.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InnerList {
    /// The items, in order.
    pub items: Vec<Item>,
    /// The list's parameters.
    pub parameters: Parameters,
}

impl InnerList {
    /// The value of the list's parameter `key`, where it has one.
    #[must_use]
    pub fn parameter(&self, key: &str) -> Option<&Bare> {
        parameter(&self.parameters, key)
    }
}

/// A member of a list or a dictionary: an item or an inner list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Member {
    /// An item.
    Item(Item),
    /// An inner list.
    InnerList(InnerList),
}

/// A list's members, in order.
pub type List = Vec<Member>;

/// A dictionary's members, in the order their keys were first written,
/// each key once.
pub type Dictionary = Vec<(String, Member)>;

/// The value of `key` among `parameters`.
fn parameter<'p>(parameters: &'p [(String, Bare)], key: &str) -> Option<&'p Bare> {
    parameters
        .iter()
        .find(|(held, _)| held == key)
        .map(|(_, value)| value)
}

/// Why a field could not be read, or a value written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum StructuredError {
    /// The text is not in RFC 9651's grammar for the field's type. `at` is
    /// the byte where reading stopped.
    Malformed {
        /// The byte where reading stopped, from the start of the text.
        at: usize,
    },
    /// A value RFC 9651 cannot write: a key or token outside its alphabet,
    /// a string with a character that is not printable ASCII, or a number
    /// past the largest it writes.
    Unwritable,
}

impl StructuredError {
    /// The reason's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Malformed { .. } => "malformed",
            Self::Unwritable => "unwritable",
        }
    }

    /// The byte where reading stopped, or `None` for a value that is not
    /// written, which no byte of a field is the fault of.
    #[must_use]
    pub const fn at(self) -> Option<usize> {
        match self {
            Self::Malformed { at } => Some(at),
            Self::Unwritable => None,
        }
    }
}

/// The reason and where, never the field: a field may carry a credential.
impl fmt::Display for StructuredError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed { at } => write!(
                f,
                "the field is not written as RFC 9651 writes one, at byte {at}"
            ),
            Self::Unwritable => f.write_str("the value is not one RFC 9651 can write"),
        }
    }
}

impl std::error::Error for StructuredError {}

/// Whether `name` is a key (RFC 9651 §3.1.2): a lower-case letter or `*`,
/// then lower-case letters, digits, `_`, `-`, `.` and `*`. A security
/// header names a report group and a browser feature in one.
pub(crate) fn is_key(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes.next().is_some_and(key_start) && bytes.all(key_byte)
}

/// Whether `byte` may open a key.
const fn key_start(byte: u8) -> bool {
    byte.is_ascii_lowercase() || byte == b'*'
}

/// Whether `byte` may stand in a key after its first.
const fn key_byte(byte: u8) -> bool {
    byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b'-' | b'.' | b'*')
}

/// Whether `byte` may stand in a token after its first: a token character
/// of RFC 9110, a colon or a slash.
fn token_byte(byte: u8) -> bool {
    crate::field::tchar(char::from(byte)) || matches!(byte, b':' | b'/')
}

#[cfg(test)]
mod tests;
