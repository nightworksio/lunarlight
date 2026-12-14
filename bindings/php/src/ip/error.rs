//! `Lunarlight\Ip\IpError` and its `Reason`.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use crate::entries::runtime_exception;
use crate::enumeration;
use crate::thrown::{Made, made_by_factories};

/// Why a text is not an address or a range, by the name it has in every
/// language. An object PHP makes with no constructor holds the first,
/// which PHP never makes of a final class of an extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reason {
    /// The text is empty.
    #[default]
    Empty,
    /// The text is longer than any address or range is written in, and
    /// was not read.
    TooLong,
    /// The text is an IPv6 address followed by a zone, as in
    /// `fe80::1%eth0`, which means nothing off this machine.
    Zone,
    /// The text is not an address as one is written.
    Address,
    /// The prefix is not a whole number from 0 to the address's length in
    /// bits, or, around an IPv4-mapped address, is shorter than 96.
    Prefix,
    /// The range has a bit set past its prefix, as `10.0.0.1/8` has.
    HostBits,
}

impl Reason {
    /// Every case, in the order they are declared.
    const ALL: [Self; 6] = [
        Self::Empty,
        Self::TooLong,
        Self::Zone,
        Self::Address,
        Self::Prefix,
        Self::HostBits,
    ];

    /// The crate's error this case is.
    pub(crate) const fn read(self) -> lunarlight_ip::Error {
        match self {
            Self::Empty => lunarlight_ip::Error::Empty,
            Self::TooLong => lunarlight_ip::Error::TooLong,
            Self::Zone => lunarlight_ip::Error::Zone,
            Self::Address => lunarlight_ip::Error::Address,
            Self::Prefix => lunarlight_ip::Error::Prefix,
            Self::HostBits => lunarlight_ip::Error::HostBits,
        }
    }

    /// The case the crate's error is. The crate's errors may grow, and one
    /// PHP has no case for yet is said as the text not being an address,
    /// while the message says the crate's own words.
    fn of(error: lunarlight_ip::Error) -> Self {
        Self::ALL
            .into_iter()
            .find(|case| case.read() == error)
            .unwrap_or(Self::Address)
    }
}

enumeration::enumeration!(Reason, "Lunarlight\\Ip\\Reason", [
    Empty = "Empty": "empty",
    TooLong = "TooLong": "too_long",
    Zone = "Zone": "zone",
    Address = "Address": "address",
    Prefix = "Prefix": "prefix",
    HostBits = "HostBits": "host_bits",
]);

/// Why a text is not an address or a range: the kind of fault and nothing
/// else. It holds nothing of the text, so it may be printed wherever the
/// text may not.
#[php_class]
#[php(name = "Lunarlight\\Ip\\IpError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct IpError {
    reason: Reason,
}

#[php_impl]
impl IpError {
    /// What is wrong.
    #[php(getter)]
    pub fn get_reason(&self) -> Reason {
        self.reason
    }

    /// What is wrong.
    pub fn reason(&self) -> Reason {
        self.reason
    }

    /// What is wrong, in `snake_case`: the name of the reason, the same in
    /// every language.
    pub fn kind(&self) -> &'static str {
        self.reason.read().kind()
    }
}

impl IpError {
    /// The crate's refusal, to be thrown.
    pub(crate) fn thrown(error: lunarlight_ip::Error) -> PhpException {
        Made::new(
            Self {
                reason: Reason::of(error),
            },
            error.to_string(),
        )
        .thrown()
    }
}
