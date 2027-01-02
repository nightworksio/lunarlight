//! The tree both syntaxes are read into.

use std::ops::Range;

use crate::place::Starts;
use crate::{ErrorKind, MessageError, mf1, mf2, valid};

/// The bytes of a message something is about.
pub type Span = Range<usize>;

/// How a message is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Syntax {
    /// MF1, as in `{count, plural, one {# file} other {# files}}`.
    One,
    /// MF2, as in `Hello {$name :string}`.
    Two,
}

/// A message that was read, and that has nothing wrong with it.
///
/// The tree is that of MF2, with one addition: a pattern may choose between
/// variants anywhere in it, because one of MF1 does. What MF1 asks for is
/// written as the functions of MF2 that do it, and what has no such function
/// is in the namespace `icu`.
///
/// ```
/// use lunarlight_messageformat::{Message, Syntax};
///
/// let message = Message::parse("Hello {$name}", Syntax::Two)?;
/// assert_eq!(message.pattern().len(), 2);
///
/// let errors = Message::parse("Hello {name", Syntax::One).unwrap_err();
/// assert_eq!((errors[0].place().line(), errors[0].span()), (1, 11..11));
/// # Ok::<(), Vec<lunarlight_messageformat::MessageError>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    syntax: Syntax,
    declarations: Vec<Declaration>,
    pattern: Pattern,
    /// Where its lines start, for the place of what is wrong when it is
    /// written.
    pub(crate) starts: Starts,
}

impl Message {
    /// The longest message that is read, in bytes.
    pub const MOST_BYTES: usize = 65_536;

    /// How many messages within each other are read.
    pub const MOST_DEPTH: usize = 32;

    /// Reads a message.
    ///
    /// # Errors
    ///
    /// Everything that is wrong with it, in the order it is written: reading
    /// goes on after an error. What the whole message means is only looked at
    /// when all of it could be read. Each error is at its place: its first
    /// byte, on its line, and the line of a message ends at `\n`, `\r\n` or
    /// a lone `\r`.
    pub fn parse(text: &str, syntax: Syntax) -> Result<Self, Vec<MessageError>> {
        if text.len() > Self::MOST_BYTES {
            // The first byte is on the first line, so the lines of a text
            // too long to read are not counted.
            let starts = Starts::default();
            return Err(vec![MessageError::new(
                ErrorKind::TooLong,
                &(0..text.len()),
                &starts,
            )]);
        }
        let starts = Starts::of(text);
        let (declarations, pattern) = match syntax {
            Syntax::One => (Vec::new(), mf1::parse(text, &starts)?),
            Syntax::Two => mf2::parse(text, &starts)?,
        };
        valid::check(&declarations, &pattern, &starts)?;
        Ok(Self {
            syntax,
            declarations,
            pattern,
            starts,
        })
    }

    /// How it was written.
    #[must_use]
    pub fn syntax(&self) -> Syntax {
        self.syntax
    }

    /// What it declares before it says anything.
    #[must_use]
    pub fn declarations(&self) -> &[Declaration] {
        &self.declarations
    }

    /// What it says.
    #[must_use]
    pub fn pattern(&self) -> &[Part] {
        &self.pattern
    }
}

/// What a message says, part by part.
pub type Pattern = Vec<Part>;

/// A part of what a message says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    /// Text, as it is.
    Text(Text),
    /// The value of something.
    Expression(Expression),
    /// A mark in the text.
    Markup(Markup),
    /// One of several patterns. In MF2 it is the whole message.
    Select(Select),
}

/// Text, as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Text {
    /// The text, without what its syntax makes one write around it.
    pub text: String,
    /// Where it is.
    pub span: Span,
}

/// A variable that is given a meaning: `.input` and `.local`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Declaration {
    /// The variable, without its `$`.
    pub name: String,
    /// What it is. An `.input` is about the value of its own name.
    pub value: Expression,
    /// Whether it is an `.input`.
    pub input: bool,
    /// Where it is.
    pub span: Span,
}

/// A value, and what is done to it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Expression {
    /// The value.
    pub operand: Option<Operand>,
    /// What is done to it.
    pub function: Option<Function>,
    /// What else is said of it, which changes nothing.
    pub attributes: Vec<Attribute>,
    /// Where it is.
    pub span: Span,
}

/// A value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operand {
    /// Text that is written in the message.
    Literal(String),
    /// A variable, without its `$`.
    Variable(String),
}

/// What is done to a value.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Function {
    /// Its name, without its `:`.
    pub name: String,
    /// How it is done.
    pub options: Vec<Setting>,
}

/// An option of a function or of a markup.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Setting {
    /// Its name.
    pub name: String,
    /// What it is set to.
    pub value: Operand,
    /// Where it is.
    pub span: Span,
}

/// Something said for people and tools, such as `@translate=no`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Attribute {
    /// Its name, without its `@`.
    pub name: String,
    /// What it is set to.
    pub value: Option<String>,
}

/// A mark in the text, such as where a link starts.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Markup {
    /// What it does.
    pub kind: MarkupKind,
    /// Its name.
    pub name: String,
    /// Its options.
    pub options: Vec<Setting>,
    /// What else is said of it, which changes nothing.
    pub attributes: Vec<Attribute>,
    /// Where it is.
    pub span: Span,
}

/// What a markup does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum MarkupKind {
    /// It opens something: `{#link}`.
    Open,
    /// It closes something: `{/link}`.
    Close,
    /// It stands by itself: `{#image/}`.
    Standalone,
}

impl MarkupKind {
    /// The name it has in every language, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Close => "close",
            Self::Standalone => "standalone",
        }
    }
}

/// One of several patterns, by the value of something.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Select {
    /// What it is chosen by.
    pub selectors: Vec<Expression>,
    /// What there is to choose from.
    pub variants: Vec<Variant>,
    /// Where it is.
    pub span: Span,
}

/// A pattern, and the values it is for.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Variant {
    /// One key for each selector.
    pub keys: Vec<Key>,
    /// What is said for them.
    pub pattern: Pattern,
    /// Where it is.
    pub span: Span,
}

/// A value a variant is for.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Key {
    /// Every value: `*`, or the `other` of MF1.
    Any,
    /// This one: a text, a number or a plural category.
    Literal(String),
}
