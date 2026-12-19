//! A host name as DNS writes it in ASCII: the grammar of RFC 952 as
//! RFC 1123 (section 2.1) relaxes it, read once for every component that
//! takes a host's name, with what a caller of its own may add to it.
//!
//! A name in another script reaches DNS as its A-labels, `xn--` and
//! Punycode, which are letters, digits and hyphens like any other label:
//! they are taken as written here, and nothing is mapped, decoded or
//! normalised, so what is checked is exactly what a resolver is asked for.
//! [`to_ascii`](crate::to_ascii) writes a name a person typed in that form
//! first.

use std::fmt;

/// The most bytes of a name, its root's dot left out. A name is at most 255
/// bytes on the wire (RFC 1035, section 2.3.4), and the wire spends one
/// byte on each label's length and one on the root, so the dotted text of
/// the longest name is two bytes shorter.
pub const MOST_BYTES: usize = 253;

/// The most bytes of one label (RFC 1035, section 2.3.4): its length is
/// written on the wire in six bits.
pub const MOST_LABEL_BYTES: usize = 63;

/// What a label may hold but not begin or end with.
const HYPHEN: u8 = b'-';

/// The first label of a name that stands for any one label, where
/// [`Rules::wildcard`] takes it.
const WILDCARD: &str = "*";

/// What a name may hold beside the grammar every name is held to.
///
/// [`Rules::new`] takes the grammar alone. Each rule a caller adds is one
/// its own standard writes: the dot of the root, which a resolver reads,
/// and a wildcard, which a certificate is made out to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Rules {
    rooted: bool,
    wildcard: bool,
}

impl Rules {
    /// The grammar alone: no dot after the last label, and no wildcard.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            rooted: false,
            wildcard: false,
        }
    }

    /// The same, taking one dot after the last label, the root, as in
    /// `api.example.`: the spelling that says the name is whole and no
    /// search domain is added to it. It does not count towards the length.
    #[must_use]
    pub const fn rooted(mut self) -> Self {
        self.rooted = true;
        self
    }

    /// The same, taking `*` as the first label where at least one label
    /// follows it, as a certificate names every host of one label under a
    /// name (RFC 6125, section 6.4.3). It counts towards the length.
    #[must_use]
    pub const fn wildcard(mut self) -> Self {
        self.wildcard = true;
        self
    }
}

/// Whether `text` is a host name by the grammar alone, [`Rules::new`]: no
/// dot of the root, and no wildcard.
///
/// ```
/// use lunarlight_idna::host::is_host_name;
///
/// assert!(is_host_name("smtp.example.org"));
/// assert!(!is_host_name("smtp.example.org."));
/// assert!(!is_host_name("192.0.2.1"));
/// ```
#[must_use]
pub fn is_host_name(text: &str) -> bool {
    check(text, Rules::new()).is_ok()
}

/// Nothing where `text` is a host name by the grammar and `rules`;
/// otherwise its first fault from the left and the byte it is at.
///
/// Each label is 1 to [`MOST_LABEL_BYTES`] bytes of ASCII letters, digits
/// and hyphens, and neither begins nor ends with a hyphen; the name is at
/// most [`MOST_BYTES`]. One label is a name, as `localhost` is: how many
/// labels a name must have is the caller's rule, not the grammar's.
///
/// The last label is not a number ([`is_number`]). RFC 1123 has a name
/// never look like a dotted address so that the two cannot be confused,
/// and a URL parser (the WHATWG URL Standard) reads any host whose last
/// label is a number as an IPv4 address, so `10.1` and `api.0x7f` are
/// refused here rather than read as a name and reached as an address. An
/// address is written as one, apart from a name.
///
/// # Errors
///
/// The [`Fault`] and the byte it is at, as [`Fault`] says where each is.
/// A text longer than any name is refused by its length before it is read,
/// at [`MOST_BYTES`].
pub fn check(text: &str, rules: Rules) -> Result<(), (Fault, usize)> {
    let name = if rules.rooted {
        text.strip_suffix('.').unwrap_or(text)
    } else {
        text
    };
    if name.len() > MOST_BYTES {
        return Err((Fault::TooLong, MOST_BYTES));
    }
    if name.is_empty() {
        return Err((Fault::Empty, 0));
    }
    let mut start: usize = 0;
    for (place, label) in name.split('.').enumerate() {
        let wild = rules.wildcard && place == 0 && label == WILDCARD && label.len() < name.len();
        if !wild {
            label_fault(label).map_err(|(fault, within)| {
                // Neither sum passes `MOST_BYTES`: `start` and `within` are
                // each inside a name already held to that bound.
                (fault, start.saturating_add(within))
            })?;
        }
        // The dot after the label is one byte past it, and still inside the
        // name or just past its end.
        start = start.saturating_add(label.len()).saturating_add(1);
    }
    let last = name.rsplit_once('.').map_or(name, |(_, last)| last);
    if is_number(last) {
        return Err((Fault::Numeric, name.len().saturating_sub(last.len())));
    }
    Ok(())
}

