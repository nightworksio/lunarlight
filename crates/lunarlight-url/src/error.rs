//! Why a text is no URL.

use std::fmt;

/// Why a text is no URL, or no host: the URL Standard's validation errors
/// that make the parser return failure, a few told apart.
///
/// It holds nothing of the text, which may hold a password.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Error {
    /// It has no scheme, and no base was given to resolve it against, or
    /// the base's path is opaque and it is no fragment.
    NoBase,
    /// A special URL's host is missing, or a login is followed by none.
    HostMissing,
    /// A host is empty once its escapes are read and its name mapped.
    EmptyHost,
    /// A host holds a character no host or domain may hold.
    ForbiddenCodePoint,
    /// A host ends in a number and is no IPv4 address.
    Ipv4,
    /// A host in brackets is no IPv6 address.
    Ipv6,
    /// A host is a name UTS #46 refuses, for the reason it gives.
    Domain(lunarlight_idna::Error),
    /// A port holds something other than digits, or is past 65535.
    Port,
}

impl Error {
    /// The kind of refusal, a word every language names it by.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::NoBase => "no_base",
            Self::HostMissing => "host_missing",
            Self::EmptyHost => "empty_host",
            Self::ForbiddenCodePoint => "forbidden_code_point",
            Self::Ipv4 => "ipv4",
            Self::Ipv6 => "ipv6",
            Self::Domain(_) => "domain",
            Self::Port => "port",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoBase => f.write_str("the text has no scheme and nothing to resolve it against"),
            Self::HostMissing => f.write_str("the URL has no host where it needs one"),
            Self::EmptyHost => f.write_str("the host is empty"),
            Self::ForbiddenCodePoint => f.write_str("the host holds a character no host may hold"),
            Self::Ipv4 => f.write_str("the host ends in a number and is no IPv4 address"),
            Self::Ipv6 => f.write_str("the host in brackets is no IPv6 address"),
            Self::Domain(error) => write!(f, "the host is no domain: {error}"),
            Self::Port => f.write_str("the port is not a number from 0 to 65535"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Domain(error) => Some(error),
            _ => None,
        }
    }
}
