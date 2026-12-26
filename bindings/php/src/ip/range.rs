//! `Lunarlight\Ip\Range`, a range of addresses in CIDR notation.

use std::net::{IpAddr, Ipv4Addr};

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::{Address, IpError};
use crate::thrown::made_by_factories;

/// A range of addresses in CIDR notation, `192.0.2.0/24`, read and matched
/// as the crate does.
///
/// A range is always its first address and its prefix, with no bit set
/// past the prefix, so one range has one spelling. A range written with
/// such a bit, as `10.0.0.1/8`, is refused rather than read as one its
/// writer may not have meant; `around()` masks those bits on purpose. An
/// IPv4-mapped address is matched as the IPv4 host it maps, and a client
/// is counted by `key()`.
#[php_class]
#[php(name = "Lunarlight\\Ip\\Range")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
pub struct Range(pub(crate) lunarlight_ip::Range);

/// The unspecified IPv4 address alone: what an object PHP makes with no
/// constructor holds, which PHP never makes of a final class of an
/// extension.
impl Default for Range {
    fn default() -> Self {
        Self(lunarlight_ip::key(IpAddr::V4(Ipv4Addr::UNSPECIFIED)))
    }
}

#[php_impl]
impl Range {
    /// The most bytes of a range: the longest address, a slash and three
    /// digits.
    const MOST_BYTES: i64 = 49;
    /// The prefix an IPv6 client is counted by: a household or a phone has
    /// a whole `/64` at least (RFC 6177, RFC 7934), and picks a new address
    /// in it as often as it likes. Named as it is, since ext-php-rs would
    /// part the `V` from the `6`.
    #[php(name = "KEY_PREFIX_V6")]
    const KEY_PREFIX_V6: i64 = 64;

    /// `text`, where it is a range: an address and a prefix after a slash,
    /// or an address alone, which is the range of that one address.
    ///
    /// # Errors
    ///
    /// An `IpError` where it is empty, longer than `MOST_BYTES`, its address
    /// is none, its prefix is none of its address, or a bit past the prefix
    /// is set.
    #[php(sensitive(text))]
    pub fn read(text: BinarySlice<u8>) -> Result<Self, PhpException> {
        lunarlight_ip::Range::read(&String::from_utf8_lossy(text.into()))
            .map(Self)
            .map_err(IpError::thrown)
    }

    /// The range of `prefix` bits that holds `address`: the address with
    /// every bit past the prefix cleared. No range of fewer than 96 bits
    /// holds an IPv4-mapped address, so such a prefix around one is
    /// refused, and a caller that wants the client's neighbours asks around
    /// the IPv4 address it maps.
    ///
    /// # Errors
    ///
    /// An `IpError` of `Reason::Prefix` where `prefix` is below 0, longer
    /// than the address, or shorter than 96 for an IPv4-mapped one.
    pub fn around(address: &Address, prefix: i64) -> Result<Self, PhpException> {
        u8::try_from(prefix)
            .or(Err(lunarlight_ip::Error::Prefix))
            .and_then(|prefix| lunarlight_ip::Range::around(address.0, prefix))
            .map(Self)
            .map_err(IpError::thrown)
    }

    /// The range a client at `address` is counted by: an IPv4 address on
    /// its own, an IPv6 address by the range of `KEY_PREFIX_V6` bits that
    /// holds it, and an IPv4-mapped address as the IPv4 host it maps. Its
    /// text is the same for every address of the client in every language.
    pub fn key(address: &Address) -> Self {
        Self(lunarlight_ip::key(address.0))
    }

    /// The ranges whose addresses are not public, in the order of their
    /// addresses, IPv4's first, with none a wider one holds: the table
    /// `Address::public()` judges by, for a firewall's rules or a list an
    /// application shows. An address is asked of `Address::public()`, as an
    /// IPv6 one that carries an IPv4 one is judged by the IPv4 one, which
    /// no range says.
    pub fn not_public() -> Vec<Self> {
        lunarlight_ip::not_public().into_iter().map(Self).collect()
    }

    /// The first address of the range.
    pub fn first(&self) -> Address {
        Address(self.0.first())
    }

    /// The last address the range holds: the first with every bit past the
    /// prefix set, or, for an IPv6 range of fewer than 96 bits that ends
    /// with the IPv4-mapped block, the address before it.
    pub fn last(&self) -> Address {
        Address(self.0.last())
    }

    /// How many leading bits every address of the range shares.
    pub fn prefix(&self) -> i64 {
        i64::from(self.0.prefix())
    }

    /// Whether `address` is in the range. An IPv4-mapped address is matched
    /// as the IPv4 host it maps, and a range within `::ffff:0:0/96` whose
    /// prefix reaches into the IPv4 part as the IPv4 range it maps; every
    /// other address is in a range of its own family alone.
    pub fn contains(&self, address: &Address) -> bool {
        self.0.contains(address.0)
    }

    /// The first address, a slash and the prefix: `192.0.2.0/24`.
    pub fn __to_string(&self) -> String {
        self.0.to_string()
    }
}
