//! `Lunarlight\Ip\Address`, with the IPv4 address one `Carried`, the
//! `Form` it carries it in, and the `Special` blocks that hold one.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::{IpError, Range};
use crate::failure;
use crate::thrown::made_by_factories;

/// The form an IPv6 address carries an IPv4 one in, by the name it has in
/// every language.
#[php_enum]
#[php(name = "Lunarlight\\Ip\\Form")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// `::ffff:0:0/96`, IPv4-mapped (RFC 4291, section 2.5.5.2): how a
    /// socket of both families shows an IPv4 peer.
    #[php(value = "mapped")]
    Mapped,
    /// `::/96` but `::` and `::1`, IPv4-compatible (RFC 4291, section
    /// 2.5.5.1), deprecated.
    #[php(value = "compatible")]
    Compatible,
    /// `::ffff:0:0:0/96`, IPv4-translated (RFC 2765, section 2.1).
    #[php(value = "translated")]
    Translated,
    /// `64:ff9b::/96`, NAT64's well-known prefix (RFC 6052, section 2.1).
    #[php(value = "nat64")]
    Nat64,
    /// `2002::/16`, 6to4 (RFC 3056, section 2), the relay's IPv4 address
    /// next.
    #[php(value = "6to4")]
    SixToFour,
    /// `2001::/32`, Teredo (RFC 4380, section 4): the server's address, and
    /// the client's inverted.
    #[php(value = "teredo")]
    Teredo,
    /// An ISATAP interface identifier, `0:5efe` or `200:5efe` and an IPv4
    /// address, under any prefix (RFC 5214).
    #[php(value = "isatap")]
    Isatap,
}

/// An IPv4 or IPv6 address, read as the crate reads one and written as it
/// writes one, as RFC 5952 recommends. It keeps the family it was written
/// in.
///
/// IPv4 is four decimal numbers from 0 to 255 with no zero before a digit,
/// since one reader takes `010` as octal and another as decimal. IPv6 is
/// written as RFC 4291 writes it. Nothing else is read: no older IPv4 form,
/// no brackets, and no zone, which is refused by a reason of its own, since
/// it names one of this machine's links and means nothing to another.
#[php_class]
#[php(name = "Lunarlight\\Ip\\Address")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
pub struct Address(pub(crate) IpAddr);

/// The unspecified IPv4 address: what an object PHP makes with no
/// constructor holds, which PHP never makes of a final class of an
/// extension.
impl Default for Address {
    fn default() -> Self {
        Self(IpAddr::V4(Ipv4Addr::UNSPECIFIED))
    }
}

#[php_impl]
impl Address {
    /// The most bytes of an address:
    /// `0000:0000:0000:0000:0000:ffff:255.255.255.255`.
    const MOST_BYTES: i64 = 45;

    /// `text`, where it is an address as it is written.
    ///
    /// # Errors
    ///
    /// An `IpError` where it is empty, longer than `MOST_BYTES` (refused
    /// before it is read), an IPv6 address with a zone, or no address.
    #[php(sensitive(text))]
    pub fn read(text: BinarySlice<u8>) -> Result<Self, PhpException> {
        lunarlight_ip::read(&String::from_utf8_lossy(text.into()))
            .map(Self)
            .map_err(IpError::thrown)
    }

    /// The address of these 4 or 16 bytes, in the order a network sends
    /// them.
    ///
    /// # Errors
    ///
    /// An `IpError` of `Reason::Address` where they are neither 4 nor 16.
    #[php(sensitive(bytes))]
    pub fn of_bytes(bytes: BinarySlice<u8>) -> Result<Self, PhpException> {
        let bytes: &[u8] = bytes.into();
        if let Ok(four) = <[u8; 4]>::try_from(bytes) {
            return Ok(Self(IpAddr::V4(Ipv4Addr::from(four))));
        }
        <[u8; 16]>::try_from(bytes)
            .map(|sixteen| Self(IpAddr::V6(Ipv6Addr::from(sixteen))))
            .or(Err(lunarlight_ip::Error::Address))
            .map_err(IpError::thrown)
    }

    /// 4 or 6.
    pub fn version(&self) -> i64 {
        if self.0.is_ipv4() { 4 } else { 6 }
    }

    /// Its 4 or 16 bytes, in the order a network sends them.
    pub fn bytes(&self) -> Binary<u8> {
        Binary::from(match self.0 {
            IpAddr::V4(four) => four.octets().to_vec(),
            IpAddr::V6(six) => six.octets().to_vec(),
        })
    }

    /// The IPv4 address an IPv4-mapped one maps, and any other address as
    /// it is.
    pub fn unmapped(&self) -> Self {
        Self(self.0.to_canonical())
    }

    /// The IPv4 address this IPv6 one carries, and the form it carries it
    /// in, or `null` where it carries none.
    ///
    /// # Errors
    ///
    /// An `Error` where the crate names a form PHP has no case for, which
    /// no build of the extension's own crate does.
    pub fn carried(&self) -> Result<Option<Carried>, PhpException> {
        let IpAddr::V6(six) = self.0 else {
            return Ok(None);
        };
        lunarlight_ip::Carried::of(six).map(Carried::of).transpose()
    }

