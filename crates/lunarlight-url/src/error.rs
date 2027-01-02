//! Why a text is no URL.

use lunarlight_said::Message;

use crate::messages;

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
    /// The text is longer than [`MOST_URL_BYTES`](crate::MOST_URL_BYTES),
    /// and is not read.
    TooLong,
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
            Self::TooLong => "too_long",
        }
    }
}

impl Error {
    fn message(&self) -> Message<'_> {
        match self {
            Self::NoBase => messages::kind_no_base(),
            Self::HostMissing => messages::kind_host_missing(),
            Self::EmptyHost => messages::kind_empty_host(),
            Self::ForbiddenCodePoint => messages::kind_forbidden_code_point(),
            Self::Ipv4 => messages::kind_ipv4(),
            Self::Ipv6 => messages::kind_ipv6(),
            Self::Domain(error) => messages::kind_domain(error),
            Self::Port => messages::kind_port(),
            Self::TooLong => messages::kind_too_long(),
        }
    }
}

lunarlight_said::says!(Error);

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Domain(error) => Some(error),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error as _;

    use super::Error;

    #[test]
    fn each_refusal_has_its_kind_and_its_sentence() {
        for (error, kind, sentence) in [
            (
                Error::NoBase,
                "no_base",
                "the text has no scheme and nothing to resolve it against",
            ),
            (
                Error::HostMissing,
                "host_missing",
                "the URL has no host where it needs one",
            ),
            (Error::EmptyHost, "empty_host", "the host is empty"),
            (
                Error::ForbiddenCodePoint,
                "forbidden_code_point",
                "the host holds a character no host may hold",
            ),
            (
                Error::Ipv4,
                "ipv4",
                "the host ends in a number and is no IPv4 address",
            ),
            (
                Error::Ipv6,
                "ipv6",
                "the host in brackets is no IPv6 address",
            ),
            (
                Error::Domain(lunarlight_idna::Error::Bidi),
                "domain",
                "the host is no domain: a label of a name written right to left breaks the Bidi rule",
            ),
            (
                Error::Port,
                "port",
                "the port is not a number from 0 to 65535",
            ),
            (
                Error::TooLong,
                "too_long",
                "the text is too long to be read as a URL",
            ),
        ] {
            assert_eq!(error.kind(), kind, "{error:?}");
            assert_eq!(error.to_string(), sentence, "{error:?}");
        }
    }

    #[test]
    fn a_refused_domain_is_caused_by_what_uts46_said_and_nothing_else_is_caused() {
        let domain = Error::Domain(lunarlight_idna::Error::Std3);
        let source = domain.source().map(ToString::to_string);
        assert_eq!(
            source.as_deref(),
            Some("a label holds ASCII that STD3 does not take")
        );
        assert!(Error::Port.source().is_none());
    }
}
