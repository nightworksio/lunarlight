//! The keys a delivery is checked with.

use lunarlight_secret::Secret;

/// One key, as the vendor shows it: a signing secret, a public key, or a
/// token both sides know.
///
/// It is written here exactly as it was copied from the vendor. Each
/// [`Scheme`](crate::Scheme) knows how its vendor writes keys, so nobody has
/// to remember which of them is base64 after a prefix.
#[derive(Debug, Clone)]
pub struct Key {
    pub(crate) id: Option<String>,
    pub(crate) secret: Secret<String>,
}

impl Key {
    /// The key `secret`.
    #[must_use]
    pub const fn new(secret: Secret<String>) -> Self {
        Self { id: None, secret }
    }

    /// The key, with the id the vendor tells it apart by, or the caller.
    ///
    /// Two schemes have one: the id of a Twilio shared key, and the endpoint
    /// id of the asymmetric Standard Webhooks, which its signature covers.
    /// Under every other scheme the id is the caller's own name for the key,
    /// which the [`Verified`](crate::Verified) of a delivery it held for
    /// names, so a reader tells one account's deliveries from another's.
    #[must_use]
    pub fn with_id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }
}

/// The keys of one vendor that are active now.
///
/// More than one, because a key is replaced without refusing a delivery only
/// when the old and the new one are both accepted for a while.
#[derive(Debug, Clone, Default)]
pub struct Keys(pub(crate) Vec<Key>);

impl From<Secret<String>> for Keys {
    fn from(secret: Secret<String>) -> Self {
        Self(vec![Key::new(secret)])
    }
}

impl FromIterator<Key> for Keys {
    fn from_iter<I: IntoIterator<Item = Key>>(keys: I) -> Self {
        Self(keys.into_iter().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_key_is_printed() {
        let key = Key::new(Secret::new("hunter2")).with_id("primary");
        let keys: Keys = [key, Key::new(Secret::new("hunter3"))]
            .into_iter()
            .collect();
        let shown = format!("{keys:?}");
        assert!(shown.contains("primary"), "{shown}");
        assert!(!shown.contains("hunter"), "{shown}");
        let alone = Keys::from(Secret::new("hunter4"));
        assert_eq!(alone.0.len(), 1);
        assert_eq!(alone.0[0].secret.expose(), "hunter4");
    }
}
