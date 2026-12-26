//! The names an authority lets the certificates below it bear: its name
//! constraints (RFC 5280, section 4.2.1.10), and a certificate's names held
//! to them.

use std::net::IpAddr;

use lunarlight_idna::host::{Rules, check, is_host_name};

use super::names::directory;
use super::{AlternativeName, Attribute, Certificate, ChainError, MOST_NAMES, Name, X509Error};
use crate::der::{self, Class, Element, Reader, Tag};

/// The type of an electronic mail address in a subject, which a constraint
/// on mailboxes holds too.
const EMAIL_ADDRESS: &str = "1.2.840.113549.1.9.1";

/// What names an authority lets the certificates below it bear: the
/// subtrees it permits, and those it excludes.
///
/// A name is held to the subtrees of its own kind alone, and a kind an
/// authority says nothing of is not constrained. Where it permits a kind,
/// a name of that kind has to be within one of the subtrees, and where it
/// excludes one, within none of them, permitted or not. The names held are
/// the subject, where it is not empty, each electronic mail address in it,
/// and every alternative name:
///
/// - a name in DNS is within `example.org` where it is that name or has
///   labels before it, and within `.example.org` where it has at least one.
///   A wildcard is excluded where any host it stands for is;
/// - a mailbox is within `ann@example.org` where it is that mailbox, within
///   `example.org` where it is on that host, and within `.example.org`
///   where it is on a host below it;
/// - a URI is within `example.org` where its host is that one, and within
///   `.example.org` where it is below it;
/// - an address is within a network of its own family, a base and a mask;
/// - a name of attributes is within another it starts with, relative name
///   by relative name. Text is compared whatever its string type, the case
///   of ASCII and the count of spaces, as RFC 5280's section 7.1 has names
///   compared; an excluded name whose text is not read here is taken as
///   met, so that a rare string type is no way past it.
///
/// The case of a host's name is no difference, and an empty constraint in
/// DNS, on mailboxes or on URIs holds every name of its kind.
///
/// A constraint on a kind that is not compared here, an X.400 address among
/// them, refuses every name of that kind, as RFC 5280 asks of a reader that
/// does not process one. So does a name of a constrained kind that cannot
/// be compared, such as a host's name ending in a dot: which subtree it is
/// in would be a guess. A common name is no host's name (RFC 9525, section
/// 2), so a constraint in DNS does not hold it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameConstraints {
    permitted: Vec<Subtree>,
    excluded: Vec<Subtree>,
}

/// One subtree of names, by its kind.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Subtree {
    Email(String),
    Dns(String),
    Uri(String),
    Network {
        base: Vec<u8>,
        mask: Vec<u8>,
    },
    Directory(Name),
    /// A kind that is not compared here, by its name.
    Uncompared(&'static str),
}

/// Whether a subtree is one names have to be within, or have to be outside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Permitted,
    Excluded,
}

impl NameConstraints {
    /// The constraints `value` writes: the DER a name constraints extension
    /// holds.
    ///
    /// # Errors
    ///
    /// [`X509Error::UnreadableConstraints`] where it is not a `SEQUENCE` of
    /// permitted subtrees, excluded ones or both, each list of one to
    /// [`MOST_NAMES`]; where a base is not a name of its kind, a network of
    /// a mask with a gap among them; or where a subtree writes a minimum or
    /// a maximum, which RFC 5280 has none write.
    pub fn read(value: &[u8]) -> Result<Self, X509Error> {
        Self::written(value).ok_or(X509Error::UnreadableConstraints)
    }

    fn written(value: &[u8]) -> Option<Self> {
        let mut lists = Reader::new(der::whole(value, Tag::SEQUENCE)?);
        let permitted = lists.optional(Tag::explicit(0));
        let excluded = lists.optional(Tag::explicit(1));
        lists.end()?;
        if permitted.is_none() && excluded.is_none() {
            return None;
        }
        Some(Self {
            permitted: permitted.map_or_else(|| Some(Vec::new()), subtrees)?,
            excluded: excluded.map_or_else(|| Some(Vec::new()), subtrees)?,
        })
    }

