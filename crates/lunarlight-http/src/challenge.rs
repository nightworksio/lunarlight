//! How a service asks for a credential: the challenges of its
//! `WWW-Authenticate` (RFC 9110, section 11.6.1).

use std::fmt;

use lunarlight_secret::{Secret, SecretText};

use crate::field::Reading;

/// The most bytes of `WWW-Authenticate` read, all its lines together. A
/// service names a few schemes, each with a handful of parameters; a field
/// this long is not doing that.
pub const MOST_BYTES: usize = 16 << 10;

/// The most challenges read from one response.
pub const MOST_CHALLENGES: usize = 16;

/// The most parameters read on one challenge.
pub const MOST_PARAMETERS: usize = 16;

/// The parameters whose values are shown.
///
/// Each says where a credential is to be had or why one was refused, in
/// words the service meant a person to read. Any other may carry what a
/// client hands back, as `nonce` and `opaque` are, and is held as a secret.
const SHOWN: &[&str] = &[
    "algorithm",
    "charset",
    "error",
    "error_description",
    "error_uri",
    "qop",
    "realm",
    "scope",
    "service",
    "stale",
];

/// One way a service asks for a credential: a scheme, such as `Basic` or
/// `Bearer`, and what it says the credential is for.
///
/// A challenge has parameters, `realm="api"`, or a single token68 in their
/// place, as a scheme that continues a handshake writes one. The token68 is
/// held as a secret, because it is a step of that handshake, and so is any
/// parameter not known to carry none. Its `Debug` shows both redacted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Challenge {
    scheme: String,
    token68: Option<SecretText>,
    parameters: Vec<(String, SecretText)>,
}

impl Challenge {
    /// Every challenge in `text`, one value of a `WWW-Authenticate` field or
    /// all its values joined by commas, in the order they were written.
    ///
    /// A scheme and a parameter are both items of the one list, so a name
    /// followed by `=` is a parameter of the challenge before it, and a name
    /// that is not is the scheme of the next. An unquoted value is read up to
    /// the space or comma after it, URLs among them, though RFC 9110 allows
    /// only a token there: services write a realm that way. A parameter
    /// named twice in one challenge is refused, because which of the two is
    /// meant cannot be told, and the realm says where a credential is sent.
    ///
    /// # Errors
    ///
    /// Where the text is longer than [`MOST_BYTES`], holds more than
    /// [`MOST_CHALLENGES`] challenges or a challenge with more than
    /// [`MOST_PARAMETERS`] parameters, or is not written as RFC 9110 says,
    /// as [`ChallengeError`] says.
    pub fn parse(text: &str) -> Result<Vec<Self>, ChallengeError> {
        if text.len() > MOST_BYTES {
            return Err(ChallengeError::TooLong);
        }
        let mut reading = Reading(text);
        let mut challenges = Vec::new();
        loop {
            reading.separators();
            if reading.done() {
                return Ok(challenges);
            }
            if challenges.len() == MOST_CHALLENGES {
                return Err(ChallengeError::TooMany);
            }
            challenges.push(reading.challenge()?);
        }
    }

    /// The scheme, as it was written.
    #[must_use]
    pub fn scheme(&self) -> &str {
        &self.scheme
    }

    /// Whether the challenge is of `scheme`, such as `Bearer`, whatever the
    /// case of either: a scheme carries no case.
    #[must_use]
    pub fn is(&self, scheme: &str) -> bool {
        self.scheme.eq_ignore_ascii_case(scheme)
    }

    /// The token68 the challenge carries in place of parameters, where it
    /// carries one.
    #[must_use]
    pub const fn token68(&self) -> Option<&SecretText> {
        self.token68.as_ref()
    }

    /// The value of the parameter `name`, such as `realm` or `scope`,
    /// whatever its case, or nothing where it was not written.
    ///
    /// A value is held as a secret unless its parameter cannot carry one, as
    /// `realm` and `error` cannot.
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

/// Why the challenges a response makes could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ChallengeError {
    /// The field is longer than [`MOST_BYTES`].
    TooLong,
    /// It holds more than [`MOST_CHALLENGES`] challenges, or a challenge
    /// more than [`MOST_PARAMETERS`] parameters.
    TooMany,
    /// It is not written as RFC 9110 says.
    Malformed,
}

impl ChallengeError {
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

/// The reason, and never the field: a challenge may carry a step of a
/// handshake.
impl fmt::Display for ChallengeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TooLong => "its challenges are longer than are read",
            Self::TooMany => "it has more challenges, or parameters on a challenge, than are read",
            Self::Malformed => "its challenges are not written as RFC 9110 says",
        })
    }
}

impl std::error::Error for ChallengeError {}

