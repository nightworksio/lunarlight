//! The links a response points onward with (RFC 8288).

use std::fmt;

use lunarlight_secret::{Secret, SecretText};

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
            if links.len() == MOST_LINKS {
                return Err(LinkError::TooMany);
            }
            links.push(reading.link()?);
            reading.space();
            if !reading.0.is_empty() && !reading.eat(',') {
                return Err(LinkError::Malformed);
            }
        }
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
        self.parameters
            .iter()
            .find(|(held, _)| held.eq_ignore_ascii_case(name))
            .map(|(_, value)| value)
    }

    /// Every parameter, in the order written, each name in lower case: names
    /// carry no case.
    pub fn parameters(&self) -> std::slice::Iter<'_, (String, SecretText)> {
        self.parameters.iter()
    }
}

/// Why the links a response points onward with could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkError {
    /// The field is longer than [`MOST_BYTES`].
    TooLong,
    /// It holds more than [`MOST_LINKS`] links, or a link more than
    /// [`MOST_PARAMETERS`] parameters.
    TooMany,
    /// It is not written as RFC 8288 says.
    Malformed,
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

/// What is left of a field being read.
struct Reading<'t>(&'t str);

impl Reading<'_> {
    /// Past any spaces and tabs.
    fn space(&mut self) {
        self.0 = self.0.trim_start_matches([' ', '\t']);
    }

    /// Past `c`, where it is next.
    fn eat(&mut self, c: char) -> bool {
        self.0.strip_prefix(c).map(|rest| self.0 = rest).is_some()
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
                self.quoted()?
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

    /// The token next, where one is (RFC 9110, section 5.6.2).
    fn token(&mut self) -> Option<&str> {
        let length = self.0.find(|c: char| !tchar(c)).unwrap_or(self.0.len());
        let (token, rest) = self.0.split_at_checked(length)?;
        self.0 = rest;
        Some(token).filter(|token| !token.is_empty())
    }

    /// The rest of a quoted string, after its opening quote, with each
    /// escaped character taken as itself (RFC 9110, section 5.6.4).
    fn quoted(&mut self) -> Result<String, LinkError> {
        let mut value = String::new();
        let mut chars = self.0.chars();
        while let Some(c) = chars.next() {
            let c = match c {
                '"' => {
                    self.0 = chars.as_str();
                    return Ok(value);
                }
                '\\' => chars.next().ok_or(LinkError::Malformed)?,
                c => c,
            };
            if c.is_control() && c != '\t' {
                return Err(LinkError::Malformed);
            }
            value.push(c);
        }
        Err(LinkError::Malformed)
    }
}

/// Whether `c` may stand in a token.
fn tchar(c: char) -> bool {
    c.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(c)
}

#[cfg(test)]
mod tests;