    /// Whether a certificate of the subject `subject` and the alternative
    /// names `names` bears only names these let it.
    ///
    /// # Errors
    ///
    /// The first refusal, the subject asked first, then each mail address
    /// in it, then each alternative name in its order:
    /// [`ChainError::UncomparedName`] for a name of a constrained kind that
    /// cannot be compared, and [`ChainError::OutsideConstraints`] for one
    /// outside every permitted subtree or within an excluded one.
    pub fn permits(&self, subject: &Name, names: &[AlternativeName]) -> Result<(), ChainError> {
        if !subject.is_empty() {
            self.holds(&AlternativeName::Directory(subject.clone()))?;
        }
        for attribute in subject.attributes() {
            if attribute.oid() == EMAIL_ADDRESS {
                // One that is no text is no mailbox, as an empty one is.
                let mailbox = attribute.text().unwrap_or_default();
                self.holds(&AlternativeName::Email(mailbox.to_owned()))?;
            }
        }
        names.iter().try_for_each(|name| self.holds(name))
    }

    /// Whether these let a certificate bear `name`.
    fn holds(&self, name: &AlternativeName) -> Result<(), ChainError> {
        let permitted = within(&self.permitted, name, Side::Permitted)?;
        let excluded = within(&self.excluded, name, Side::Excluded)?;
        if permitted == Some(false) || excluded == Some(true) {
            return Err(ChainError::OutsideConstraints);
        }
        Ok(())
    }
}

/// Whether every certificate of `chain`, the key's own first, bears only
/// names the authorities above it, `root` the last of them, may vouch for.
///
/// Each authority's constraints are asked, the lowest first, of every
/// certificate below it, the key's own first. A certificate issued under
/// its own name is passed over unless it is the key's own.
pub(super) fn constrained(chain: &[Certificate], root: &Certificate) -> Result<(), ChainError> {
    let authorities = chain.iter().skip(1).chain([root]);
    for (last, authority) in authorities.enumerate() {
        let constraints = authority
            .name_constraints()
            .map_err(|_| ChainError::UnreadableConstraints)?;
        let Some(constraints) = constraints else {
            continue;
        };
        let below = chain.iter().take(last.saturating_add(1)).enumerate();
        let held = below.filter(|(at, held)| *at == 0 || held.issuer.der != held.subject.der);
        for (_, certificate) in held {
            let names = certificate
                .alternative_names()
                .map_err(|_| ChainError::UncomparedName)?;
            constraints.permits(&certificate.subject, &names)?;
        }
    }
    Ok(())
}

/// Whether `name` is within one of the `subtrees` of its kind, or nothing
/// where none is of its kind.
fn within(
    subtrees: &[Subtree],
    name: &AlternativeName,
    side: Side,
) -> Result<Option<bool>, ChainError> {
    let mut found = None;
    for subtree in subtrees.iter().filter(|held| held.kind() == name.kind()) {
        let met = subtree.met(name, side).ok_or(ChainError::UncomparedName)?;
        found = Some(met || found == Some(true));
    }
    Ok(found)
}

/// The subtrees `written`, the content of a `GeneralSubtrees`, lists: at
/// least one, and at most [`MOST_NAMES`].
fn subtrees(written: &[u8]) -> Option<Vec<Subtree>> {
    let mut list = Reader::new(written);
    let mut read = Vec::new();
    while !list.is_empty() {
        let mut subtree = Reader::new(list.element(Tag::SEQUENCE)?);
        let base = Subtree::of(&subtree.any()?)?;
        // A minimum of zero is the default, which DER leaves out, and RFC
        // 5280 has nobody write another or a maximum.
        subtree.end()?;
        if read.len() == MOST_NAMES {
            return None;
        }
        read.push(base);
    }
    (!read.is_empty()).then_some(read)
}

