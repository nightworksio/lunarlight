//! What an argument, an element or a returned value is.

use std::fmt;

use crate::Location;

/// A value as the source writes it, and where.
///
/// A value that is not written out is never left out: its [`Kind`] says what
/// stands there instead, and [`at`](Self::at) is where. Parentheses around a
/// value are not part of it, so what replaces it stays inside them.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Value {
    /// Where the value is. For a text, its quotes are in it.
    pub at: Location,
    /// What the value is.
    pub kind: Kind,
}

#[cfg(any(feature = "php", feature = "rust", feature = "script"))]
impl Value {
    /// The value as parts of what it is joined into: the values it joins
    /// itself, where it does, as none of those a joined value has is joined.
    pub(crate) fn parts(self) -> Vec<Self> {
        match self.kind {
            Kind::Joined(values) => values,
            _ => vec![self],
        }
    }
}

/// What a [`Value`] is.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Kind {
    /// A string literal.
    Text(Text),
    /// An array, a list, a tuple or an object, with its elements in their
    /// order.
    Array(Vec<Element>),
    /// A number. Its digits are the text at the value's location.
    Number,
    /// `true` or `false`.
    Boolean(bool),
    /// No value at all: `null`.
    Null,
    /// A variable or a constant, or a property or an element of one. A
    /// variable that is a parameter is a [`Parameter`](Self::Parameter).
    Name,
    /// A parameter of a function the value is in: the parameter at `index`
    /// of the declaration at `declaration`. The function may be one around
    /// the one the value is in, where that one sees its parameters, as a
    /// closure does. A parameter that the body gives another value is still
    /// the parameter.
    Parameter {
        /// The place of the function among the
        /// [`declarations`](crate::Facts::declarations).
        declaration: usize,
        /// The place of the parameter among its
        /// [`parameters`](crate::Declaration::parameters).
        index: usize,
    },
    /// Text or other values joined into one, in their order: the operands of
    /// `.` in PHP and of `+` in JavaScript, and what Rust's `concat!` and
    /// `format!` join. Operands that are joined themselves are taken in
    /// here, through parentheses too, so none of these is `Joined`.
    Joined(Vec<Value>),
    /// The values one of which is there, in their order: the two sides of
    /// `?:`, `??` and the `||` of JavaScript, the arms of a `match`, and the
    /// branches of an `if` in Rust. A choice among choices is taken in here,
    /// so none of these is `Choice`.
    Choice(Vec<Value>),
    /// A call, or an object that is made.
    Call,
    /// A function without a name.
    Function,
    /// Anything else. The language's own tree says what. A value that is
    /// joined or chosen inside more than [`MOST_DEPTH`](crate::MOST_DEPTH) others
    /// is one too.
    Other,
}

impl Kind {
    /// The kind's name, in `snake_case`: the same in every language, as a
    /// vector spells it.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Text(_) => "text",
            Self::Array(_) => "array",
            Self::Number => "number",
            Self::Boolean(_) => "boolean",
            Self::Null => "null",
            Self::Name => "name",
            Self::Parameter { .. } => "parameter",
            Self::Joined(_) => "joined",
            Self::Choice(_) => "choice",
            Self::Call => "call",
            Self::Function => "function",
            Self::Other => "other",
        }
    }
}

/// One element of a [`Kind::Array`].
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Element {
    /// Where the element is, from its key to the end of its value. The comma
    /// after it, and a comment beside it, are not in it.
    pub at: Location,
    /// Its key, where it is written with one.
    pub key: Option<Value>,
    /// Its value.
    pub value: Value,
    /// Whether `value` is an array whose elements are taken in here: the
    /// `...$more` of PHP.
    pub spread: bool,
}

/// A string literal: its quotes and what is between them.
///
/// Source code holds passwords it should not, so `Debug` writes the length
/// of a text and never the text.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Text {
    /// How the literal is written.
    pub quote: Quote,
    /// What the literal holds, in order. One with nothing in it has no piece.
    pub pieces: Vec<Piece>,
}

impl Text {
    /// The literal `written` is as it stands, between `quote`: one whose
    /// source holds no escape and no expression, so its bytes are its text.
    #[cfg(any(feature = "php", feature = "rust", feature = "script"))]
    pub(crate) fn of(written: &str, quote: Quote) -> Self {
        Self {
            quote,
            pieces: Piece::some(written.as_bytes()),
        }
    }

