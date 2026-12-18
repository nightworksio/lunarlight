//! An address, `local@domain`, and a mailbox, an address with the name it
//! is shown by, read from what a person or a configuration writes.

use std::fmt;

use crate::error::{Error, Kind};

/// The most bytes of a local part (RFC 5321 §4.5.3.1.1).
pub const MOST_LOCAL: usize = 64;
/// The most bytes of a domain's label (RFC 1035 §2.3.4).
pub const MOST_LABEL: usize = 63;
/// The most bytes of a domain (RFC 5321 §4.5.3.1.2).
pub const MOST_DOMAIN: usize = 255;
/// The most bytes of an address: a path of at most 256 bytes less its angle
/// brackets (RFC 5321 §4.5.3.1.3).
pub const MOST_ADDRESS: usize = 254;
/// The most bytes of a display name.
pub const MOST_NAME: usize = 256;

/// The printable ASCII an atom holds besides letters and digits
/// (RFC 5322 §3.2.3, `atext`).
pub(crate) const ATEXT: &str = "!#$%&'*+-/=?^_`{|}~";

/// Which characters a local part may hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Characters {
    /// `atext` alone.
    Ascii,
    /// `atext` and any character beyond ASCII but those that hide or
    /// reorder text (RFC 6532 §3.2).
    Utf8,
}

/// An address, `local@domain`, as it is written in a header and in an
/// envelope: a dot-atom local part (RFC 5322 §3.4.1), never the quoted form
/// RFC 5321 §4.1.2 says to avoid, and an ASCII domain of host-name labels.
///
/// It holds no space, control character, comma, quote or angle bracket, so
/// it can be written whole wherever an address stands, and no text read as
/// one can add a field or a recipient.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Address {
    local: String,
    domain: String,
}

impl Address {
    /// The address `text` writes, in ASCII alone.
    ///
    /// # Errors
    ///
    /// Why `text` is not such an address: [`Kind::Empty`],
    /// [`Kind::TooLong`], [`Kind::Unaddressed`], [`Kind::BadLocal`] or
    /// [`Kind::BadDomain`]. No error repeats the text.
    pub fn parse(text: &str) -> Result<Self, Error> {
        Self::parse_as(text, Characters::Ascii)
    }

    /// The address `text` writes, as one is written with SMTPUTF8
    /// (RFC 6531): its local part may hold characters beyond ASCII, none of
    /// them a control, a space or one that hides or reorders text; its
    /// domain is ASCII still, an international one in its `xn--` form.
    ///
    /// # Errors
    ///
    /// As [`Self::parse`].
    pub fn parse_utf8(text: &str) -> Result<Self, Error> {
        Self::parse_as(text, Characters::Utf8)
    }

    pub(crate) fn parse_as(text: &str, characters: Characters) -> Result<Self, Error> {
        if text.is_empty() {
            return Err(Error::new(Kind::Empty));
        }
        if text.len() > MOST_ADDRESS {
            return Err(Error::new(Kind::TooLong));
        }
        let (local, domain) = text.rsplit_once('@').ok_or(Error::new(Kind::Unaddressed))?;
        if !dot_atom(local, characters) || local.len() > MOST_LOCAL {
            return Err(Error::new(Kind::BadLocal));
        }
        if !is_host_name(domain) {
            return Err(Error::new(Kind::BadDomain));
        }
        Ok(Self {
            local: local.to_owned(),
            domain: domain.to_owned(),
        })
    }

    /// The part before the `@`.
    #[must_use]
    pub fn local(&self) -> &str {
        &self.local
    }

    /// The part after the `@`.
    #[must_use]
    pub fn domain(&self) -> &str {
        &self.domain
    }

    /// Whether it is ASCII alone, as every address is without SMTPUTF8.
    #[must_use]
    pub fn is_ascii(&self) -> bool {
        self.local.is_ascii()
    }

    /// Whether `other` names the same mailbox: the local part as written,
    /// the domain in any case (RFC 5321 §2.4).
    #[must_use]
    pub fn same(&self, other: &Self) -> bool {
        self.local == other.local && self.domain.eq_ignore_ascii_case(&other.domain)
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}@{}", self.local, self.domain)
    }
}

/// Whether `text` is a dot-atom: runs of `atext`, and where `characters`
/// says so of characters beyond ASCII, joined by single dots (RFC 5322
/// §3.2.3, RFC 6532 §3.2).
pub(crate) fn dot_atom(text: &str, characters: Characters) -> bool {
    text.split('.').all(|run| {
        !run.is_empty()
            && run.chars().all(|character| {
                character.is_ascii_alphanumeric()
                    || ATEXT.contains(character)
                    || (characters == Characters::Utf8 && beyond_ascii(character))
            })
    })
}

/// Whether `character` is beyond ASCII and written in a local part: no
/// control, space, or format character that hides or reorders text, so an
/// address reads as what it is.
fn beyond_ascii(character: char) -> bool {
    !character.is_ascii()
        && !character.is_control()
        && !character.is_whitespace()
        && !hides(character)
}

/// Whether `character` is a format character that hides or reorders text,
/// so that what is written reads as something it is not, such as a right-
/// to-left override that shows `gpj.exe` as `exe.jpg`.
pub(crate) const fn hides(character: char) -> bool {
    matches!(
        character,
        '\u{00ad}'
                | '\u{061c}'
                | '\u{180e}'
                | '\u{200b}'..='\u{200f}'
                | '\u{202a}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}'
                | '\u{feff}'
                | '\u{fff9}'..='\u{fffb}'
            | '\u{e0000}'..='\u{e007f}'
    )
}

