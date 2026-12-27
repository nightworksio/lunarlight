//! The names a certificate is made out to beside its subject: its subject
//! alternative names (RFC 5280, section 4.2.1.6), each by its kind.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use super::{MOST_PARTS, Name, X509Error, dotted};
use crate::der::{self, Element, Reader, Tag};

/// The most names a certificate is read to be made out to, and the most
/// subtrees its name constraints hold.
pub const MOST_NAMES: usize = 1024;

/// A name a certificate is made out to: a `GeneralName` of RFC 5280, of one
/// of the nine kinds it has.
///
/// A name written in `IA5String` is read where it is of at least one
/// character, each visible in ASCII. A space or a control character in one
/// is refused rather than read: a NUL inside a host's name has made one
/// reader see `example.org` where another saw what followed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlternativeName {
    /// A mailbox, an `rfc822Name`.
    Email(String),
    /// A host's name in DNS, a `dNSName`, as it is written: a wildcard and
    /// whatever else is not a host's name are the caller's to judge.
    Dns(String),
    /// A URI, a `uniformResourceIdentifier`.
    Uri(String),
    /// An address, an `iPAddress` of four or sixteen bytes.
    Address(IpAddr),
    /// A name of attributes, a `directoryName`.
    Directory(Name),
    /// A registered identifier, a `registeredID`, as dotted decimal.
    Registered(String),
    /// A name of a type the object identifier `oid` names, an `otherName`,
    /// whose value is the DER `value`.
    Other {
        /// The type, as dotted decimal.
        oid: String,
        /// The value, one element of DER, as it is written.
        value: Vec<u8>,
    },
    /// An X.400 address, the content of its `ORAddress` as it is written.
    X400(Vec<u8>),
    /// A name of an EDI party, its content as it is written.
    EdiParty(Vec<u8>),
}

impl AlternativeName {
    /// The kind's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Email(_) => "email",
            Self::Dns(_) => "dns",
            Self::Uri(_) => "uri",
            Self::Address(_) => "address",
            Self::Directory(_) => "directory",
            Self::Registered(_) => "registered",
            Self::Other { .. } => "other",
            Self::X400(_) => "x400",
            Self::EdiParty(_) => "edi_party",
        }
    }

    /// The names `value` lists: the `GeneralNames` a subject alternative
    /// name extension holds, in the order they are written.
    ///
    /// # Errors
    ///
    /// [`X509Error::Malformed`] where it is not one `SEQUENCE` of at least
    /// one element in DER, [`X509Error::TooLarge`] past [`MOST_NAMES`], and
    /// [`X509Error::UnreadableName`] where one of them is not a name
    /// written as its kind is.
    pub fn list(value: &[u8]) -> Result<Vec<Self>, X509Error> {
        let mut names = Reader::new(der::whole(value, Tag::SEQUENCE).ok_or(X509Error::Malformed)?);
        let mut read = Vec::new();
        while !names.is_empty() {
            if read.len() == MOST_NAMES {
                return Err(X509Error::TooLarge);
            }
            let name = names.any().ok_or(X509Error::Malformed)?;
            read.push(Self::of(&name).ok_or(X509Error::UnreadableName)?);
        }
        if read.is_empty() {
            return Err(X509Error::Malformed);
        }
        Ok(read)
    }

    /// The name `element` writes, by its tag. RFC 5280 tags each kind in
    /// place of its type's own tag, but a `directoryName`, whose type is a
    /// `CHOICE` and which is tagged around.
    pub(super) fn of(element: &Element<'_>) -> Option<Self> {
        let content = element.content();
        let tag = element.tag();
        Some(match (tag.number(), tag.constructed()) {
            _ if tag.class() != der::Class::Context => return None,
            (0, true) => {
                let mut pair = Reader::new(content);
                let oid = dotted(pair.element(Tag::OID)?)?;
                let value = pair.element(Tag::explicit(0))?;
                pair.end()?;
                let mut held = Reader::new(value);
                held.any()?;
                held.end()?;
                Self::Other {
                    oid,
                    value: value.to_vec(),
                }
            }
            (1, false) => Self::Email(visible(content)?),
            (2, false) => Self::Dns(visible(content)?),
            (3, true) => Self::X400(content.to_vec()),
            (4, true) => Self::Directory(directory(content)?),
            (5, true) => Self::EdiParty(content.to_vec()),
            (6, false) => Self::Uri(visible(content)?),
            (7, false) => Self::Address(address(content)?),
            (8, false) => Self::Registered(dotted(content)?),
            _ => return None,
        })
    }
}

/// The text `content` writes in `IA5String`, where it is of at least one
/// character and each is visible.
fn visible(content: &[u8]) -> Option<String> {
    let whole = !content.is_empty() && content.iter().all(u8::is_ascii_graphic);
    whole.then(|| content.iter().copied().map(char::from).collect())
}

/// The address of the four or sixteen bytes `octets`.
fn address(octets: &[u8]) -> Option<IpAddr> {
    if let Ok(four) = <[u8; 4]>::try_from(octets) {
        return Some(IpAddr::V4(Ipv4Addr::from(four)));
    }
    let sixteen = <[u8; 16]>::try_from(octets).ok()?;
    Some(IpAddr::V6(Ipv6Addr::from(sixteen)))
}

/// The name `der` is whole, of at most [`MOST_PARTS`] attributes.
pub(super) fn directory(der: &[u8]) -> Option<Name> {
    let name = Name::read(der, der::whole(der, Tag::SEQUENCE)?)?;
    (name.attributes().len() <= MOST_PARTS).then_some(name)
}
