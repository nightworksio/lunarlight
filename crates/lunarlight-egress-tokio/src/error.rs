//! Why the connections of a policy cannot be made.

use std::error::Error;
use std::fmt;

use lunarlight_native::TlsError;

/// Why the connections of a policy cannot be made.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum BuildError {
    /// The policy leaves names unchecked, which is for a host that cannot
    /// check them. This one can.
    Unchecked,
    /// The policy names a proxy and keeps connections out of internal
    /// addresses. A proxy connects where it is asked to, so nothing here
    /// could keep that.
    Proxied,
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
    /// The proxy cannot be read, or is not one this speaks to.
    Proxy {
        /// Why, without the proxy's URL, which may hold a password.
        reason: String,
    },
    /// The connections cannot be set up as the policy asks.
    Unmade {
        /// Why.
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
            Self::Roots { .. } => "roots",
            Self::Identity { .. } => "identity",
            Self::Proxy { .. } => "proxy",
            Self::Unmade { .. } => "unmade",
        }
    }
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unchecked => f.write_str(
                "names can be checked here, so a policy may not leave them unchecked",
            ),
            Self::Proxied => f.write_str(
                "a proxy connects where it is asked to, so a policy that names one has to allow internal addresses",
            ),
            Self::Roots { origin, reason } => {
                write!(f, "the certificate authorities in {origin} could not be read: {reason}")
            }
            Self::Identity { reason } => {
                write!(f, "the client's certificate could not be read: {reason}")
            }
            Self::Proxy { reason } => write!(f, "the proxy cannot be used: {reason}"),
            Self::Unmade { reason } => write!(f, "the connections could not be set up: {reason}"),
        }
    }
}

impl Error for BuildError {}

impl From<TlsError> for BuildError {
    fn from(error: TlsError) -> Self {
        match error {
            TlsError::Roots { origin, reason } => Self::Roots { origin, reason },
            TlsError::Identity { reason } => Self::Identity { reason },
            unmade => Self::Unmade {
                reason: unmade.to_string(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_error_reads_as_a_sentence_and_names_its_kind() {
        let reason = || "it is empty".to_owned();
        for (error, kind, said) in [
            (
                BuildError::Unchecked,
                "unchecked",
                "names can be checked here, so a policy may not leave them unchecked",
            ),
            (
                BuildError::Proxied,
                "proxied",
                "a proxy connects where it is asked to, so a policy that names one has to allow internal addresses",
            ),
            (
                BuildError::Roots {
                    origin: "ca.pem".to_owned(),
                    reason: reason(),
                },
                "roots",
                "the certificate authorities in ca.pem could not be read: it is empty",
            ),
            (
                BuildError::Identity { reason: reason() },
                "identity",
                "the client's certificate could not be read: it is empty",
            ),
            (
                BuildError::Proxy { reason: reason() },
                "proxy",
                "the proxy cannot be used: it is empty",
            ),
            (
                BuildError::Unmade { reason: reason() },
                "unmade",
                "the connections could not be set up: it is empty",
            ),
        ] {
            assert_eq!(error.to_string(), said);
            assert_eq!(error.kind(), kind);
        }
    }

    #[test]
    fn tls_that_cannot_be_made_is_said_as_the_policy_s_part_or_the_connections_s() {
        let reason = "it is empty".to_owned();
        let roots = TlsError::Roots {
            origin: "ca.pem".to_owned(),
            reason: reason.clone(),
        };
        assert_eq!(BuildError::from(roots).kind(), "roots");
        let identity = TlsError::Identity {
            reason: reason.clone(),
        };
        assert_eq!(BuildError::from(identity).kind(), "identity");
        let unmade = BuildError::from(TlsError::Unmade { reason });
        assert_eq!(
            unmade.to_string(),
            "the connections could not be set up: TLS could not be set up: it is empty"
        );
    }
}
