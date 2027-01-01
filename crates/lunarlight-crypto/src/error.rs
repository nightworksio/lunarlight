//! Why a key could not be read, and why a port could not do what it was
//! asked.

use lunarlight_said::Message;

use crate::algorithm::{Algorithm, KeyKind};
use crate::messages;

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
    const fn message(self) -> Message<'static> {
        match self {
            Self::Armour => messages::reason_armour(),
            Self::Encoding => messages::reason_encoding(),
            Self::Json => messages::reason_json(),
            Self::Unsupported => messages::reason_unsupported(),
            Self::Invalid => messages::reason_invalid(),
            Self::TooLarge => messages::reason_too_large(),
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

impl KeyError {
    fn message(&self) -> Message<'_> {
        messages::unread(&key(self.name()), &self.reason.message()).into_owned()
    }
}

lunarlight_said::says!(KeyError);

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
    /// The refusal of what does not open under the key read from the secret
    /// `name`, where it has one: whichever part of it did not hold, and in
    /// whichever form it was read.
    #[must_use]
    pub fn unsealed(name: Option<&str>) -> Self {
        Self::Unsealed {
            name: name.map(str::to_owned),
        }
    }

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

/// How a message names a key: by the secret it was read from, where that
/// has a name.
fn key(name: Option<&str>) -> Message<'_> {
    match name {
        Some(name) => messages::key_named(name),
        None => messages::key_unnamed(),
    }
}

impl CryptoError {
    fn message(&self) -> Message<'_> {
        match self {
            Self::WrongKey { algorithm, name } => {
                messages::failure_wrong_key(&key(name.as_deref()), algorithm, &algorithm.key())
                    .into_owned()
            }
            Self::Refused { name } => messages::failure_refused(&key(name.as_deref())).into_owned(),
            Self::Unsupported { algorithm } => {
                messages::failure_unsupported(algorithm).into_owned()
            }
            Self::UnsupportedKey { kind, name: None } => {
                messages::failure_unsupported_key(kind).into_owned()
            }
            Self::UnsupportedKey { kind, name } => {
                messages::failure_unsupported_key_named(&key(name.as_deref()), kind).into_owned()
            }
            Self::Unread(error) => error.message(),
            Self::Unsealable { name } => {
                messages::failure_unsealable(&key(name.as_deref())).into_owned()
            }
            Self::Unsealed { name } => {
                messages::failure_unsealed(&key(name.as_deref())).into_owned()
            }
            Self::TooLong { limit } => messages::failure_too_long(*limit),
            Self::Uncodable => messages::failure_uncodable(crate::FEWEST_RECORD_BYTES),
        }
    }
}

lunarlight_said::says!(CryptoError);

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
