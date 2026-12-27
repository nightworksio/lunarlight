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

use lunarlight_said::{Message, Sentence};
use lunarlight_secret::{Secret, SecretText};

use crate::{field, messages};

/// A credential that a header carries as it is written.
///
/// It is printable ASCII and spaces, with no space at either end, the one
/// rule an [`IdempotencyKey`](crate::IdempotencyKey) is held to as well: a
/// control character would end the header early and start another, a byte
/// past ASCII is read differently by each stack, and a space at an end is
/// trimmed by some and kept by others. It is held as a secret, so its
/// `Debug` shows none of it, and each header value written from it holds
/// that secret, with the hosts it is bound to where it is bound to any:
/// a request that would take it elsewhere is
/// [misdirected](crate::Request::misdirected), and is not sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Credential(Secret<String>);

impl Credential {
    /// What a component's own error says where a credential it was given
    /// is no `Credential`. Each component names such a refusal by a kind of
    /// its own, and every one of them says it in this one sentence, which
    /// names nothing of the credential.
    pub const REFUSED: &str =
        "the credential is empty, or holds a character its header cannot carry as it is written";

    /// What happened, what it means and what to do, where a credential is
    /// no `Credential`: the problem [`CredentialError`] explains itself
    /// with, and the one a component's own kind of that refusal explains
    /// itself with, so that each says it alike.
    pub const EXPLAINED: (&str, &str, &str) = (
        "A credential could not be carried in a header as it is.",
        "No request carries it, so it is sent nowhere.",
        "Give it as it was issued, of printable ASCII and spaces with no space or line end at \
         either end, as the detail says.",
    );

    /// [`REFUSED`](Self::REFUSED) as a message, for a component whose own
    /// error is one.
    #[must_use]
    pub const fn refused() -> Message<'static> {
        messages::credential_refused()
    }

    /// [`EXPLAINED`](Self::EXPLAINED) as messages: what happened, what it
    /// means and what to do.
    #[must_use]
    pub const fn explained() -> (Sentence<'static>, Sentence<'static>, Sentence<'static>) {
        (
            messages::explained_credential_what(),
            messages::explained_credential_means(),
            messages::explained_credential_todo(),
        )
    }

    /// `credential`, checked. Its name, where it has one, stays with it, so
    /// a header made from it is redacted by that name.
    ///
    /// # Errors
    ///
    /// [`CredentialError`] where it is empty, or holds a byte that is not
    /// printable ASCII or a space, or a space at an end, naming the byte
    /// it is at and never the credential.
    pub fn new(credential: Secret<String>) -> Result<Self, CredentialError> {
        match Self::refusal(credential.expose()) {
            Some(refused) => Err(refused),
            None => Ok(Self(credential)),
        }
    }

    /// Why `text` is no credential a header carries as it is, or `None`
    /// where it is one: what [`new`](Self::new) refuses, for a caller that
    /// asks only whether a text would do, as
    /// [`Headers::unwritable`](crate::Headers::unwritable) answers for a
    /// header.
    #[must_use]
    pub fn refusal(text: &str) -> Option<CredentialError> {
        if text.is_empty() {
            return Some(CredentialError::new(CredentialKind::Empty, 0));
        }
        field::unwritten(text).map(|at| CredentialError::new(CredentialKind::Character, at))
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
        SecretText::plain(format!("{scheme} ")).and_secret(self.0.clone())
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