    /// Every block of IANA's registries of special-purpose addresses that
    /// holds the address, the widest first, of its own family alone: an
    /// IPv4-mapped address is in the IPv4-mapped block.
    pub fn special(&self) -> Vec<Special> {
        lunarlight_ip::special(self.0).map(Special::from).collect()
    }

    /// Whether the address is public: no block of IANA's registries that
    /// holds it says it is not globally reachable, and an IPv6 address that
    /// carries an IPv4 one carries a public one.
    pub fn public(&self) -> bool {
        lunarlight_ip::public(self.0)
    }

    /// Whether two addresses are the same, in the same family.
    pub fn same(&self, other: &Address) -> bool {
        self.0 == other.0
    }

    /// The address as the crate writes it.
    pub fn __to_string(&self) -> String {
        self.0.to_string()
    }
}

/// The IPv4 address an IPv6 address carries, and the form it carries it
/// in: a connection to such an address ends at the IPv4 one, so whoever
/// judges where one goes judges the IPv4 address too. Only the extension
/// makes one.
#[php_class]
#[php(name = "Lunarlight\\Ip\\Carried")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
pub struct Carried {
    form: Form,
    ipv4: Ipv4Addr,
    server: Option<Ipv4Addr>,
}

/// An IPv4-mapped unspecified address: what an object PHP makes with no
/// constructor holds, which PHP never makes of a final class of an
/// extension.
impl Default for Carried {
    fn default() -> Self {
        Self {
            form: Form::Mapped,
            ipv4: Ipv4Addr::UNSPECIFIED,
            server: None,
        }
    }
}

#[php_impl]
impl Carried {
    /// The form.
    #[php(getter)]
    pub fn get_form(&self) -> Form {
        self.form
    }

    /// The IPv4 address a connection ends at: for Teredo, the client's.
    #[php(getter)]
    pub fn get_ipv4(&self) -> Address {
        Address(IpAddr::V4(self.ipv4))
    }

    /// The Teredo server's address, for Teredo alone.
    #[php(getter)]
    pub fn get_server(&self) -> Option<Address> {
        self.server.map(|server| Address(IpAddr::V4(server)))
    }
}

impl Carried {
    /// What the crate read of an address that carries an IPv4 one.
    ///
    /// # Errors
    ///
    /// As `Address::carried()`.
    fn of(carried: lunarlight_ip::Carried) -> Result<Self, PhpException> {
        let form = Form::try_from(carried.name()).ok();
        let unknown = ("the crate named a form PHP has no case for", carried.name());
        let form = form.ok_or(unknown).map_err(failure::unmet)?;
        Ok(Self {
            form,
            ipv4: carried.ipv4(),
            server: carried.server(),
        })
    }
}

/// A block of IANA's registries of special-purpose addresses, and what the
/// registry says of the addresses in it. A flag is `null` where the
/// registry says `N/A`, or nothing, as it does for a block it deprecated.
/// Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Ip\\Special")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
pub struct Special {
    range: lunarlight_ip::Range,
    name: &'static str,
    source: Option<bool>,
    destination: Option<bool>,
    forwardable: Option<bool>,
    globally_reachable: Option<bool>,
    reserved_by_protocol: Option<bool>,
}

/// The block of the unspecified IPv4 address alone, which no registry
/// names or says anything of: what an object PHP makes with no constructor
/// holds, which PHP never makes of a final class of an extension.
impl Default for Special {
    fn default() -> Self {
        Self {
            range: lunarlight_ip::key(IpAddr::V4(Ipv4Addr::UNSPECIFIED)),
            name: "",
            source: None,
            destination: None,
            forwardable: None,
            globally_reachable: None,
            reserved_by_protocol: None,
        }
    }
}

impl From<lunarlight_ip::Special> for Special {
    fn from(block: lunarlight_ip::Special) -> Self {
        Self {
            range: block.range,
            name: block.name,
            source: block.source,
            destination: block.destination,
            forwardable: block.forwardable,
            globally_reachable: block.globally_reachable,
            reserved_by_protocol: block.reserved_by_protocol,
        }
    }
}

#[php_impl]
impl Special {
    /// The block.
    #[php(getter)]
    pub fn get_range(&self) -> Range {
        Range(self.range)
    }

    /// Its name in the registry, as IANA writes it, such as `Private-Use`.
    #[php(getter)]
    pub fn get_name(&self) -> &'static str {
        self.name
    }

    /// Whether an address of the block may be the source of a packet.
    #[php(getter)]
    pub fn get_source(&self) -> Option<bool> {
        self.source
    }

    /// Whether an address of the block may be the destination of a packet.
    #[php(getter)]
    pub fn get_destination(&self) -> Option<bool> {
        self.destination
    }

    /// Whether a router may forward a packet with an address of the block.
    #[php(getter)]
    pub fn get_forwardable(&self) -> Option<bool> {
        self.forwardable
    }

    /// Whether a packet with an address of the block may be forwarded
    /// across the internet.
    #[php(getter)]
    pub fn get_globally_reachable(&self) -> Option<bool> {
        self.globally_reachable
    }

    /// Whether the block is set aside by a protocol itself.
    #[php(getter)]
    pub fn get_reserved_by_protocol(&self) -> Option<bool> {
        self.reserved_by_protocol
    }
}
