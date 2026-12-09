//! Media types: the ones a service and its client agree on, by name, and
//! any other read from a `Content-Type` as RFC 9110 writes it (section
//! 8.3.1).
//!
//! What a caller asks of a media type is nearly always what it is beneath
//! its parameters, and whether it is JSON or XML whatever vendor's name it
//! goes by: `application/vnd.api+json` is JSON as much as
//! `application/json` is, and RFC 6839 names the `+json` and `+xml`
//! suffixes so that a reader can tell.

use std::fmt;

use crate::field::{self, Reading, tchar};

/// The media type of a JSON body, asked for or answered.
pub const JSON: &str = "application/json";

/// The media type of a refusal written as a problem document (RFC 9457).
pub const PROBLEM: &str = "application/problem+json";

/// The media type of a form's fields, as a browser sends them.
pub const FORM: &str = "application/x-www-form-urlencoded";

/// The media type of bytes that say nothing of what they are.
pub const OCTET_STREAM: &str = "application/octet-stream";

/// The media type of an XML document that names no vendor.
pub const XML: &str = "application/xml";

/// The media type of plain text.
pub const TEXT: &str = "text/plain";

/// The media type of a web page.
pub const HTML: &str = "text/html";

/// The most bytes of a media type that are read, its parameters among
/// them. A type and a subtype are at most 127 bytes each (RFC 6838, section
/// 4.2), and a field this long is not naming one with a few parameters.
pub const MOST_BYTES: usize = 1024;

/// The most bytes of a type or a subtype (RFC 6838, section 4.2).
pub const MOST_NAME_BYTES: usize = 127;

/// The most parameters read on one media type.
pub const MOST_PARAMETERS: usize = 16;

/// How a media type from elsewhere is read.
///
/// Strictly by default, as RFC 9110 writes one, so that every reader takes
/// a field the same way. Some servers write a parameter no grammar reads,
/// an unquoted `profile=https://…` or a `charset` with no value, and a
/// caller that has to take their answers may read leniently instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MediaReading {
    /// As RFC 9110 writes a media type, and nothing else.
    #[default]
    Strict,
    /// As RFC 9110 writes one, and a parameter it does not: one with no
    /// `=` is read past, one with space around its `=` is read, and an
    /// unquoted value runs to the next `;`, its space at the end left out,
    /// in any printable ASCII but `"`. The type and the subtype are still
    /// tokens, a quoted string is still whole, and the bounds are the same.
    Lenient,
}

/// A media type, such as `application/vnd.api+json; charset=utf-8`, read
/// as RFC 9110 writes one: a type and a subtype, each a token, and
/// parameters, each a name and a token or a quoted string.
///
/// The type, the subtype and a parameter's name carry no case, so each is
/// held in lower case; a parameter's value is kept as written, as only its
/// own definition can say whether case matters in it (`charset`'s does
/// not, `boundary`'s does).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MediaType {
    /// The type and the subtype, in lower case and parted by `/`.
    essence: String,
    /// Where in [`essence`](Self::essence) the subtype starts.
    slash: usize,
    parameters: Vec<(String, String)>,
}

