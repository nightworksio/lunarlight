//! The links a response points onward with (RFC 8288).

use std::fmt;

use lunarlight_secret::{Secret, SecretText};

use crate::field::{self, Reading};

/// The most bytes of `Link` read, all its lines together. A page of results
/// links to a handful of others; a field this long is not describing them.
pub const MOST_BYTES: usize = 16 << 10;

/// The most links read from one response.
pub const MOST_LINKS: usize = 64;

/// The most parameters read on one link.
pub const MOST_PARAMETERS: usize = 16;

/// The parameters whose values are shown.
///
/// Each describes the link in a grammar of its own that leaves no room for a
/// credential. Any other may carry one: `anchor` is a URI, and a service may
/// sign it as readily as the target.
const SHOWN: &[&str] = &["hreflang", "media", "rel", "rev", "title", "title*", "type"];

/// One link a response points onward with: where it leads, and what it is to
/// the response.
///
/// The target is held as written, unresolved: a relative one is read against
/// the URL that was asked for, or against the link's `anchor`, and only the
/// caller has those. It is held as a secret, because a service that links to
/// the next page of a listing often signs that link. Its `Debug` shows it
/// redacted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    target: SecretText,
    relations: Vec<String>,
    parameters: Vec<(String, SecretText)>,
}

impl Link {
    /// Every link in `text`, one value of a `Link` field or all its values
    /// joined by commas, in the order they were written.
    ///
    /// # Errors
    ///
    /// Where the text is longer than [`MOST_BYTES`], holds more than
    /// [`MOST_LINKS`] links or a link with more than [`MOST_PARAMETERS`]
    /// parameters, or is not written as RFC 8288 says, as [`LinkError`]
    /// says.
    pub fn parse(text: &str) -> Result<Vec<Self>, LinkError> {
        read(text, false)
    }

    /// Every link in `text` that can be read, in the order they were
    /// written, each link that cannot passed over.
    ///
    /// Some services write a field with one link no reader takes, a target
    /// with a space in it or a parameter with no name, beside the links a
    /// caller wants, such as the next page of a listing. A link not written
    /// as RFC 8288 says, or with more than [`MOST_PARAMETERS`] parameters,
    /// is passed over to the next comma outside a target and a quoted
    /// string, and the rest are read as [`parse`](Self::parse) reads them.
    /// A target or a quoted string left open runs to the end of the text,
    /// and so is passed over with all that follows it: where it would have
    /// ended cannot be told.
    ///
    /// # Errors
    ///
    /// Where the text is longer than [`MOST_BYTES`], or holds more than
    /// [`MOST_LINKS`] links that can be read, as [`LinkError`] says: the
    /// bounds are the same as for a strict reading, and a field past them is
    /// refused whole.
    pub fn parse_lenient(text: &str) -> Result<Vec<Self>, LinkError> {
        read(text, true)
    }

    /// Where the link leads, as it was written.
    #[must_use]
    pub const fn target(&self) -> &SecretText {
        &self.target
    }

    /// What the link is to the response, each relation as it was written: the
    /// first `rel` parameter, split where it holds more than one. A link may
    /// be several things at once, as `rel="next last"` says.
    pub fn relations(&self) -> impl Iterator<Item = &str> {
        self.relations.iter().map(String::as_str)
    }

    /// Whether the link is `relation` to the response, such as `next`,
    /// `deprecation` or `sunset`.
    ///
    /// A relation is matched whatever its case (RFC 8288, section 2.1),
    /// a registered name and one written as a URI alike.
    #[must_use]
    pub fn is(&self, relation: &str) -> bool {
        self.relations
            .iter()
            .any(|held| held.eq_ignore_ascii_case(relation))
    }

    /// The value of the parameter `name`, such as `type` or `title`, or
    /// nothing where it was not written. The first where it was written more
    /// than once, as RFC 8288 has `rel` read.
    ///
    /// A parameter written without a value has an empty one. A value is held
    /// as a secret unless its parameter cannot carry one, as `type` and
    /// `title` cannot.
    #[must_use]
    pub fn parameter(&self, name: &str) -> Option<&SecretText> {
        field::parameter(&self.parameters, name)
    }

    /// Every parameter, in the order written, each name in lower case: names
    /// carry no case.
    pub fn parameters(&self) -> std::slice::Iter<'_, (String, SecretText)> {
        self.parameters.iter()
    }
}

