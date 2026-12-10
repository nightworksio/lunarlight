//! Why a client could not be built.

use std::error::Error;
use std::fmt;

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

impl From<rustls::Error> for BuildError {
    fn from(error: rustls::Error) -> Self {
        Self::Client {
            reason: error.to_string(),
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
}
