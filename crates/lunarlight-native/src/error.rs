//! Why a native adapter cannot be built for a policy.

use std::error::Error;

use lunarlight_said::Message;

use crate::messages;
use crate::tls::TlsError;

/// Why a native adapter cannot be built for a policy: the same reasons, in
/// the same words, whichever adapter it is.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum BuildError {
    /// The policy leaves names unchecked, which is for a host that cannot
    /// check them. This one can.
    Unchecked,
    /// The policy names a proxy and keeps requests out of internal
    /// addresses, and the adapter asks the proxy for a name, which the
    /// proxy looks up itself, so nothing here could keep that.
    Proxied,
    /// The proxy cannot be read, is not one an adapter speaks to, would be
    /// told who asks in the clear where the policy sends no credential so,
    /// or would be checked as the host is.
    Proxy {
        /// Why, without the proxy's URL, which may hold a password.
        reason: String,
    },
    /// The certificate authorities the policy adds cannot be read.
    Roots {
        /// Where they were read from.
        origin: String,
        /// Why they cannot be read.
        reason: String,
    },
    /// The certificate the policy shows, or its key, cannot be read.
    Identity {
        /// Why, without the key.
        reason: String,
    },
    /// The client cannot be set up as the policy asks.
    Unmade {
        /// Why, without any URL.
        reason: String,
    },
}

impl BuildError {
    /// The reason's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Unchecked => "unchecked",
            Self::Proxied => "proxied",
            Self::Proxy { .. } => "proxy",
            Self::Roots { .. } => "roots",
            Self::Identity { .. } => "identity",
            Self::Unmade { .. } => "unmade",
        }
    }
}

impl BuildError {
    fn message(&self) -> Message<'_> {
        match self {
            Self::Unchecked => messages::build_unchecked(),
            Self::Proxied => messages::build_proxied(),
            Self::Proxy { reason } => messages::build_proxy(reason),
            // The same reasons as TLS's own, in the same words.
            Self::Roots { origin, reason } => messages::tls_roots(origin, reason),
            Self::Identity { reason } => messages::tls_identity(reason),
            Self::Unmade { reason } => messages::build_unmade(reason),
        }
    }
}

lunarlight_said::says!(BuildError);

impl Error for BuildError {}

impl From<TlsError> for BuildError {
    fn from(error: TlsError) -> Self {
        match error {
            TlsError::Roots { origin, reason } => Self::Roots { origin, reason },
            TlsError::Identity { reason } => Self::Identity { reason },
            // Every way TLS cannot be made that is not one of the policy's
            // own inputs is the client's.
            unmade => Self::Unmade {
                reason: unmade.to_string(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_said::Says as _;

    use super::*;

    #[test]
    fn each_error_reads_as_a_sentence_and_names_its_kind() {
        let reason = || "it is empty".to_owned();
        for (error, kind, said, id) in [
            (
                BuildError::Unchecked,
                "unchecked",
                "names can be checked here, so a policy may not leave them unchecked",
                "native.build.unchecked",
            ),
            (
                BuildError::Proxied,
                "proxied",
                "a proxy asked for a name looks it up itself, so a policy that names one has to allow internal addresses",
                "native.build.proxied",
            ),
            (
                BuildError::Proxy { reason: reason() },
                "proxy",
                "the proxy cannot be used: it is empty",
                "native.build.proxy",
            ),
            (
                BuildError::Roots {
                    origin: "ca.pem".to_owned(),
                    reason: reason(),
                },
                "roots",
                "the certificate authorities in ca.pem could not be read: it is empty",
                "native.tls.roots",
            ),
            (
                BuildError::Identity { reason: reason() },
                "identity",
                "the client's certificate could not be read: it is empty",
                "native.tls.identity",
            ),
            (
                BuildError::Unmade { reason: reason() },
                "unmade",
                "the client could not be set up: it is empty",
                "native.build.unmade",
            ),
        ] {
            assert_eq!(error.to_string(), said);
            assert_eq!(error.kind(), kind);
            assert_eq!(error.said().id(), id);
            assert!(!error.said().json().contains("empty"), "{error}");
        }
    }

    #[test]
    fn tls_that_cannot_be_made_is_said_as_the_policy_s_part_or_the_client_s() {
        let (origin, reason) = ("ca.pem".to_owned(), "it is empty".to_owned());
        let roots = TlsError::Roots {
            origin: origin.clone(),
            reason: reason.clone(),
        };
        assert_eq!(
            BuildError::from(roots),
            BuildError::Roots {
                origin,
                reason: reason.clone()
            }
        );
        let identity = TlsError::Identity {
            reason: reason.clone(),
        };
        assert_eq!(
            BuildError::from(identity),
            BuildError::Identity {
                reason: reason.clone()
            }
        );
        let unmade = BuildError::from(TlsError::Unmade { reason });
        assert_eq!(
            unmade.to_string(),
            "the client could not be set up: TLS could not be set up: it is empty"
        );
    }
}
