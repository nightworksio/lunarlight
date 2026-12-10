//! Why a text is not an address or a range.

use std::fmt;

/// Why a text is not an address or a range.
///
/// It is the kind of fault and nothing else: it holds nothing of the text,
/// so it may be printed wherever the text may not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Error {
    /// The text is empty.
    Empty,
    /// The text is longer than any address or range is written in, and was
    /// not read.
    TooLong,
    /// The text is an IPv6 address followed by a zone, as in `fe80::1%eth0`.
    /// A zone names one of this machine's links and means nothing to any
    /// other, so the caller decides what to do with one, and none is taken
    /// along silently.
    Zone,
    /// The text is not an address as it is written: four decimal numbers
    /// from 0 to 255 with no zero before a digit, or IPv6 as RFC 4291
    /// writes it, without brackets.
    Address,
    /// The prefix is not a whole number from 0 to the address's length in
    /// bits, written with no zero before a digit, or, around an
    /// IPv4-mapped address, is shorter than the 96 bits before the IPv4
    /// host it maps, which no shorter range holds.
    Prefix,
    /// The range has a bit set past its prefix, as `10.0.0.1/8` has.
    HostBits,
}

impl Error {
    /// The error's kind, in `snake_case`: what a caller matches on, whatever
    /// the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::TooLong => "too_long",
            Self::Zone => "zone",
            Self::Address => "address",
            Self::Prefix => "prefix",
            Self::HostBits => "host_bits",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Empty => "the text is empty",
            Self::TooLong => "the text is longer than any address or range is written in",
            Self::Zone => "the address names a zone, which means nothing off this machine",
            Self::Address => "the text is not an IPv4 or IPv6 address as one is written",
            Self::Prefix => {
                "the prefix is not a whole number from 0 to the address's bits, or from 96 for an IPv4-mapped one"
            }
            Self::HostBits => "the range has a bit set past its prefix",
        })
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_error_has_a_kind_and_a_message_without_the_text() {
        for (error, kind, message) in [
            (Error::Empty, "empty", "the text is empty"),
            (
                Error::TooLong,
                "too_long",
                "the text is longer than any address or range is written in",
            ),
            (
                Error::Zone,
                "zone",
                "the address names a zone, which means nothing off this machine",
            ),
            (
                Error::Address,
                "address",
                "the text is not an IPv4 or IPv6 address as one is written",
            ),
            (
                Error::Prefix,
                "prefix",
                "the prefix is not a whole number from 0 to the address's bits, or from 96 for an IPv4-mapped one",
            ),
            (
                Error::HostBits,
                "host_bits",
                "the range has a bit set past its prefix",
            ),
        ] {
            assert_eq!(error.kind(), kind);
            assert_eq!(error.to_string(), message);
        }
    }
}
