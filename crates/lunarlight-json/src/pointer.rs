//! JSON Pointer (RFC 6901): a value of a document named by the keys and
//! indexes on the way to it, written as text, such as `/data/0/status`.
//!
//! A pointer is how one document names a place in another: a patch, a
//! schema's error, a difference between two answers. It is read within the
//! same [`Limits`] as the document it points into, since a pointer deeper
//! than any document may be names nothing, and one longer than any key
//! does not name a key either.

use std::fmt;

use lunarlight_said::{Message, Sentence};

use crate::document::{Document, Node, Step, Value};
use crate::messages;
use crate::options::Limits;

/// A JSON Pointer: the tokens on the way to a value, each a key of an
/// object or an index of an array, held as they read once their escapes
/// are undone.
///
/// The empty pointer names the whole document. Whether a token is a key or
/// an index is the document's to say, so a pointer is resolved against
/// one.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Pointer {
    parts: Vec<String>,
}

impl Pointer {
    /// The pointer to the whole document.
    #[must_use]
    pub const fn root() -> Self {
        Self { parts: Vec::new() }
    }

    /// `text` read as a pointer, within the default [`Limits`].
    ///
    /// # Errors
    ///
    /// As [`parse_within`](Self::parse_within) says.
    pub fn parse(text: &str) -> Result<Self, PointerError> {
        Self::parse_within(text, &Limits::default())
    }

    /// `text` read as a pointer (RFC 6901, section 3): empty, or each token
    /// after a `/`, a `~` written `~0` and a `/` within a token `~1`.
    ///
    /// # Errors
    ///
    /// [`PointerError`], of the kind [`PointerKind::TooLong`] where the
    /// text is longer than `limits` take in bytes, [`PointerKind::TooDeep`]
    /// where it has more tokens than they take in depth, at the `/` of the
    /// first past it, [`PointerKind::Rooted`] where a text that is not
    /// empty does not start with `/`, and [`PointerKind::Escape`] at a `~`
    /// followed by neither `0` nor `1`.
    pub fn parse_within(text: &str, limits: &Limits) -> Result<Self, PointerError> {
        if text.len() > limits.most_bytes() {
            return Err(PointerError::new(PointerKind::TooLong, limits.most_bytes()));
        }
        if text.is_empty() {
            return Ok(Self::root());
        }
        let Some(rest) = text.strip_prefix('/') else {
            return Err(PointerError::new(PointerKind::Rooted, 0));
        };
        let mut tokens = Vec::new();
        let mut at: usize = 1;
        for written in rest.split('/') {
            if tokens.len() == limits.most_depth() {
                return Err(PointerError::new(
                    PointerKind::TooDeep,
                    at.saturating_sub(1),
                ));
            }
            tokens.push(unescaped(written, at)?);
            at = at.saturating_add(written.len()).saturating_add(1);
        }
        Ok(Self { parts: tokens })
    }

    /// The pointer one token deeper: `token` is a key or an index, as it
    /// reads, and is escaped where the pointer is written.
    #[must_use]
    pub fn child(mut self, token: impl Into<String>) -> Self {
        self.parts.push(token.into());
        self
    }

    /// The tokens, from the outermost, as they read.
    pub fn tokens(&self) -> impl Iterator<Item = &str> {
        self.parts.iter().map(String::as_str)
    }

    /// Whether it names the whole document.
    #[must_use]
    pub fn is_root(&self) -> bool {
        self.parts.is_empty()
    }
}

/// The pointer as RFC 6901 writes it, each token escaped.
impl fmt::Display for Pointer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.parts.iter().try_for_each(|token| {
            f.write_str("/")?;
            f.write_str(&token.replace('~', "~0").replace('/', "~1"))
        })
    }
}