/// Every link in `text`, read strictly or, where `lenient`, with each link
/// that cannot be read passed over.
fn read(text: &str, lenient: bool) -> Result<Vec<Link>, LinkError> {
    if text.len() > MOST_BYTES {
        return Err(LinkError::TooLong);
    }
    let mut reading = Reading(text);
    let mut links = Vec::new();
    loop {
        reading.space();
        if reading.0.is_empty() {
            return Ok(links);
        }
        // An empty element of a list is read past (RFC 9110, section
        // 5.6.1).
        if reading.eat(',') {
            continue;
        }
        // Strictly, a field of more links than are read is refused before
        // the one past the bound is looked at; leniently, only a link that
        // can be read counts, so the bound is checked once one is.
        if !lenient && links.len() == MOST_LINKS {
            return Err(LinkError::TooMany);
        }
        let element = reading.0;
        match reading.element() {
            Ok(_) if links.len() == MOST_LINKS => return Err(LinkError::TooMany),
            Ok(link) => links.push(link),
            Err(_) if lenient => reading.0 = past_element(element),
            Err(refused) => return Err(refused),
        }
    }
}

/// What follows the element of a list that `text` starts with, and the comma
/// that ends it: everything up to the first comma outside a `<target>` and
/// a quoted string, whose own commas are a part of them.
fn past_element(text: &str) -> &str {
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            ',' => return chars.as_str(),
            // A target and a quoted string each run to their end, or to
            // the end of the text where they have none.
            '<' => chars.by_ref().take_while(|&c| c != '>').for_each(drop),
            '"' => {
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => {
                            chars.next();
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    ""
}

/// Why the links a response points onward with could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum LinkError {
    /// The field is longer than [`MOST_BYTES`].
    TooLong,
    /// It holds more than [`MOST_LINKS`] links, or a link more than
    /// [`MOST_PARAMETERS`] parameters.
    TooMany,
    /// It is not written as RFC 8288 says.
    Malformed,
}

impl LinkError {
    /// The reason's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::TooLong => "too_long",
            Self::TooMany => "too_many",
            Self::Malformed => "malformed",
        }
    }
}

/// The reason, and never the field: it holds the targets, and a target may be
/// signed.
impl fmt::Display for LinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TooLong => "its links are longer than are read",
            Self::TooMany => "it has more links, or parameters on a link, than are read",
            Self::Malformed => "its links are not written as RFC 8288 says",
        })
    }
}

impl std::error::Error for LinkError {}

/// A link, read from a field.
impl Reading<'_> {
    /// One element of the list: a link, and the comma after it or the end
    /// of the field.
    fn element(&mut self) -> Result<Link, LinkError> {
        let link = self.link()?;
        self.space();
        if !self.0.is_empty() && !self.eat(',') {
            return Err(LinkError::Malformed);
        }
        Ok(link)
    }

    /// `<target>` and its parameters.
    fn link(&mut self) -> Result<Link, LinkError> {
        if !self.eat('<') {
            return Err(LinkError::Malformed);
        }
        let (target, rest) = self.0.split_once('>').ok_or(LinkError::Malformed)?;
        if target.contains(|c: char| c == '<' || c.is_whitespace() || c.is_control()) {
            return Err(LinkError::Malformed);
        }
        self.0 = rest;
        let mut parameters = Vec::new();
        loop {
            self.space();
            if !self.eat(';') {
                break;
            }
            if parameters.len() == MOST_PARAMETERS {
                return Err(LinkError::TooMany);
            }
            parameters.push(self.parameter()?);
        }
        let relations = parameters
            .iter()
            .find(|(name, _)| name == "rel")
            .map(|(_, value)| {
                value
                    .expose()
                    .split_ascii_whitespace()
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        Ok(Link {
            target: SecretText::secret(Secret::new(target.to_owned())),
            relations,
            parameters,
        })
    }

    /// `name`, `name=token` or `name="quoted"`, after its `;`.
    fn parameter(&mut self) -> Result<(String, SecretText), LinkError> {
        self.space();
        let name = self
            .token()
            .ok_or(LinkError::Malformed)?
            .to_ascii_lowercase();
        self.space();
        let value = if self.eat('=') {
            self.space();
            if self.eat('"') {
                self.quoted().ok_or(LinkError::Malformed)?
            } else {
                self.token().ok_or(LinkError::Malformed)?.to_owned()
            }
        } else {
            String::new()
        };
        let value = if SHOWN.contains(&name.as_str()) {
            SecretText::plain(value)
        } else {
            SecretText::secret(Secret::new(value))
        };
        Ok((name, value))
    }
}

#[cfg(test)]
mod tests;
