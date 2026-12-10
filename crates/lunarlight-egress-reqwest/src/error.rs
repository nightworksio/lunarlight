//! Why a client could not be built.

use std::error::Error;
use std::fmt;

use lunarlight_native::TlsError;

/// Why a client could not be built.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum BuildError {
    /// The policy leaves names unchecked, which is for a host that cannot
    /// check them. This one can.
    Unchecked,
    /// The policy names a proxy and keeps requests out of internal addresses.
    /// A proxy looks names up itself, so nothing here could keep that.
    Proxied,
    /// The proxy is reached over `http` and its URL carries a user, who would
    /// be sent in the clear.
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
    /// The proxy or the TLS cannot be set up.
    Client {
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
            Self::Client { .. } => "client",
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
                "a proxy looks names up itself, so a policy that names one has to allow internal addresses",
            ),
            Self::Proxy { reason } => write!(f, "the proxy cannot be used: {reason}"),
            Self::Roots { origin, reason } => {
                write!(f, "the certificate authorities in {origin} could not be read: {reason}")
            }
            Self::Identity { reason } => {
                write!(f, "the client's certificate could not be read: {reason}")
            }
            Self::Client { reason } => write!(f, "the HTTP client could not be built: {reason}"),
        }
    }
}

impl Error for BuildError {}

impl From<reqwest::Error> for BuildError {
    fn from(error: reqwest::Error) -> Self {
        Self::Client {
            reason: reason(error),
        }
    }
}

impl From<TlsError> for BuildError {
    fn from(error: TlsError) -> Self {
        match error {
            TlsError::Roots { origin, reason } => Self::Roots { origin, reason },
            TlsError::Identity { reason } => Self::Identity { reason },
            // Every way TLS cannot be made that is not one of the policy's
            // own inputs is the client's.
            unmade => Self::Client {
                reason: unmade.to_string(),
            },
        }
    }
}

/// The client's account of `error`, every cause of it, without the URL: a
/// secret in a URL is percent-encoded there, and would not be recognised as
/// the one to take out.
pub(crate) fn reason(error: reqwest::Error) -> String {
    let error = error.without_url();
    let mut reason = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        reason = format!("{reason}: {cause}");
        source = cause.source();
    }
    reason
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_error_reads_as_a_sentence_and_names_its_kind() {
        for (error, kind, said) in [
            (
                BuildError::Unchecked,
                "unchecked",
                "names can be checked here, so a policy may not leave them unchecked",
            ),
            (
                BuildError::Proxied,
                "proxied",
                "a proxy looks names up itself, so a policy that names one has to allow internal addresses",
            ),
            (
                BuildError::Proxy {
                    reason: "it is told no one".to_owned(),
                },
                "proxy",
                "the proxy cannot be used: it is told no one",
            ),
            (
                BuildError::Roots {
                    origin: "ca.pem".to_owned(),
                    reason: "it is empty".to_owned(),
                },
                "roots",
                "the certificate authorities in ca.pem could not be read: it is empty",
            ),
            (
                BuildError::Identity {
                    reason: "it is empty".to_owned(),
                },
                "identity",
                "the client's certificate could not be read: it is empty",
            ),
            (
                BuildError::Client {
                    reason: "no TLS".to_owned(),
                },
                "client",
                "the HTTP client could not be built: no TLS",
            ),
        ] {
            assert_eq!(error.to_string(), said);
            assert_eq!(error.kind(), kind);
        }
    }

    #[test]
    fn tls_that_cannot_be_made_is_said_as_the_policy_s_part_or_the_client_s() {
        let (origin, reason) = ("ca.pem".to_owned(), "it is empty".to_owned());
        let roots = TlsError::Roots {
            origin: origin.clone(),
            reason: reason.clone(),
        };
        let identity = TlsError::Identity {
            reason: reason.clone(),
        };
        let unmade = TlsError::Unmade {
            reason: reason.clone(),
        };
        assert_eq!(
            BuildError::from(roots),
            BuildError::Roots {
                origin,
                reason: reason.clone()
            }
        );
        assert_eq!(
            BuildError::from(identity),
            BuildError::Identity {
                reason: reason.clone()
            }
        );
        let reason = "TLS could not be set up: it is empty".to_owned();
        assert_eq!(BuildError::from(unmade), BuildError::Client { reason });
    }
}
