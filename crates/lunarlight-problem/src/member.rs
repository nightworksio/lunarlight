//! The members a problem's document holds beside its own: extension
//! members, as RFC 9457 names them.

use std::fmt;

use serde_json::value::RawValue;

/// How many extension members a problem holds at most.
pub const MOST_MEMBERS: usize = 16;

/// How many bytes the name of an extension member is at most.
pub const MOST_MEMBER_NAME: usize = 64;

/// How many bytes the value of an extension member is at most, as the
/// JSON text it is written as.
pub const MOST_MEMBER_BYTES: usize = 65_536;

/// How deep the arrays and objects of an extension member's value nest at
/// most.
pub const MOST_MEMBER_DEPTH: usize = 32;

/// The members a document writes itself, which no extension member is
/// named as: those RFC 9457 defines, and those every problem here has.
const RESERVED: [&str; 12] = [
    "type",
    "title",
    "status",
    "detail",
    "instance",
    "code",
    "means",
    "todo",
    "severity",
    "retry_after",
    "cause",
    "message",
];

/// What JSON lets stand around a value.
const WHITESPACE: [char; 4] = [' ', '\t', '\n', '\r'];

/// Why a problem did not take an extension member. It names the reason
/// alone, and holds nothing of the member's value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MemberError {
    /// The name is empty, longer than [`MOST_MEMBER_NAME`] bytes, starts
    /// with no ASCII letter, or holds what is no ASCII letter, digit or
    /// `_`: RFC 9457 asks for names every language can write as a name.
    Name,
    /// The name is one the document writes itself.
    Reserved,
    /// The problem has a member of the name already.
    Repeated,
    /// The problem has [`MOST_MEMBERS`] members already.
    TooMany,
    /// The value is longer than [`MOST_MEMBER_BYTES`] bytes.
    TooLong,
    /// The value nests deeper than [`MOST_MEMBER_DEPTH`].
    TooDeep,
    /// The value is not one JSON value.
    Json,
}

impl MemberError {
    /// The reason as one word, the same in every language.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Reserved => "reserved",
            Self::Repeated => "repeated",
            Self::TooMany => "too_many",
            Self::TooLong => "too_long",
            Self::TooDeep => "too_deep",
            Self::Json => "json",
        }
    }
}

impl fmt::Display for MemberError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Name => {
                "the name of an extension member is not a letter and then letters, digits and `_`"
            }
            Self::Reserved => "the name of an extension member is one the document writes itself",
            Self::Repeated => "the problem has an extension member of the name already",
            Self::TooMany => "the problem has as many extension members as it holds",
            Self::TooLong => "the value of an extension member is longer than one holds",
            Self::TooDeep => "the value of an extension member nests deeper than one holds",
            Self::Json => "the value of an extension member is not one JSON value",
        })
    }
}

impl std::error::Error for MemberError {}

/// The extension members of a problem, each a name and its value as the
/// JSON it was read as, in the order they were given.
///
/// A value is held as what it was read as, and not as its text, so that
/// the document writes it without reading it again.
#[derive(Clone, Default)]
pub(crate) struct Members(Vec<(Box<str>, Box<RawValue>)>);

/// Two are the same where each member's name and the text of its value
/// are, in their order.
impl PartialEq for Members {
    fn eq(&self, other: &Self) -> bool {
        self.each().eq(other.each())
    }
}

impl Eq for Members {}

/// The names alone. A value is whatever the caller wrote into it, and may
/// be what a log is not to hold; it leaves in the document, which is
/// asked for by name.
impl fmt::Debug for Members {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries(self.each().map(|(name, _)| name))
            .finish()
    }
}

impl Members {
    /// These, with the member `name` of `value` after them.
    ///
    /// # Errors
    ///
    /// [`MemberError`], by the first of its reasons that holds, in the
    /// order they are declared.
    pub(crate) fn with(mut self, name: &str, value: &str) -> Result<Self, MemberError> {
        if !named(name) {
            return Err(MemberError::Name);
        }
        if RESERVED.contains(&name) {
            return Err(MemberError::Reserved);
        }
        if self.0.iter().any(|(held, _)| &**held == name) {
            return Err(MemberError::Repeated);
        }
        if self.0.len() >= MOST_MEMBERS {
            return Err(MemberError::TooMany);
        }
        let value = value.trim_matches(WHITESPACE);
        if value.len() > MOST_MEMBER_BYTES {
            return Err(MemberError::TooLong);
        }
        if deepest(value) > MOST_MEMBER_DEPTH {
            return Err(MemberError::TooDeep);
        }
        let Some(read) = raw(value) else {
            return Err(MemberError::Json);
        };
        self.0.push((name.into(), read.to_owned()));
        Ok(self)
    }

    /// Each member, its name and the JSON text of its value.
    pub(crate) fn each(&self) -> impl Iterator<Item = (&str, &str)> {
        self.written().map(|(name, value)| (name, value.get()))
    }

    /// Each member, its name and its value as a document writes it: the
    /// text it was given as, and not read into a value, which would write
    /// its numbers and its members' order as it holds them.
    pub(crate) fn written(&self) -> impl Iterator<Item = (&str, &RawValue)> {
        self.0.iter().map(|(name, value)| (&**name, &**value))
    }
}

/// `value` as JSON written as it is, where it is one JSON value.
fn raw(value: &str) -> Option<&RawValue> {
    serde_json::from_str(value).ok()
}

/// Whether `name` names an extension member: an ASCII letter, then ASCII
/// letters, digits and `_`, in [`MOST_MEMBER_NAME`] bytes at most.
fn named(name: &str) -> bool {
    let mut bytes = name.bytes();
    let starts = bytes
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic());
    starts
        && name.len() <= MOST_MEMBER_NAME
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

/// How deep the arrays and objects of `text` nest at their deepest, each
/// `[` and `{` outside a string one deeper and each `]` and `}` one
/// back. It reads any text, so that a value is held to its depth before
/// it is read as JSON.
fn deepest(text: &str) -> usize {
    let (mut depth, mut deepest) = (0_usize, 0_usize);
    let (mut quoted, mut escaped) = (false, false);
    for byte in text.bytes() {
        if quoted {
            match byte {
                _ if escaped => escaped = false,
                b'\\' => escaped = true,
                b'"' => quoted = false,
                _ => {}
            }
            continue;
        }
        match byte {
            b'"' => quoted = true,
            b'[' | b'{' => {
                depth = depth.saturating_add(1);
                deepest = deepest.max(depth);
            }
            b']' | b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    deepest
}

#[cfg(test)]
mod tests;
