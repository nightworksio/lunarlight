//! A URL's origin: the scheme, host and port that a browser holds apart
//! from every other, and that a credential is scoped to.

use std::fmt;

use crate::host::Host;
use crate::url::Url;

/// A URL's origin (section 4.5 of the URL Standard, as HTML defines an
/// origin).
///
/// A URL whose scheme is special, but `file`, has a tuple origin: its
/// scheme, host and port. A `blob` URL has the origin of the `http` or
/// `https` URL its path writes. Every other URL has an opaque origin, which
/// is the same origin as no other, and is written `null`.
#[derive(Debug, Clone)]
pub enum Origin {
    /// An origin that is the same origin as no other.
    Opaque,
    /// A scheme, a host and a port, which is none where the scheme's
    /// default is the URL's.
    Tuple {
        /// The scheme.
        scheme: String,
        /// The host.
        host: Host,
        /// The port, where it is not the scheme's default.
        port: Option<u16>,
    },
}

impl Origin {
    pub(crate) fn of(url: &Url) -> Self {
        match url.scheme() {
            "blob" => Url::parse(url.path())
                .ok()
                .filter(|inner| matches!(inner.scheme(), "http" | "https"))
                .map_or(Self::Opaque, |inner| Self::of(&inner)),
            // A URL of these schemes always has a host; one without is
            // opaque all the same.
            "ftp" | "http" | "https" | "ws" | "wss" => {
                url.host().map_or(Self::Opaque, |host| Self::Tuple {
                    scheme: url.scheme().to_owned(),
                    host: host.to_owned(),
                    port: url.port(),
                })
            }
            _ => Self::Opaque,
        }
    }

    /// Whether it is a tuple origin.
    #[must_use]
    pub const fn is_tuple(&self) -> bool {
        matches!(self, Self::Tuple { .. })
    }

    /// Whether it is the same origin as `other`: both tuples, of the same
    /// scheme, host and port. An opaque origin is the same as none here, as
    /// a URL's opaque origin is made anew each time it is asked for.
    #[must_use]
    pub fn same_origin(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Tuple { scheme, host, port },
                Self::Tuple {
                    scheme: other_scheme,
                    host: other_host,
                    port: other_port,
                },
            ) => scheme == other_scheme && host == other_host && port == other_port,
            _ => false,
        }
    }
}

impl fmt::Display for Origin {
    /// The origin as HTML serializes it: `scheme://host`, a `:` and the
    /// port where it has one, or `null` where it is opaque.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Opaque => f.write_str("null"),
            Self::Tuple { scheme, host, port } => {
                write!(f, "{scheme}://{host}")?;
                match port {
                    Some(port) => write!(f, ":{port}"),
                    None => Ok(()),
                }
            }
        }
    }
}
