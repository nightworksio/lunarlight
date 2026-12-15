//! Why a key could not be read, and why a port could not do what it was
//! asked.

use std::fmt;

use crate::algorithm::{Algorithm, KeyKind};

/// Why a key could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Reason {
    /// The text is not one PEM block with a label this reader takes.
    Armour,
    /// The bytes are not DER of the structure the key is written in, or a
    /// member of a JWK is not base64url.
    Encoding,
    /// The text is not a JWK, or a JWK set: not a JSON object, or without a
    /// member its key type needs.
    Json,
    /// The key is of an algorithm, a curve or a type that is not read here.
    Unsupported,
    /// The key is written correctly and cannot be a key: a coordinate or a
    /// private value of the wrong length, a zero modulus, an empty secret.
    Invalid,
    /// The text, a JWK set or the key in it is larger than is read.
    TooLarge,
}

impl Reason {
    /// The reason's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Armour => "armour",
            Self::Encoding => "encoding",
            Self::Json => "json",
            Self::Unsupported => "unsupported",
            Self::Invalid => "invalid",
            Self::TooLarge => "too_large",
        }
    }

    /// What the reason means, as the end of a sentence.
    const fn says(self) -> &'static str {
        match self {
            Self::Armour => {
                "it is not one PEM block of a key, with nothing around it but whitespace"
            }
            Self::Encoding => "its bytes are not written as the structure of a key is",
            Self::Json => "it is not a JWK of a key type with every member that type needs",
            Self::Unsupported => "it is of an algorithm, a curve or a type that is not read here",
            Self::Invalid => "a value in it has a length or a size that no key of its type has",
            Self::TooLarge => "it is larger than a key is read",
        }
    }
}

/// A key that could not be read: why, and the name of the secret it was
/// read from, where it has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyError {
    reason: Reason,
    name: Option<String>,
}

impl KeyError {
    /// A key that could not be read for `reason`.
    #[must_use]
    pub(crate) const fn new(reason: Reason) -> Self {
        Self { reason, name: None }
    }

    /// The same error, naming the secret the key was read from.
    #[must_use]
    pub(crate) fn named(mut self, name: Option<&str>) -> Self {
        self.name = name.map(str::to_owned);
        self
    }

    /// Why the key could not be read.
    #[must_use]
    pub const fn reason(&self) -> Reason {
        self.reason
    }

    /// The name of the secret the key was read from, where it has one.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Its reason's name, in `snake_case`, as [`Reason::kind`] says it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.reason.kind()
    }
}

impl From<Reason> for KeyError {
    fn from(reason: Reason) -> Self {
        Self::new(reason)
    }
}

impl fmt::Display for KeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let says = self.reason.says();
        match &self.name {
            Some(name) => write!(f, "the key {name} cannot be read: {says}"),
            None => write!(f, "the key cannot be read: {says}"),
        }
    }
}

impl std::error::Error for KeyError {}