    /// The text, with every escape decoded, where it is known from the source
    /// alone. A literal with an expression in it has no such text, and neither
    /// has one whose bytes are not UTF-8.
    #[must_use]
    pub fn value(&self) -> Option<&str> {
        match self.pieces.as_slice() {
            [] => Some(""),
            [Piece::Text(text)] => Some(text),
            _ => None,
        }
    }
}

/// How a string literal is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Quote {
    /// Between single quotes.
    Single,
    /// Between double quotes.
    Double,
    /// Between backticks. In PHP, this is a command for the shell.
    Backtick,
    /// A heredoc: `<<<NAME`.
    Heredoc,
    /// A nowdoc: `<<<'NAME'`.
    Nowdoc,
    /// With no escapes: the `r"…"` of Rust.
    Raw,
    /// Without quotes: text that stands outside the code, such as the HTML
    /// around a `<?php` block, or the name of a property. What HTML escapes is
    /// left as it is written.
    Bare,
}

/// One piece of a [`Text`].
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Piece {
    /// Text, with every escape decoded.
    Text(String),
    /// Bytes that are not UTF-8, which an escape can write.
    Bytes(Vec<u8>),
    /// An expression whose value is put here.
    Expression(Location),
}

impl fmt::Debug for Piece {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) if text.len() == 1 => formatter.write_str("Text(1 byte)"),
            Self::Text(text) => write!(formatter, "Text({} bytes)", text.len()),
            Self::Bytes(bytes) if bytes.len() == 1 => formatter.write_str("Bytes(1 byte)"),
            Self::Bytes(bytes) => write!(formatter, "Bytes({} bytes)", bytes.len()),
            Self::Expression(at) => formatter.debug_tuple("Expression").field(at).finish(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Lines;

    /// A text of `pieces`.
    fn text(pieces: Vec<Piece>) -> Text {
        Text {
            quote: Quote::Single,
            pieces,
        }
    }

    #[test]
    fn every_kind_is_named_as_a_vector_spells_it() {
        let value = || Value {
            at: Location {
                start: 0,
                end: 0,
                position: lunarlight_lines::Position::new(1, 1),
            },
            kind: Kind::Null,
        };
        let kinds = [
            Kind::Text(text(Vec::new())),
            Kind::Array(Vec::new()),
            Kind::Number,
            Kind::Boolean(true),
            Kind::Null,
            Kind::Name,
            Kind::Parameter {
                declaration: 0,
                index: 0,
            },
            Kind::Joined(vec![value()]),
            Kind::Choice(vec![value()]),
            Kind::Call,
            Kind::Function,
            Kind::Other,
        ];
        assert_eq!(
            kinds.iter().map(Kind::name).collect::<Vec<_>>(),
            [
                "text",
                "array",
                "number",
                "boolean",
                "null",
                "name",
                "parameter",
                "joined",
                "choice",
                "call",
                "function",
                "other",
            ]
        );
    }

    #[test]
    fn a_text_is_known_where_the_source_alone_says_it() {
        let expression = Piece::Expression(Lines::new("$a").locate(0..2));
        let hello = Piece::Text("hello".to_owned());
        assert_eq!(text(vec![]).value(), Some(""));
        assert_eq!(text(vec![hello.clone()]).value(), Some("hello"));
        assert_eq!(text(vec![Piece::Bytes(vec![0xff])]).value(), None);
        assert_eq!(text(vec![expression.clone()]).value(), None);
        assert_eq!(text(vec![hello, expression]).value(), None);
    }

    #[test]
    fn debug_writes_the_length_of_a_text_and_never_the_text() {
        let at = Lines::new("$a").locate(0..2);
        let pieces = vec![
            Piece::Text("hunter2".to_owned()),
            Piece::Bytes(b"hunter\xff".to_vec()),
            Piece::Expression(at),
        ];
        let written = format!("{:?}", text(pieces));
        assert!(!written.contains("hunter"), "{written}");
        assert!(written.contains("Text(7 bytes), Bytes(7 bytes), Expression(Location {"));
        let one = format!(
            "{:?}",
            text(vec![Piece::Text("a".to_owned()), Piece::Bytes(vec![0xff])])
        );
        assert!(one.contains("Text(1 byte), Bytes(1 byte)"), "{one}");
    }
}