impl Subtree {
    /// The subtree whose base is the `GeneralName` `base`.
    fn of(base: &Element<'_>) -> Option<Self> {
        let content = base.content();
        let tag = base.tag();
        Some(match (tag.number(), tag.constructed()) {
            _ if tag.class() != Class::Context => return None,
            (0, true) => Self::Uncompared("other"),
            (1, false) => Self::Email(based(content, |text| {
                on_hosts(text) || mailbox(text).is_some()
            })?),
            (2, false) => Self::Dns(based(content, on_hosts)?),
            (3, true) => Self::Uncompared("x400"),
            (4, true) => Self::Directory(directory(content)?),
            (5, true) => Self::Uncompared("edi_party"),
            (6, false) => Self::Uri(based(content, on_hosts)?),
            (7, false) => network(content)?,
            (8, false) => Self::Uncompared("registered"),
            _ => return None,
        })
    }

    /// The kind of name it holds, as [`AlternativeName::kind`] names it.
    const fn kind(&self) -> &'static str {
        match self {
            Self::Email(_) => "email",
            Self::Dns(_) => "dns",
            Self::Uri(_) => "uri",
            Self::Network { .. } => "address",
            Self::Directory(_) => "directory",
            Self::Uncompared(kind) => kind,
        }
    }

    /// Whether `name` is within it, for the side `side` of the constraints,
    /// or nothing where the two are not compared.
    fn met(&self, name: &AlternativeName, side: Side) -> Option<bool> {
        match (self, name) {
            (Self::Dns(base), AlternativeName::Dns(name)) => {
                check(name, Rules::new().wildcard()).ok()?;
                let reached = side == Side::Excluded && reaches(base, name);
                Some(reached || base.is_empty() || below(base, name) || same_host(base, name))
            }
            (Self::Email(base), AlternativeName::Email(name)) => {
                let (local, host) = mailbox(name)?;
                Some(match base.rsplit_once('@') {
                    Some((only, at)) => only == local && same_host(at, host),
                    None => on(base, host),
                })
            }
            (Self::Uri(base), AlternativeName::Uri(uri)) => Some(on(base, host_of(uri)?)),
            (Self::Network { base, mask }, AlternativeName::Address(address)) => {
                let octets = match address {
                    IpAddr::V4(address) => address.octets().to_vec(),
                    IpAddr::V6(address) => address.octets().to_vec(),
                };
                let mut bytes = octets.iter().zip(base).zip(mask);
                let inside = bytes.all(|((octet, base), mask)| octet & mask == base & mask);
                Some(octets.len() == base.len() && inside)
            }
            (Self::Directory(base), AlternativeName::Directory(name)) => {
                Some(starts(base, name, side))
            }
            _ => None,
        }
    }
}

/// The text of a base written in `IA5String`, where it is empty or `held`
/// takes it.
fn based(content: &[u8], held: impl Fn(&str) -> bool) -> Option<String> {
    let text = std::str::from_utf8(content).ok()?;
    (text.is_empty() || held(text)).then(|| text.to_owned())
}

/// Whether `base` is a host's name, after one dot or none.
fn on_hosts(base: &str) -> bool {
    is_host_name(base.strip_prefix('.').unwrap_or(base))
}

/// Whether the host `host` is `base`, is below it where it starts with a
/// dot, or is any host at all where it is empty.
fn on(base: &str, host: &str) -> bool {
    base.is_empty() || same_host(base, host) || (base.starts_with('.') && below(base, host))
}

/// Whether two names of hosts are one: the case of ASCII is no difference.
const fn same_host(one: &str, other: &str) -> bool {
    one.eq_ignore_ascii_case(other)
}

/// Whether `name` has at least one label before `base`, which may start
/// with the dot that ends them.
fn below(base: &str, name: &str) -> bool {
    let base = base.strip_prefix('.').unwrap_or(base);
    name.match_indices('.').any(|(at, _)| {
        let after = name.get(at..).and_then(|rest| rest.strip_prefix('.'));
        after.is_some_and(|after| same_host(base, after))
    })
}

