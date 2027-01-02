//! The certificate a client shows a service that asks who connects.

use std::fmt;

use lunarlight_secret::Secret;

/// A client's certificate and its key, shown to a service that asks who
/// connects, as a bank's API or a service inside a stack may.
///
/// The key is a [`Secret`], so neither `Debug` nor anything that shows a
/// policy shows it; an adapter reads it once, as it builds its TLS, and
/// keeps it in the form its TLS library holds a key in.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Identity {
    /// The client's certificate, and after it any between it and the
    /// authority that signed it, in PEM.
    pub chain: String,
    /// The certificate's private key, in PEM: PKCS #8, SEC 1 or PKCS #1.
    pub key: Secret<String>,
}

impl Identity {
    /// The certificates in `chain`, shown with the key `key`.
    #[must_use]
    pub fn new(chain: impl Into<String>, key: Secret<String>) -> Self {
        Self {
            chain: chain.into(),
            key,
        }
    }
}

/// The length of the chain, and the key redacted.
impl fmt::Debug for Identity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Identity")
            .field(
                "chain",
                &format_args!(
                    "{} {}",
                    self.chain.len(),
                    if self.chain.len() == 1 {
                        "byte"
                    } else {
                        "bytes"
                    }
                ),
            )
            .field("key", &self.key)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_is_never_shown() {
        let key =
            "-----BEGIN PRIVATE KEY-----\nMC4CAQAwBQYDK2VwBCIEIA==\n-----END PRIVATE KEY-----\n";
        let identity = Identity::new("-----BEGIN CERTIFICATE-----\n", Secret::new(key));
        let shown = format!("{identity:?}");
        assert!(!shown.contains("MC4CAQAw"), "{shown}");
        assert_eq!(
            shown,
            format!("Identity {{ chain: 28 bytes, key: {:?} }}", identity.key)
        );
        assert_eq!(identity.key.expose(), key);
        let one = Identity::new("-", Secret::new(key));
        assert!(format!("{one:?}").contains("chain: 1 byte,"), "{one:?}");
        assert_eq!(identity.clone(), identity);
    }
}