/// Why a signature, a public key, or a sealed or opened value could not be
/// made.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum CryptoError {
    /// The key is not of the kind the algorithm takes.
    WrongKey {
        /// The algorithm the key was handed for.
        algorithm: Algorithm,
        /// The name of the secret the key was read from, where it has one.
        name: Option<String>,
    },
    /// The key is of the right kind, and the implementation refuses it: an
    /// RSA modulus shorter or longer than it takes, a point that is not on
    /// its curve, a scalar that is zero or not below its curve's order, or
    /// a private key whose public half does not match it. It is the same
    /// refusal whether the key was handed over to sign, to verify, to agree
    /// a secret or to seal.
    Refused {
        /// The name of the secret the key was read from, where it has one.
        name: Option<String>,
    },
    /// The implementation does not make or check signatures of the
    /// algorithm.
    Unsupported {
        /// The algorithm.
        algorithm: Algorithm,
    },
    /// The implementation gives no public half of a key of this kind: it
    /// was built without the kind, or its host's library does not read it.
    /// It names the kind, where [`CryptoError::Refused`] is a key of a kind
    /// it takes that it refuses, so that a caller knows to give another
    /// kind of key, or to choose another implementation, rather than to
    /// make a new key of the same kind.
    UnsupportedKey {
        /// The kind of the key.
        kind: KeyKind,
        /// The name of the secret the key was read from, where it has one.
        name: Option<String>,
    },
    /// The key could not be read from the secret it was handed in, which a
    /// caller that reads a key and uses it in one step is answered with.
    /// It says why as the [`KeyError`] does, by the secret's name and never
    /// by anything the key holds.
    Unread(KeyError),
    /// Nothing can be sealed under the key here: the host has no source of
    /// random bytes for a nonce, or no cipher.
    Unsealable {
        /// The name of the secret the key was read from, where it has one.
        name: Option<String>,
    },
    /// What was sealed cannot be opened: it was sealed under another key, for
    /// another purpose or bound to other data, or changed since.
    Unsealed {
        /// The name of the secret the key was read from, where it has one.
        name: Option<String>,
    },
    /// The value is longer than the form it is sealed in holds: a push
    /// message and its padding past what a push service takes.
    TooLong {
        /// The most bytes it may have.
        limit: usize,
    },
    /// The coding asked for cannot be written: records of fewer than
    /// [`FEWEST_RECORD_BYTES`](crate::FEWEST_RECORD_BYTES), which leave no
    /// room for a byte of the body beside its delimiter and tag, or a key
    /// id longer than the 255 bytes the one byte of its length counts. It
    /// says nothing of the key or of the host, so it is a refusal of its
    /// own, told apart from one that nothing can be sealed here.
    Uncodable,
}

impl CryptoError {
    /// The reason's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::WrongKey { .. } => "wrong_key",
            Self::Refused { .. } => "refused",
            Self::Unsupported { .. } => "unsupported",
            Self::UnsupportedKey { .. } => "unsupported_key",
            Self::Unread(_) => "unread",
            Self::Unsealable { .. } => "unsealable",
            Self::Unsealed { .. } => "unsealed",
            Self::TooLong { .. } => "too_long",
            Self::Uncodable => "uncodable",
        }
    }
}

impl fmt::Display for CryptoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let key = |name: &Option<String>| match name {
            Some(name) => format!("the key {name}"),
            None => "the key".to_owned(),
        };
        match self {
            Self::WrongKey { algorithm, name } => write!(
                f,
                "{} is not a key {algorithm} signs or verifies with; give {}",
                key(name),
                algorithm.key()
            ),
            Self::Refused { name } => write!(
                f,
                "{} is refused here: its size, or a number in it, is not one this implementation signs, verifies, agrees or seals with",
                key(name)
            ),
            Self::Unsupported { algorithm } => {
                write!(f, "no signature of {algorithm} is made or checked here")
            }
            Self::UnsupportedKey { kind, name: None } => {
                write!(f, "no public key of {kind} is given here")
            }
            Self::UnsupportedKey {
                kind,
                name: Some(name),
            } => write!(f, "no public key of the key {name}, {kind}, is given here"),
            Self::Unread(error) => fmt::Display::fmt(error, f),
            Self::Unsealable { name } => {
                write!(f, "nothing can be sealed under {} here", key(name))
            }
            Self::Unsealed { name } => write!(
                f,
                "what was sealed under {} cannot be opened: it was sealed under another key, for another purpose or bound to other data, or changed since",
                key(name)
            ),
            Self::TooLong { limit } => write!(
                f,
                "the value is longer than the {limit} bytes it may have to be sealed"
            ),
            Self::Uncodable => write!(
                f,
                "a body is coded in records of at least {} bytes, under a key id of at most 255 bytes",
                crate::FEWEST_RECORD_BYTES
            ),
        }
    }
}

impl std::error::Error for CryptoError {}

/// A key that cannot be read is why nothing was done with it, so that one
/// `?` reads a key and signs with it.
impl From<KeyError> for CryptoError {
    fn from(error: KeyError) -> Self {
        Self::Unread(error)
    }
}

#[cfg(test)]
mod tests;