impl MediaType {
    /// `text` read as a media type, as a `Content-Type` writes one, with
    /// space around it read past; nothing where it is not one.
    ///
    /// A field from elsewhere that cannot be read is no media type at all,
    /// rather than an error: what a caller does without one, it does here.
    /// So a text longer than [`MOST_BYTES`], a type or a subtype longer than
    /// [`MOST_NAME_BYTES`], more than [`MOST_PARAMETERS`] parameters and a
    /// text not wholly in the grammar each read as nothing. An empty
    /// parameter, as a `;` at the end writes one, is read past, as RFC 9110
    /// allows it.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::read(text, MediaReading::Strict)
    }

    /// `text` read as a media type as `reading` says, strictly as
    /// [`parse`](Self::parse) reads it or leniently, within the same
    /// bounds; nothing where it is not one.
    #[must_use]
    pub fn read(text: &str, reading: MediaReading) -> Option<Self> {
        let lenient = reading == MediaReading::Lenient;
        if text.len() > MOST_BYTES {
            return None;
        }
        let mut reading = Reading(text);
        reading.space();
        let kind = name(&mut reading)?;
        if !reading.eat('/') {
            return None;
        }
        let subtype = name(&mut reading)?;
        let essence = format!("{kind}/{subtype}");
        let slash = kind.len().saturating_add(1);
        let mut parameters = Vec::new();
        loop {
            reading.space();
            if reading.done() {
                return Some(Self {
                    essence,
                    slash,
                    parameters,
                });
            }
            if !reading.eat(';') {
                return None;
            }
            reading.space();
            if reading.done() || reading.0.starts_with(';') {
                continue;
            }
            if parameters.len() == MOST_PARAMETERS {
                return None;
            }
            let named = reading.token()?.to_ascii_lowercase();
            if lenient {
                reading.space();
                if reading.done() || reading.0.starts_with(';') {
                    continue;
                }
            }
            if !reading.eat('=') {
                return None;
            }
            if lenient {
                reading.space();
            }
            let value = if reading.eat('"') {
                reading.quoted()?
            } else if lenient {
                loose(&mut reading)?
            } else {
                reading.token()?.to_owned()
            };
            parameters.push((named, value));
        }
    }

    /// What the media type is beneath its parameters, its base value: the
    /// type and the subtype in lower case, parted by `/`, as
    /// `application/vnd.api+json`.
    #[must_use]
    pub fn essence(&self) -> &str {
        &self.essence
    }

    /// The type, such as `application` or `text`.
    #[must_use]
    pub fn kind(&self) -> &str {
        self.essence
            .get(..self.slash.saturating_sub(1))
            .unwrap_or_default()
    }

    /// The subtype, such as `vnd.api+json`.
    #[must_use]
    pub fn subtype(&self) -> &str {
        self.essence.get(self.slash..).unwrap_or_default()
    }

    /// The structured syntax suffix of the subtype (RFC 6838, section
    /// 4.2.8): what follows its last `+`, such as `json` or `xml`, and
    /// nothing where it has no `+` or nothing follows it.
    #[must_use]
    pub fn suffix(&self) -> Option<&str> {
        let (_, suffix) = self.subtype().rsplit_once('+')?;
        Some(suffix).filter(|suffix| !suffix.is_empty())
    }

    /// Whether the body is JSON: `application/json`, or any type with the
    /// `+json` suffix (RFC 6839, section 3.1).
    #[must_use]
    pub fn is_json(&self) -> bool {
        self.essence == JSON || self.suffix() == Some("json")
    }

    /// Whether the body is XML: `application/xml` or `text/xml` (RFC 7303),
    /// or any type with the `+xml` suffix (RFC 6839, section 4.1).
    #[must_use]
    pub fn is_xml(&self) -> bool {
        self.essence == XML || self.essence == "text/xml" || self.suffix() == Some("xml")
    }

    /// The value of the parameter `name`, whatever its case, as the first
    /// that names it writes it: a quoted string without its quotes and its
    /// escapes.
    #[must_use]
    pub fn parameter(&self, name: &str) -> Option<&str> {
        field::parameter(&self.parameters, name).map(String::as_str)
    }

    /// Every parameter, in the order written, each name in lower case.
    pub fn parameters(&self) -> std::slice::Iter<'_, (String, String)> {
        self.parameters.iter()
    }
}

/// The media type as a `Content-Type` writes it: its essence, and each
/// parameter after `; `, its value quoted where it is no token.
impl fmt::Display for MediaType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.essence)?;
        for (name, value) in &self.parameters {
            if !value.is_empty() && value.chars().all(tchar) {
                write!(f, "; {name}={value}")?;
            } else {
                let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
                write!(f, "; {name}=\"{escaped}\"")?;
            }
        }
        Ok(())
    }
}

/// An unquoted value read leniently: up to the next `;`, without the space
/// at its end, where every character is printable ASCII, a space or a tab
/// and none is a `"`, which would start a string it does not close.
fn loose(reading: &mut Reading<'_>) -> Option<String> {
    let end = reading.0.find(';').unwrap_or(reading.0.len());
    let (run, rest) = reading.0.split_at_checked(end)?;
    let value = run.trim_end_matches([' ', '\t']);
    let printable = |c: char| matches!(c, ' ' | '\t' | '!' | '#'..='~');
    if !value.chars().all(printable) {
        return None;
    }
    reading.0 = rest;
    Some(value.to_owned())
}

/// A type or a subtype: a token of at most [`MOST_NAME_BYTES`].
fn name(reading: &mut Reading<'_>) -> Option<String> {
    reading
        .token()
        .filter(|name| name.len() <= MOST_NAME_BYTES)
        .map(str::to_ascii_lowercase)
}

#[cfg(test)]
mod tests;
