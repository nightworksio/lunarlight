//! Why a request to a push service was not written.

use std::fmt;

use lunarlight_crypto::{CryptoError, KeyError};

use crate::endpoint::MOST_ENDPOINT_BYTES;
use crate::message::{MOST_TOPIC_CHARS, MOST_TTL};
use crate::subscription::MOST_SUBSCRIPTION_BYTES;

/// What was wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The endpoint is not an `https` URL with a host, without a login or a
    /// fragment, of at most [`MOST_ENDPOINT_BYTES`] printable ASCII
    /// characters.
    Endpoint,
    /// The subscription's JSON is longer than [`MOST_SUBSCRIPTION_BYTES`],
    /// is not an object, or lacks its `endpoint` or one of its `keys` as
    /// text.
    Subscription,
    /// The browser's `p256dh` or `auth` cannot be read, as
    /// [`Error::key`] says.
    Keys,
    /// A topic is not 1 to [`MOST_TOPIC_CHARS`] characters of base64url's
    /// alphabet.
    Topic,
    /// The time to keep the message is longer than [`MOST_TTL`].
    Ttl,
    /// The payload and its padding are longer than a push message holds,
    /// [`MOST_PUSH_BYTES`](lunarlight_crypto::MOST_PUSH_BYTES).
    TooLong,
    /// The VAPID token is asked to last less than a second or longer than a
    /// day.
    Lifetime,
    /// The sealer could not seal the payload for the browser, as
    /// [`Error::crypto`] says: its key is not a point on the curve, or the
    /// host has no random bytes.
    Sealing,
    /// The signer refused the VAPID key, as [`Error::crypto`] says: its
    /// public half is not its own, or it is not a key the signer takes.
    Signing,
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Endpoint => "endpoint",
            Self::Subscription => "subscription",
            Self::Keys => "keys",
            Self::Topic => "topic",
            Self::Ttl => "ttl",
            Self::TooLong => "too_long",
            Self::Lifetime => "lifetime",
            Self::Sealing => "sealing",
            Self::Signing => "signing",
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Endpoint => write!(
                f,
                "the endpoint is not an https URL with a host, no login and no fragment, of at most {MOST_ENDPOINT_BYTES} bytes"
            ),
            Self::Subscription => write!(
                f,
                "the subscription is not a JSON object of at most {MOST_SUBSCRIPTION_BYTES} bytes with an endpoint and the keys p256dh and auth as text"
            ),
            Self::Keys => f.write_str("the browser's p256dh or auth cannot be read"),
            Self::Topic => write!(
                f,
                "a topic is 1 to {MOST_TOPIC_CHARS} letters, digits, - and _"
            ),
            Self::Ttl => write!(
                f,
                "a push service keeps a message for at most {MOST_TTL} seconds"
            ),
            Self::TooLong => write!(
                f,
                "the payload and its padding are longer than the {} bytes a push message holds",
                lunarlight_crypto::MOST_PUSH_BYTES
            ),
            Self::Lifetime => {
                f.write_str("a VAPID token is good for at least a second and at most 24 hours")
            }
            Self::Sealing => f.write_str("the payload could not be sealed for the browser"),
            Self::Signing => f.write_str("the VAPID token could not be signed with the key"),
        }
    }
}

/// Why a request was not written: its [`Kind`], with the key's or the
/// port's own reason where one of them refused.
///
/// It holds no part of the subscription, the payload or the key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    kind: Kind,
    key: Option<KeyError>,
    crypto: Option<CryptoError>,
}

impl Error {
    /// An error of `kind` alone.
    pub(crate) const fn new(kind: Kind) -> Self {
        Self {
            kind,
            key: None,
            crypto: None,
        }
    }

    /// The browser's keys could not be read, as `error` says.
    pub(crate) const fn keys(error: KeyError) -> Self {
        Self {
            kind: Kind::Keys,
            key: Some(error),
            crypto: None,
        }
    }

    /// A port refused, as `error` says, while doing what `kind` names.
    pub(crate) const fn refused(kind: Kind, error: CryptoError) -> Self {
        Self {
            kind,
            key: None,
            crypto: Some(error),
        }
    }

    /// What was wrong.
    #[must_use]
    pub const fn reason(&self) -> Kind {
        self.kind
    }

    /// What was wrong, in `snake_case`: the [`name`](Kind::name) of the
    /// [`reason`](Self::reason), the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// Why a browser's key could not be read, where that is the reason.
    #[must_use]
    pub const fn key(&self) -> Option<&KeyError> {
        self.key.as_ref()
    }

    /// Why the sealer or the signer refused, where that is the reason.
    #[must_use]
    pub const fn crypto(&self) -> Option<&CryptoError> {
        self.crypto.as_ref()
    }
}

/// The reason, then the key's or the port's own account of it.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.kind, f)?;
        if let Some(key) = &self.key {
            write!(f, ": {key}")?;
        }
        if let Some(crypto) = &self.crypto {
            write!(f, ": {crypto}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match (&self.key, &self.crypto) {
            (Some(key), _) => Some(key),
            (None, Some(crypto)) => Some(crypto),
            (None, None) => None,
        }
    }
}

#[cfg(test)]
mod tests;
