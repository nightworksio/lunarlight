//! A credential written into a header as it is: a bearer token, an API
//! key, a server's token.
//!
//! A credential arrives from somewhere a person wrote it: a file, an
//! environment variable, a vault. One that ends in the line end its file
//! ended in, or holds a space it was pasted with, cannot go into a header
//! as it is, and what happens to it then is each client's own check: one
//! refuses the request, one sends the header cut at the line end and
//! another header after it, and one trims the space. So a credential is
//! checked once, here, when it is given, and every request that carries
//! it carries one that every client sends the same way.
//!
//! A credential of HTTP Basic is not one of these: its user and password
//! are encoded before they are written, and
//! [`Authorization::basic_header`](crate::Authorization::basic_header)
//! checks them by a rule of its own.

use std::fmt;

use lunarlight_secret::{Secret, SecretText};

use crate::field;

/// A credential that a header carries as it is written.
///
/// It is printable ASCII and spaces, with no space at either end, the one
/// rule an [`IdempotencyKey`](crate::IdempotencyKey) is held to as well: a
/// control character would end the header early and start another, a byte
/// past ASCII is read differently by each stack, and a space at an end is
/// trimmed by some and kept by others. It is held as a secret, so its
/// `Debug` shows none of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Credential(Secret<String>);

impl Credential {
    /// `credential`, checked. Its name, where it has one, stays with it, so
    /// a header made from it is redacted by that name.
    ///
    /// # Errors
    ///
    /// [`CredentialError`] where it is empty, or holds a byte that is not
    /// printable ASCII or a space, or a space at an end, naming the byte
    /// it is at and never the credential.
    pub fn new(credential: Secret<String>) -> Result<Self, CredentialError> {
        let text = credential.expose();
        if text.is_empty() {
            return Err(CredentialError::new(CredentialKind::Empty, 0));
        }
        match field::unwritten(text) {
            Some(at) => Err(CredentialError::new(CredentialKind::Character, at)),
            None => Ok(Self(credential)),
        }
    }

    /// The header value that is the credential alone, such as an API
    /// key's.
    #[must_use]
    pub fn value(&self) -> SecretText {
        SecretText::secret(self.0.clone())
    }

    /// The header value of the credential under `scheme`, such as `Bearer`:
    /// the scheme, a space and the credential. The scheme is the caller's
    /// own word, written in its code.
    #[must_use]
    pub fn under(&self, scheme: &'static str) -> SecretText {
        SecretText::plain(format!("{scheme} ")).then_secret(self.0.clone())
    }

    /// The credential, for the caller that sends it otherwise than in a
    /// header.
    #[must_use]
    pub const fn secret(&self) -> &Secret<String> {
        &self.0
    }
}

/// What makes a text no credential a header carries as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CredentialKind {
    /// It is empty.
    Empty,
    /// It holds a byte that is not printable ASCII or a space, or a space
    /// at an end.
    Character,
}

impl CredentialKind {
    /// The kind's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Character => "character",
        }
    }
}

impl fmt::Display for CredentialKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Empty => "a credential is not empty",
            Self::Character => {
                "a credential is printable ASCII and spaces, with no space at an end"
            }
        })
    }
}

/// Why a text is no credential a header carries, and the byte it is at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CredentialError {
    kind: CredentialKind,
    at: usize,
}

impl CredentialError {
    /// The error of `kind` at the byte `at`.
    const fn new(kind: CredentialKind, at: usize) -> Self {
        Self { kind, at }
    }

    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> CredentialKind {
        self.kind
    }

    /// The kind's name, as [`CredentialKind::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The byte of the credential the fault is at, the first being 0: the
    /// byte that is refused, or 0 for an empty one.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.at
    }
}

impl fmt::Display for CredentialError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}, at byte {}", self.kind, self.at)
    }
}

impl std::error::Error for CredentialError {}

#[cfg(test)]
mod tests;
