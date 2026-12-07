//! The variables of a playlist, and their references replaced.
//!
//! The second edition of HLS lets a playlist name a value once with
//! `EXT-X-DEFINE` and refer to it as `{$name}` in its addresses, its quoted
//! strings and its hexadecimal sequences. A reader that does not replace
//! them sees addresses the player never fetches, and misses the ones it
//! does. The rules are its §4.3, §4.4.2.3 and §6.3.1, and each is held
//! here:
//!
//! - a reference is `{$`, a name of letters, digits, `-` and `_`, and `}`;
//!   anything else that opens with `{$` is text;
//! - a reference is replaced only by a variable defined on an earlier line,
//!   and one to a variable not defined before it refuses the playlist;
//! - what replaces a reference is not read for references again, so no
//!   variable refers to itself or to another through one;
//! - a value comes from `VALUE`, from the multivariant playlist through
//!   `IMPORT`, or from the playlist's own address through `QUERYPARAM`,
//!   percent-decoded.
//!
//! The one bound substitution needs is on what it adds: a short value used
//! many times on many lines makes a large playlist of a small one, so the
//! bytes every reference adds are counted together against
//! [`Limits::expanded`](crate::Limits::expanded).

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;

use lunarlight_http::reference;

/// The variables a playlist defined, in the order it defined them.
///
/// A value may come from the playlist's address, where a token often is, so
/// the `Debug` of a set of variables says how many there are and never
/// what they hold.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Variables {
    defined: Vec<(String, String)>,
    places: BTreeMap<String, usize>,
}

impl Variables {
    /// No variables.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// These variables and `name`, holding `value`; `None` where `name` is
    /// not a variable's name or is defined already, or `value` holds what a
    /// quoted string cannot. A caller that hands a media playlist the
    /// variables of a multivariant playlist it did not read here builds
    /// them with this.
    #[must_use]
    pub fn with(mut self, name: &str, value: &str) -> Option<Self> {
        if !is_name(name) || !quotable(value) || self.places.contains_key(name) {
            return None;
        }
        self.places.insert(name.to_owned(), self.defined.len());
        self.defined.push((name.to_owned(), value.to_owned()));
        Some(self)
    }

    /// The value of `name`, if it is defined.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&str> {
        let place = *self.places.get(name)?;
        self.defined.get(place).map(|(_, value)| value.as_str())
    }

    /// Every variable, as its name and its value, in the order they were
    /// defined.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.defined
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
    }

    /// How many variables there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.defined.len()
    }

    /// Whether there are none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.defined.is_empty()
    }
}

/// How many there are.
impl fmt::Debug for Variables {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Variables")
            .field("len", &self.defined.len())
            .finish_non_exhaustive()
    }
}

/// Whether `name` is a variable's name: letters, digits, `-` and `_`, at
/// least one.
pub(crate) fn is_name(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(is_name_byte)
}

const fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_'
}

/// Whether a quoted string can hold `text`: no line end and no double
/// quote (RFC 8216 §4.2).
pub(crate) fn quotable(text: &str) -> bool {
    !text.contains(['\r', '\n', '"'])
}

/// Why a reference was not replaced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unreplaced {
    /// The reference at this byte of the text names no variable defined.
    Undefined(usize),
    /// Replacing it would pass the bound on what references add.
    Expanded,
}

/// Where the first reference in `text` is, and the name it holds.
pub(crate) fn first_reference(text: &str) -> Option<(usize, &str)> {
    let mut from = 0;
    while let Some(found) = text.get(from..).and_then(|rest| rest.find("{$")) {
        let start = from.saturating_add(found);
        let after = start.saturating_add(2);
        let rest = text.get(after..).unwrap_or_default();
        let length = rest.bytes().take_while(|byte| is_name_byte(*byte)).count();
        if length > 0 && rest.as_bytes().get(length) == Some(&b'}') {
            return Some((start, rest.get(..length).unwrap_or_default()));
        }
        from = start.saturating_add(1);
    }
    None
}

/// `text` with every reference replaced by its variable's value, each
/// value taken from `budget`, the bytes references may still add.
pub(crate) fn substituted<'t>(
    text: &'t str,
    variables: &Variables,
    budget: &mut usize,
) -> Result<Cow<'t, str>, Unreplaced> {
    let mut out = String::new();
    let mut rest = text;
    let mut done = 0_usize;
    while let Some((start, name)) = first_reference(rest) {
        let value = variables
            .get(name)
            .ok_or(Unreplaced::Undefined(done.saturating_add(start)))?;
        *budget = budget
            .checked_sub(value.len())
            .ok_or(Unreplaced::Expanded)?;
        out.push_str(rest.get(..start).unwrap_or_default());
        out.push_str(value);
        // `{$`, the name and `}`.
        let used = start.saturating_add(name.len()).saturating_add(3);
        rest = rest.get(used..).unwrap_or_default();
        done = done.saturating_add(used);
    }
    if done == 0 {
        return Ok(Cow::Borrowed(text));
    }
    out.push_str(rest);
    Ok(Cow::Owned(out))
}

/// Why a query parameter gave no variable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unqueried {
    /// The address has no such parameter with a value.
    Missing,
    /// Its value is not percent-encoded UTF-8 a quoted string can hold.
    Bad,
}

/// The value of the parameter `name` in the query of `address`,
/// percent-decoded. The first parameter of that name with a value gives
/// it: §4.4.2.3 lets a reader take any, and every reader here takes the
/// first. A name is matched once it is decoded, since `%61` and `a` are
/// the same name to RFC 3986; a `+` is a `+`, as it is in a URI.
pub(crate) fn query_parameter(address: &str, name: &str) -> Result<String, Unqueried> {
    let query = reference::split(address).query.ok_or(Unqueried::Missing)?;
    let value = query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| decoded(key).is_some_and(|key| key == name))
        .map(|(_, value)| value)
        .ok_or(Unqueried::Missing)?;
    decoded(value)
        .filter(|value| quotable(value))
        .ok_or(Unqueried::Bad)
}

/// `text` percent-decoded, or `None` where a `%` is not followed by two
/// hexadecimal digits or the bytes are not UTF-8.
fn decoded(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut place = 0_usize;
    while let Some(&byte) = bytes.get(place) {
        if byte == b'%' {
            let digits = bytes.get(place.saturating_add(1)..place.saturating_add(3))?;
            let text = std::str::from_utf8(digits).ok()?;
            if !digits.iter().all(u8::is_ascii_hexdigit) {
                return None;
            }
            out.push(u8::from_str_radix(text, 16).ok()?);
            place = place.saturating_add(3);
        } else {
            out.push(byte);
            place = place.saturating_add(1);
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests;