/// Nothing where `label` is a label of a host name; otherwise its first
/// fault and the byte of the label it is at.
fn label_fault(label: &str) -> Result<(), (Fault, usize)> {
    let bytes = label.as_bytes();
    if bytes.is_empty() {
        return Err((Fault::EmptyLabel, 0));
    }
    if bytes.first() == Some(&HYPHEN) {
        return Err((Fault::Hyphen, 0));
    }
    for (at, byte) in bytes.iter().enumerate() {
        if at == MOST_LABEL_BYTES {
            return Err((Fault::LabelTooLong, at));
        }
        if !(byte.is_ascii_alphanumeric() || *byte == HYPHEN) {
            return Err((Fault::Character, at));
        }
    }
    if bytes.last() == Some(&HYPHEN) {
        return Err((Fault::Hyphen, bytes.len().saturating_sub(1)));
    }
    Ok(())
}

/// Whether `label` is a number as a URL parser reads the last label of a
/// host: all decimal digits, or `0x` (in either case) and hexadecimal
/// digits, none at all included.
#[must_use]
pub fn is_number(label: &str) -> bool {
    let hexadecimal = label
        .strip_prefix("0x")
        .or_else(|| label.strip_prefix("0X"));
    match hexadecimal {
        Some(digits) => digits.bytes().all(|byte| byte.is_ascii_hexdigit()),
        None => label.bytes().all(|byte| byte.is_ascii_digit()),
    }
}

/// What is wrong with a text that is not a host name.
///
/// The set is open, as every component's kinds are: a rule a caller's
/// standard adds to [`Rules`] may bring a fault of its own, so a caller
/// that says each fault in its own terms keeps an arm for one it does not
/// name, or says it by its [`kind`](Self::kind).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Fault {
    /// It is empty, or only the root's dot.
    Empty,
    /// It is longer than [`MOST_BYTES`], the root's dot left out.
    TooLong,
    /// A label is empty: the name begins with a dot, or has two together,
    /// or ends in one its rules do not read as the root.
    EmptyLabel,
    /// A label is longer than [`MOST_LABEL_BYTES`].
    LabelTooLong,
    /// A label holds a byte that is not an ASCII letter, digit or hyphen.
    Character,
    /// A label begins or ends with a hyphen.
    Hyphen,
    /// The last label is a number, which a URL reads as an address.
    Numeric,
}

impl Fault {
    /// The fault's kind, in `snake_case`: what a caller matches on, whatever
    /// the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::TooLong => "too_long",
            Self::EmptyLabel => "empty_label",
            Self::LabelTooLong => "label_too_long",
            Self::Character => "character",
            Self::Hyphen => "hyphen",
            Self::Numeric => "numeric",
        }
    }

    /// What the fault is, as a sentence's end.
    const fn said(self) -> &'static str {
        match self {
            Self::Empty => "is empty",
            Self::TooLong => "is longer than a name is",
            Self::EmptyLabel => "has an empty label",
            Self::LabelTooLong => "has a label longer than a label is",
            Self::Character => "holds a character other than a letter, digit, hyphen or dot",
            Self::Hyphen => "has a label that begins or ends with a hyphen",
            Self::Numeric => "ends in a number, which is read as an address",
        }
    }
}

/// What is wrong, as a sentence without its full stop and without the byte
/// it is at: for a caller that says where in its own terms, such as which
/// byte of a longer text the name began at.
impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the host name {}", self.said())
    }
}

#[cfg(test)]
mod tests;