/// Whether `text` is a host name, as an SMTP server, a domain an address
/// is at, the domain of a message id and the name a client greets with are
/// written: labels of ASCII letters, digits and hyphens, each of at most
/// [`MOST_LABEL`] bytes and none starting or ending with a hyphen, joined
/// by single dots, at most [`MOST_DOMAIN`] bytes in all (RFC 1123 §2.1,
/// RFC 5321 §4.1.2 `Domain`, §4.5.3.1.2).
///
/// It reads the name as a configuration writes it and DNS looks it up, and
/// nothing else:
///
/// - no trailing dot, which names the root and no host a message goes to;
/// - no `_`, which a service's record name holds and no host's;
/// - no character beyond ASCII: an international domain is written in its
///   `xn--` form (RFC 5890), which this reads as any other label;
/// - no address literal, `[192.0.2.1]` or `[IPv6:…]`, which RFC 5321
///   §4.1.3 writes where a domain stands but which names no host by name.
///
/// A dotted IPv4 address is labels of digits, so it reads as one; an IPv6
/// address, holding colons, does not. A letter may be of either case,
/// which names no other host: `Example.org` is `example.org` (RFC 5321
/// §2.4).
///
/// ```
/// use lunarlight_mail::is_host_name;
///
/// assert!(is_host_name("smtp.example.org"));
/// assert!(is_host_name("xn--bcher-kva.example"));
/// assert!(!is_host_name("smtp.example.org:587"));
/// assert!(!is_host_name("[192.0.2.1]"));
/// ```
#[must_use]
pub fn is_host_name(text: &str) -> bool {
    text.len() <= MOST_DOMAIN
        && text.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= MOST_LABEL
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
}

/// A mailbox: an address and the display name it is shown by, if any.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Mailbox {
    name: Option<String>,
    address: Address,
}

impl Mailbox {
    /// `address` shown as `name`, where `name` is one that is written; a
    /// name of whitespace alone, or none, shows none.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `name` is longer than [`MOST_NAME`] bytes or
    /// holds a character that would end a line, close a quoted string or
    /// stand for an address.
    pub fn new(name: Option<&str>, address: Address) -> Result<Self, Error> {
        let name = match name.map(str::trim) {
            Some(name) if !name.is_empty() => {
                if !shown(name) {
                    return Err(Error::new(Kind::BadName));
                }
                Some(name.to_owned())
            }
            _ => None,
        };
        Ok(Self { name, address })
    }

    /// The mailbox `text` writes, `local@domain` or `Name <local@domain>`,
    /// the name in double quotes or not, its address in ASCII alone.
    ///
    /// It reads one mailbox and no list, group or comment: a comma, a
    /// second address or text after the angle brackets is refused, so no
    /// text read as one mailbox names two.
    ///
    /// # Errors
    ///
    /// Why `text` is not such a mailbox: [`Kind::Control`],
    /// [`Kind::Empty`], [`Kind::Unaddressed`], [`Kind::BadName`], or why
    /// its address is none, as [`Address::parse`] says.
    pub fn parse(text: &str) -> Result<Self, Error> {
        Self::parse_as(text, Characters::Ascii)
    }

    /// The mailbox `text` writes, as [`Self::parse`] reads one, its address
    /// read as [`Address::parse_utf8`] reads one.
    ///
    /// # Errors
    ///
    /// As [`Self::parse`].
    pub fn parse_utf8(text: &str) -> Result<Self, Error> {
        Self::parse_as(text, Characters::Utf8)
    }

    fn parse_as(text: &str, characters: Characters) -> Result<Self, Error> {
        if text.contains(char::is_control) {
            return Err(Error::new(Kind::Control));
        }
        let text = text.trim();
        if text.is_empty() {
            return Err(Error::new(Kind::Empty));
        }
        let Some(angled) = text.strip_suffix('>') else {
            if text.contains(['<', '>']) || text.contains(char::is_whitespace) {
                return Err(Error::new(Kind::Unaddressed));
            }
            return Self::new(None, Address::parse_as(text, characters)?);
        };
        let (name, address) = angled
            .rsplit_once('<')
            .ok_or(Error::new(Kind::Unaddressed))?;
        let name = name.trim();
        let name = name
            .strip_prefix('"')
            .and_then(|name| name.strip_suffix('"'))
            .unwrap_or(name);
        Self::new(Some(name), Address::parse_as(address, characters)?)
    }

    /// The display name, where it has one.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// The address.
    #[must_use]
    pub fn address(&self) -> &Address {
        &self.address
    }

    /// The mailbox as a person writes it, which [`Self::parse`] reads
    /// back: `Name <local@domain>`, or its address alone. A header writes
    /// it otherwise, quoted or encoded as its name needs.
    #[must_use]
    pub fn written(&self) -> String {
        match &self.name {
            Some(name) => format!("{name} <{}>", self.address),
            None => self.address.to_string(),
        }
    }
}

/// Whether `name` is written as a display name: at most [`MOST_NAME`]
/// bytes, and no character that would end a line, close a quoted string or
/// stand for an address.
fn shown(name: &str) -> bool {
    name.len() <= MOST_NAME
        && !name.chars().any(|character| {
            character.is_control()
                || matches!(character, '\u{2028}' | '\u{2029}' | '"' | '\\' | '<' | '>')
        })
}

#[cfg(test)]
mod tests;