/// Whether the wildcard `name` stands for a host that is `base`: `*` is one
/// label, so for the one name of as many labels.
fn reaches(base: &str, name: &str) -> bool {
    match (name.strip_prefix("*."), base.split_once('.')) {
        (Some(rest), Some((_, parent))) => same_host(rest, parent),
        _ => false,
    }
}

/// The local part and the host of the mailbox `text`, where it is written
/// without quotes or comments: one that has them is another spelling of a
/// mailbox, which would be compared as a different one.
fn mailbox(text: &str) -> Option<(&str, &str)> {
    let (local, host) = text.rsplit_once('@')?;
    let plain = |byte: u8| byte.is_ascii_graphic() && !b"\"\\@()<>[],;:".contains(&byte);
    (!local.is_empty() && local.bytes().all(plain) && is_host_name(host)).then_some((local, host))
}

/// The host of the URI `uri`, where it has an authority whose host is a
/// name: RFC 5280 has a constrained URI of any other refused. An authority
/// two readers may take two hosts from, with a backslash or a second `@`,
/// has none.
fn host_of(uri: &str) -> Option<&str> {
    let (scheme, rest) = uri.split_once("://")?;
    let named = |byte: u8| byte.is_ascii_alphanumeric() || b"+-.".contains(&byte);
    if scheme.is_empty() || !scheme.bytes().all(named) {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next()?;
    let (user, place) = authority.rsplit_once('@').unwrap_or(("", authority));
    if user.contains(['@', '\\']) {
        return None;
    }
    let host = match place.split_once(':') {
        Some((host, port)) if port.bytes().all(|byte| byte.is_ascii_digit()) => host,
        _ => place,
    };
    is_host_name(host).then_some(host)
}

/// The network `octets` writes, an address and then a mask as long, whose
/// bits are ones and then zeros.
fn network(octets: &[u8]) -> Option<Subtree> {
    let length = match octets.len() {
        8 => 4,
        32 => 16,
        _ => return None,
    };
    let (base, mask) = octets.split_at_checked(length)?;
    let mut rest = mask.iter().skip_while(|byte| **byte == 0xff);
    let edge = rest.next().copied().unwrap_or_default();
    let whole = edge.count_ones() == edge.leading_ones() && rest.all(|byte| *byte == 0);
    whole.then(|| Subtree::Network {
        base: base.to_vec(),
        mask: mask.to_vec(),
    })
}

/// Whether the name `name` starts with the relative names of `base`.
fn starts(base: &Name, name: &Name, side: Side) -> bool {
    let (base, name) = (base.relative(), name.relative());
    base.len() <= name.len()
        && base
            .iter()
            .zip(&name)
            .all(|(one, other)| alike(one, other, side) && alike(other, one, side))
}

/// Whether each attribute of `one` is among those of `other`: a relative
/// name is a set, in which two attributes differing in case alone may stand
/// in either order.
fn alike(one: &[Attribute], other: &[Attribute], side: Side) -> bool {
    let matched = |attribute: &Attribute| other.iter().any(|held| equal(attribute, held, side));
    one.iter().all(matched)
}

/// Whether two attributes are of one type and value. Where the text of
/// either is not read, and they are not the same bytes, an excluded one is
/// taken as met and a permitted one as not.
fn equal(one: &Attribute, other: &Attribute, side: Side) -> bool {
    let same = match (one.text(), other.text()) {
        (Some(one), Some(other)) => words(one) == words(other),
        _ => side == Side::Excluded || (one.tag, &one.value) == (other.tag, &other.value),
    };
    one.oid == other.oid && same
}

/// The words of `text` in lower case, as names are compared by: ASCII's
/// spaces before, after and between them count for one.
fn words(text: &str) -> String {
    let words: Vec<&str> = text.split_ascii_whitespace().collect();
    words.join(" ").to_ascii_lowercase()
}