/// A challenge, read from a field.
impl Reading<'_> {
    /// Past any spaces, tabs and commas: an empty element of a list is read
    /// past (RFC 9110, section 5.6.1). Whether a comma was among them.
    fn separators(&mut self) -> bool {
        let rest = self.0.trim_start_matches([' ', '\t', ',']);
        let passed = self
            .0
            .get(..self.0.len().saturating_sub(rest.len()))
            .unwrap_or_default();
        self.0 = rest;
        passed.contains(',')
    }

    /// Past the comma that ends an item, or at the end. Whatever else
    /// follows an item is not the list RFC 9110 writes.
    fn item_ends(&mut self) -> Result<(), ChallengeError> {
        self.space();
        if self.done() || self.eat(',') {
            Ok(())
        } else {
            Err(ChallengeError::Malformed)
        }
    }

    /// A scheme, and its token68 or its parameters.
    fn challenge(&mut self) -> Result<Challenge, ChallengeError> {
        let scheme = self.token().ok_or(ChallengeError::Malformed)?.to_owned();
        let mut challenge = Challenge {
            scheme,
            token68: None,
            parameters: Vec::new(),
        };
        if self.done() || self.eat(',') {
            return Ok(challenge);
        }
        // The scheme is parted from what it carries by a space.
        if !self.0.starts_with([' ', '\t']) {
            return Err(ChallengeError::Malformed);
        }
        self.space();
        if let Some(token68) = self.token68() {
            challenge.token68 = Some(SecretText::secret(Secret::new(token68)));
            return Ok(challenge);
        }
        // Whether the next item is parted from the last by a comma: a scheme
        // that is not follows another scheme's space, which only a token68
        // may.
        let mut parted = false;
        loop {
            parted |= self.separators();
            let before = self.0;
            let Some(name) = self.token().map(str::to_ascii_lowercase) else {
                // The end, or what no item opens with.
                return if self.done() {
                    Ok(challenge)
                } else {
                    Err(ChallengeError::Malformed)
                };
            };
            self.space();
            if !self.eat('=') {
                // A name alone is the scheme of the next challenge.
                self.0 = before;
                return if parted {
                    Ok(challenge)
                } else {
                    Err(ChallengeError::Malformed)
                };
            }
            if challenge.parameter(&name).is_some() {
                return Err(ChallengeError::Malformed);
            }
            if challenge.parameters.len() == MOST_PARAMETERS {
                return Err(ChallengeError::TooMany);
            }
            let value = self.value()?;
            let value = if SHOWN.contains(&name.as_str()) {
                SecretText::plain(value)
            } else {
                SecretText::secret(Secret::new(value))
            };
            challenge.parameters.push((name, value));
            self.item_ends()?;
            parted = true;
        }
    }

    /// A token68 and the end of its item, where one is next; nothing, and
    /// nothing read, where what is next is not one.
    ///
    /// A token68 may end in `=`, and a parameter has a value after its `=`,
    /// so `abc=` is a token68 and `abc=def` a parameter.
    fn token68(&mut self) -> Option<String> {
        let before = self.0;
        let length = self.0.find(|c: char| !token68(c)).unwrap_or(self.0.len());
        let padded = self.0.get(length..)?;
        let padding = padded
            .len()
            .saturating_sub(padded.trim_start_matches('=').len());
        let (token, rest) = self.0.split_at_checked(length.saturating_add(padding))?;
        self.0 = rest;
        if length > 0 && self.item_ends().is_ok() {
            return Some(token.to_owned());
        }
        self.0 = before;
        None
    }

    /// A parameter's value after its `=`: a quoted string, or a bare value up
    /// to the space or comma after it.
    fn value(&mut self) -> Result<String, ChallengeError> {
        self.space();
        if self.eat('"') {
            return self.quoted().ok_or(ChallengeError::Malformed);
        }
        let length = self.0.find(|c: char| !bare(c)).unwrap_or(self.0.len());
        let (value, rest) = self
            .0
            .split_at_checked(length)
            .ok_or(ChallengeError::Malformed)?;
        if value.is_empty() {
            return Err(ChallengeError::Malformed);
        }
        self.0 = rest;
        Ok(value.to_owned())
    }
}

/// Whether `c` may stand in a token68 before its padding (RFC 9110, section
/// 11.2).
fn token68(c: char) -> bool {
    c.is_ascii_alphanumeric() || "-._~+/".contains(c)
}

/// Whether `c` may stand in a bare value: any visible character but a
/// comma, a quote and a backslash, so a URL reads whole, its query among it,
/// and the list around it still reads.
fn bare(c: char) -> bool {
    c.is_ascii_graphic() && !",\"\\".contains(c)
}

#[cfg(test)]
mod tests;
