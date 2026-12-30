//! A form's fields: `application/x-www-form-urlencoded`, the body a form
//! posts and the query a link writes as one, read as the WHATWG URL
//! standard reads it, within bounds, each value held as a secret.
//!
//! Every service that posts a form to a hook, and every service a client
//! sends one to, writes it this way, and each reader that read it for
//! itself read a field named twice, a `+` and an escape that is no UTF-8
//! its own way. Here it is read once: the text is cut at each `&` and a
//! field at its first `=`, a `+` is a space, each `%` and two hexadecimal
//! digits is the byte they name and any other `%` is itself, and what is
//! then no UTF-8 is U+FFFD. A field without `=` has an empty value, and
//! nothing between two `&` is no field.
//!
//! A field named twice is kept twice, in order, as a header sent twice is:
//! [`Form::all`] reads each. Where one value is asked for,
//! [`Form::get`] refuses a name given twice, as which is meant cannot be
//! told, and one reader of the form would take the first and another the
//! last; [`Form::repeated`] names the first such name, for a caller that
//! refuses the whole form for it.
//!
//! A value may be a password or a token, as a sign-in or a hook's
//! verification posts one, so each is a [`Secret`], and a form shows its
//! names alone.

use std::fmt;

use lunarlight_encoding::percent;
use lunarlight_said::Sentence;
use lunarlight_secret::Secret;

use crate::messages;

/// How much of a form is read: its bytes as written, and its fields.
///
/// Each is checked before the work it bounds: the bytes before anything is
/// decoded, and the fields as each is cut, so a form of many empty fields
/// costs no more than its bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    bytes: usize,
    fields: usize,
}

impl Limits {
    /// The reader's own limits, which hold any form a person fills in or a
    /// service posts to a hook:
    ///
    /// - a mebibyte, as written;
    /// - a thousand fields, as servers commonly bound a form.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bytes: 1024 * 1024,
            fields: 1000,
        }
    }

    /// The same limits, reading at most `bytes` bytes of a form as it is
    /// written.
    #[must_use]
    pub const fn bytes(mut self, bytes: usize) -> Self {
        self.bytes = bytes;
        self
    }

    /// The same limits, reading at most `fields` fields: each part between
    /// two `&` that is not empty.
    #[must_use]
    pub const fn fields(mut self, fields: usize) -> Self {
        self.fields = fields;
        self
    }

    /// The most bytes of a form that are read, as it is written.
    #[must_use]
    pub const fn most_bytes(self) -> usize {
        self.bytes
    }

    /// The most fields of a form that are read.
    #[must_use]
    pub const fn most_fields(self) -> usize {
        self.fields
    }
}

/// A mebibyte and a thousand fields.
impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

/// The fields of a form, each a name and a value held as a secret, in the
/// order they were written.
///
/// Its `Debug` shows each name, and no value.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Form {
    held: Vec<(String, Secret<String>)>,
}

impl Form {
    /// The fields `written` holds, a form's body or a query, read as the
    /// WHATWG URL standard reads `application/x-www-form-urlencoded`
    /// within `limits`.
    ///
    /// ```
    /// use lunarlight_http::form::{Form, Limits};
    ///
    /// let form = Form::read(b"command=%2Fdeploy&text=a+b&text=c", Limits::new())?;
    /// let command = form.get("command")?.map(|value| value.expose().clone());
    /// assert_eq!(command.as_deref(), Some("/deploy"));
    /// assert_eq!(form.all("text").count(), 2);
    /// assert_eq!(form.repeated(), Some("text"));
    /// assert!(form.get("text").is_err());
    /// # Ok::<(), lunarlight_http::form::FormError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`FormKind::TooLong`] where it is longer than
    /// [`Limits::most_bytes`], before anything is read, and
    /// [`FormKind::TooMany`] where it holds more fields than
    /// [`Limits::most_fields`].
    pub fn read(written: &[u8], limits: Limits) -> Result<Self, FormError> {
        if written.len() > limits.bytes {
            return Err(FormError(FormKind::TooLong));
        }
        let mut held = Vec::new();
        for field in written.split(|byte| *byte == b'&') {
            if field.is_empty() {
                continue;
            }
            if held.len() >= limits.fields {
                return Err(FormError(FormKind::TooMany));
            }
            let (name, value) = match field.iter().position(|byte| *byte == b'=') {
                Some(at) => (
                    field.get(..at).unwrap_or_default(),
                    field.get(at.saturating_add(1)..).unwrap_or_default(),
                ),
                None => (field, &[][..]),
            };
            held.push((decoded(name), Secret::new(decoded(value))));
        }
        Ok(Self { held })
    }