/// `written`, a token at the byte `at`, with its escapes undone, `~01`
/// read as `~1` and not as `/`.
fn unescaped(written: &str, at: usize) -> Result<String, PointerError> {
    let mut token = String::with_capacity(written.len());
    let mut characters = written.char_indices();
    while let Some((offset, character)) = characters.next() {
        if character != '~' {
            token.push(character);
            continue;
        }
        match characters.next() {
            Some((_, '0')) => token.push('~'),
            Some((_, '1')) => token.push('/'),
            _ => {
                return Err(PointerError::new(
                    PointerKind::Escape,
                    at.saturating_add(offset),
                ));
            }
        }
    }
    Ok(token)
}

impl Document<'_> {
    /// The value `pointer` names, where there is one (RFC 6901, section 4):
    /// each token is a key of an object, the last member with it as
    /// [`Object::get`](crate::Object::get) has it, or an index of an
    /// array, `0` or digits that do not start with `0`. Nothing where a
    /// token names no member or element, where it is an index of another
    /// spelling, or where it is `-`, which names the element past the
    /// last, that no document holds.
    #[must_use]
    pub fn pointed(&self, pointer: &Pointer) -> Option<Node<'_>> {
        pointer
            .tokens()
            .try_fold(self.root(), |node, token| match node.value() {
                Value::Object(_) => node.get(Step::Key(token)),
                Value::Array(_) => node.get(Step::Index(index(token)?)),
                _ => None,
            })
    }
}

impl Node<'_> {
    /// The pointer that names this value, from the root of its document.
    /// One that [is shadowed](Self::is_shadowed) is named as its path is,
    /// by the key it shares with the member that hides it.
    #[must_use]
    pub fn pointer(&self) -> Pointer {
        let tokens = self.path().into_iter().map(|step| match step {
            Step::Key(key) => key.to_owned(),
            Step::Index(index) => index.to_string(),
        });
        Pointer {
            parts: tokens.collect(),
        }
    }
}

/// `token` read as an array's index: `0`, or digits that do not start with
/// `0`, that a `usize` holds.
fn index(token: &str) -> Option<usize> {
    let digits = !token.is_empty() && token.bytes().all(|byte| byte.is_ascii_digit());
    let canonical = token == "0" || !token.starts_with('0');
    (digits && canonical).then(|| token.parse().ok()).flatten()
}

/// What makes a text no pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PointerKind {
    /// It is longer than the limits take.
    TooLong,
    /// It has more tokens than the limits take in depth.
    TooDeep,
    /// It is not empty and does not start with `/`.
    Rooted,
    /// A `~` is followed by neither `0` nor `1`.
    Escape,
}

impl PointerKind {
    /// The kind's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TooLong => "too_long",
            Self::TooDeep => "too_deep",
            Self::Rooted => "rooted",
            Self::Escape => "escape",
        }
    }
}

impl PointerKind {
    /// What it says, with its id, for whoever puts it into another language.
    #[must_use]
    pub const fn message(self) -> Sentence<'static> {
        match self {
            Self::TooLong => messages::pointer_too_long(),
            Self::TooDeep => messages::pointer_too_deep(),
            Self::Rooted => messages::pointer_rooted(),
            Self::Escape => messages::pointer_escape(),
        }
    }
}

lunarlight_said::says!(PointerKind, PointerError);

/// Why a text is no pointer, and where. It holds the place and never the
/// text: a key may be a credential's name and value both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PointerError {
    kind: PointerKind,
    at: usize,
}

impl PointerError {
    /// The error of `kind` at the byte `at`. The reader makes its own; a
    /// caller makes one to hold a refusal it was told of, or to test what
    /// it does with one.
    #[must_use]
    pub const fn new(kind: PointerKind, at: usize) -> Self {
        Self { kind, at }
    }

    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> PointerKind {
        self.kind
    }

    /// The kind's name, as [`PointerKind::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The byte of the text the fault is at, the first being 0: the `~`, the
    /// `/` of the first token past the depth, or the first byte past the
    /// bound.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.at
    }

    /// What it says, with its id, for whoever puts it into another
    /// language: the kind's message, and the byte.
    #[must_use]
    pub fn message(&self) -> Message<'_> {
        lunarlight_said::joined::at_byte(&self.kind, self.at)
    }
}

impl std::error::Error for PointerError {}

#[cfg(test)]
mod tests;