    /// Each field, its name and its value, in the order they were written.
    pub fn fields(&self) -> impl Iterator<Item = (&str, &Secret<String>)> {
        self.held.iter().map(|(name, value)| (name.as_str(), value))
    }

    /// The value of each field named `name`, as it is written, in the order
    /// they were written.
    pub fn all<'f>(&'f self, name: &str) -> impl Iterator<Item = &'f Secret<String>> {
        self.held
            .iter()
            .filter(move |(given, _)| given == name)
            .map(|(_, value)| value)
    }

    /// The value of the field named `name`, or nothing where no field is.
    ///
    /// # Errors
    ///
    /// [`FormKind::Repeated`] where more than one field is named `name`:
    /// which is meant cannot be told.
    pub fn get(&self, name: &str) -> Result<Option<&Secret<String>>, FormError> {
        let mut values = self.all(name);
        let first = values.next();
        if values.next().is_some() {
            return Err(FormError(FormKind::Repeated));
        }
        Ok(first)
    }

    /// The first name, in the order written, that more than one field is
    /// named, or nothing where each is named once: for a caller that
    /// refuses a form any field of which is given twice.
    #[must_use]
    pub fn repeated(&self) -> Option<&str> {
        self.held.iter().enumerate().find_map(|(at, (name, _))| {
            let later = self.held.get(at.saturating_add(1)..).unwrap_or_default();
            later
                .iter()
                .any(|(other, _)| other == name)
                .then_some(name.as_str())
        })
    }
}

/// `part` of a form as text: `+` a space, each escape its byte, and what is
/// then no UTF-8 U+FFFD.
fn decoded(part: &[u8]) -> String {
    let spaced: Vec<u8> = part
        .iter()
        .map(|byte| if *byte == b'+' { b' ' } else { *byte })
        .collect();
    String::from_utf8_lossy(&percent::decode(&spaced)).into_owned()
}

/// Each name, and no value.
impl fmt::Debug for Form {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map()
            .entries(self.held.iter().map(|(name, value)| (name.as_str(), value)))
            .finish()
    }
}

/// Why a form, or one of its values, is not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FormKind {
    /// It is longer than the limits read.
    TooLong,
    /// It holds more fields than the limits read.
    TooMany,
    /// One value was asked for, and more than one field has the name.
    Repeated,
}

impl FormKind {
    /// The kind's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TooLong => "too_long",
            Self::TooMany => "too_many",
            Self::Repeated => "repeated",
        }
    }
}

impl FormKind {
    /// What it says, with its id, for whoever puts it into another language.
    #[must_use]
    pub const fn message(self) -> Sentence<'static> {
        match self {
            Self::TooLong => messages::form_too_long(),
            Self::TooMany => messages::form_too_many(),
            Self::Repeated => messages::form_repeated(),
        }
    }
}

lunarlight_said::says!(FormKind);

/// Why a form, or one of its values, is not read. It names no field and
/// no value: a value may be a credential.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FormError(FormKind);

impl FormError {
    /// Why.
    #[must_use]
    pub const fn reason(&self) -> FormKind {
        self.0
    }

    /// The kind's name, as [`FormKind::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.0.name()
    }
}

impl FormError {
    /// What it says, with its id, for whoever puts it into another language.
    #[must_use]
    pub const fn message(&self) -> Sentence<'static> {
        self.0.message()
    }
}

lunarlight_said::says!(FormError);

impl std::error::Error for FormError {}

#[cfg(test)]
mod tests;
