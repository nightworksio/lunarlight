//! Host names as DNS writes them: checked once, kept as written, and
//! compared without regard to case; and the names that lead nowhere on the
//! internet.
//!
//! A special-use name is one that no resolver on the internet answers for
//! anyone: `localhost`, a name of the local network such as one under
//! `local` or `home.arpa`, one set aside for tests and examples such as
//! `example` and `test`, `onion`. [`special_use`] answers whether a name is
//! one by IANA's registry of special-use domain names (RFC 6761) and by
//! `internal`, which ICANN set aside in 2024 for names a network gives
//! itself. [`customary`] answers for `lan` and `localdomain`, which home
//! routers and operating systems answer for their own network but no
//! registry sets aside, so a caller asks for them by name. The lists are
//! read from `data/special-use.txt`, which `data/regenerate.py` writes from
//! IANA's registry with its date: the registry grows as RFCs set names
//! aside, and a newer one is taken by running the script again.

use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::str::FromStr;

/// The most bytes of a name, its root's dot left out. A name is at most 255
/// bytes on the wire (RFC 1035, section 2.3.4), and the wire spends one
/// byte on each label's length and one on the root, so the dotted text of
/// the longest name is two bytes shorter.
pub const MOST_BYTES: usize = 253;

/// The most bytes of one label (RFC 1035, section 2.3.4): its length is
/// written on the wire in six bits.
pub const MOST_LABEL_BYTES: usize = 63;

/// What parts the labels of a name, and what one more at its end stands for
/// the root.
const DOT: u8 = b'.';

/// What a label may hold but not begin or end with.
const HYPHEN: u8 = b'-';

/// The special-use names, a set to a line: its name, then its names.
const SPECIAL_USE: &str = include_str!("../data/special-use.txt");

/// The sets of [`SPECIAL_USE`] that [`special_use`] reads: IANA's registry,
/// and the names ICANN set aside for a network's own.
const SPECIAL: [&str; 2] = ["registry", "private"];

/// The set of [`SPECIAL_USE`] that [`customary`] reads.
const CUSTOMARY: [&str; 1] = ["customary"];

/// A host name, such as `api.example`: labels of ASCII letters, digits and
/// hyphens, parted by dots.
///
/// It is the grammar of RFC 952 as RFC 1123 (section 2.1) relaxes it. Each
/// label is 1 to [`MOST_LABEL_BYTES`] bytes of letters, digits and hyphens,
/// and neither begins nor ends with a hyphen; the name is at most
/// [`MOST_BYTES`]. One label is a name, as `localhost` is: how many labels a
/// name must have is the caller's rule, not the grammar's.
///
/// The last label is not a number: all digits, or `0x` and hexadecimal
/// digits. RFC 1123 has a name never look like a dotted address so that the
/// two cannot be confused, and a URL parser (the WHATWG URL Standard) reads
/// any host whose last label is a number as an IPv4 address, so `10.1` and
/// `api.0x7f` are refused here rather than read as a name and reached as an
/// address. Every name this accepts is read by a URL parser as the same
/// name, in lower case.
///
/// A name in another script is written in its ASCII form, its IDNA A-labels
/// (`xn--bcher-kva.example`). Those are letters, digits and hyphens like any
/// other label and are taken as written: nothing is mapped, decoded or
/// normalised, so what is checked is exactly what a resolver is asked for.
/// Turning `bücher.example` into its A-labels is a mapping with tables of
/// its own (UTS 46), and is the caller's to do before a name is read here.
///
/// One dot after the last label is the root, as in `api.example.`, the
/// spelling that says the name is whole and no search domain is added to
/// it. It is accepted, kept as written and answered by
/// [`is_rooted`](Self::is_rooted), and it does not count towards the
/// length. It is no part of comparing: `api.example.` and `api.example`
/// name the same host. A second dot is an empty label.
///
/// The name is kept as written. Case is folded only to compare: `API.example`
/// equals `api.example`, sorts beside it and hashes the same, and prints as
/// `API.example`. [`folded`](Self::folded) is the form it is compared in.
#[derive(Clone)]
pub struct HostName {
    written: String,
}

impl HostName {
    /// `text`, where it is a host name.
    ///
    /// # Errors
    ///
    /// Where `text` is not a host name, as [`HostNameError`] says: the kind
    /// of the first fault from the left, and the byte it is at. A text
    /// longer than any name is refused by its length before it is read.
    pub fn new(text: &str) -> Result<Self, HostNameError> {
        check(text)?;
        Ok(Self {
            written: text.to_owned(),
        })
    }

    /// The name as it was written, with its root's dot where it has one.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.written
    }

    /// Whether the name is written with the dot of the root after its last
    /// label, as `api.example.` is.
    #[must_use]
    pub fn is_rooted(&self) -> bool {
        self.written.as_bytes().last() == Some(&DOT)
    }

    /// The name's labels as written, from the first to the last, the root
    /// left out.
    pub fn labels(&self) -> impl Iterator<Item = &str> {
        self.unrooted().split('.')
    }

    /// The form the name is compared in: in lower case, without the root's
    /// dot. Two names are equal where their folded forms are.
    #[must_use]
    pub fn folded(&self) -> String {
        self.unrooted().to_ascii_lowercase()
    }

    /// The special-use name this name is or is under, as [`special_use`]
    /// answers it: `example` for `api.example`.
    #[must_use]
    pub fn special_use(&self) -> Option<&'static str> {
        special_use(&self.written)
    }

    /// The customary name of a local network this name is or is under, as
    /// [`customary`] answers it: `lan` for `printer.lan`.
    #[must_use]
    pub fn customary(&self) -> Option<&'static str> {
        customary(&self.written)
    }

    /// The name without its root's dot.
    fn unrooted(&self) -> &str {
        unrooted(&self.written)
    }

    /// The bytes of the folded form, one at a time, without a copy of it.
    fn folding(&self) -> impl Iterator<Item = u8> + '_ {
        self.unrooted()
            .bytes()
            .map(|byte| byte.to_ascii_lowercase())
    }
}

/// `text` without the one dot after its last label that stands for the root.
///
/// `example.com.` and `example.com` name one host, and a list of hosts
/// writes the second: a check that compares a host with one reads it
/// without its root first, or a trailing dot steps around the list.
#[must_use]
pub fn unrooted(text: &str) -> &str {
    text.strip_suffix('.').unwrap_or(text)
}

/// The special-use name `name` is or is under, by IANA's registry of
/// special-use domain names and `internal`, or nothing where it is neither.
///
/// `name` is any text a host is written as: labels parted by dots, with
/// any dots after them left out, compared without regard to ASCII case. A
/// name has one dot of the root at most, but a resolver asked for
/// `localhost..` may read it as `localhost`, so a check misses no name for
/// the dots after it. A name is under a listed one where it ends in a dot
/// and that name, so `api.example` is under `example` and `myexample` is
/// not. The listed name is answered in lower case and without its root,
/// the longest where two would answer. A host a URL holds may be no host
/// name, such as one with an underscore, and is answered all the same, so
/// that a check before a request is sent misses no host for being written
/// oddly.
#[must_use]
pub fn special_use(name: &str) -> Option<&'static str> {
    listed(name, &SPECIAL)
}

/// The customary name of a local network `name` is or is under, `lan` or
/// `localdomain`, read as [`special_use`] reads a name, or nothing where it
/// is neither.
///
/// No registry sets these aside and no top-level domain has taken them,
/// yet a home router answers for `lan` and many systems name themselves
/// under `localdomain`, so a name under one reaches the caller's own
/// network. They are a set of their own because only a caller can say
/// whether its own network is somewhere a name may lead.
#[must_use]
pub fn customary(name: &str) -> Option<&'static str> {
    listed(name, &CUSTOMARY)
}

/// The longest name of the sets `sets` of [`SPECIAL_USE`] that `name` is or
/// is under.
fn listed(name: &str, sets: &[&str]) -> Option<&'static str> {
    let name = name.trim_end_matches('.').as_bytes();
    SPECIAL_USE
        .lines()
        .filter_map(|line| line.split_once(' '))
        .filter(|(set, _)| sets.contains(set))
        .flat_map(|(_, names)| names.split(' '))
        .filter(|listed| under(name, listed.as_bytes()))
        .max_by_key(|listed| listed.len())
}

/// Whether `name` is `listed` or a name under it, without regard to ASCII
/// case.
fn under(name: &[u8], listed: &[u8]) -> bool {
    let Some(start) = name.len().checked_sub(listed.len()) else {
        return false;
    };
    let ends = name
        .get(start..)
        .is_some_and(|end| end.eq_ignore_ascii_case(listed));
    let parted = match start.checked_sub(1) {
        None => true,
        Some(dot) => name.get(dot) == Some(&DOT),
    };
    ends && parted
}

/// Nothing where `text` is a host name; otherwise its first fault.
fn check(text: &str) -> Result<(), HostNameError> {
    let name = unrooted(text);
    if name.len() > MOST_BYTES {
        return Err(HostNameError::new(Fault::TooLong, MOST_BYTES));
    }
    if name.is_empty() {
        return Err(HostNameError::new(Fault::Empty, 0));
    }
    let mut start: usize = 0;
    for label in name.split('.') {
        label_fault(label).map_err(|(fault, within)| {
            // Neither sum passes `MOST_BYTES`: `start` and `within` are each
            // inside a name already held to that bound.
            HostNameError::new(fault, start.saturating_add(within))
        })?;
        // The dot after the label is one byte past it, and still inside the
        // name or just past its end.
        start = start.saturating_add(label.len()).saturating_add(1);
    }
    let last = name.rsplit_once('.').map_or(name, |(_, last)| last);
    if numeric(last) {
        let at = name.len().saturating_sub(last.len());
        return Err(HostNameError::new(Fault::Numeric, at));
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
pub(crate) fn numeric(label: &str) -> bool {
    let hexadecimal = label
        .strip_prefix("0x")
        .or_else(|| label.strip_prefix("0X"));
    match hexadecimal {
        Some(digits) => digits.bytes().all(|byte| byte.is_ascii_hexdigit()),
        None => label.bytes().all(|byte| byte.is_ascii_digit()),
    }
}

impl FromStr for HostName {
    type Err = HostNameError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::new(text)
    }
}

impl AsRef<str> for HostName {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

/// The name as it was written. A host name is no secret: it is what a
/// resolver is asked for in the open.
impl fmt::Display for HostName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.written)
    }
}

impl fmt::Debug for HostName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("HostName").field(&self.written).finish()
    }
}

impl PartialEq for HostName {
    fn eq(&self, other: &Self) -> bool {
        self.unrooted().eq_ignore_ascii_case(other.unrooted())
    }
}

impl Eq for HostName {}

impl PartialOrd for HostName {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Names sort by their folded forms, byte by byte, so that the order agrees
/// with equality.
impl Ord for HostName {
    fn cmp(&self, other: &Self) -> Ordering {
        self.folding().cmp(other.folding())
    }
}

/// A name hashes as its folded form does, so that equal names hash alike.
impl Hash for HostName {
    fn hash<H: Hasher>(&self, state: &mut H) {
        for byte in self.folding() {
            state.write_u8(byte);
        }
        // The end is marked, as a `str` marks it, so that a name is never
        // hashed as the start of a longer one.
        state.write_u8(0xff);
    }
}

/// What is wrong with a text that is not a host name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Fault {
    /// It is empty, or only the root's dot.
    Empty,
    /// It is longer than [`MOST_BYTES`], the root's dot left out.
    TooLong,
    /// A label is empty: the name begins with a dot, or has two together,
    /// or two at its end.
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

/// Why a text is not a host name, and where.
///
/// It holds the place and never the text: a text that is not a host name may
/// be a whole URL, and a URL may carry a credential.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HostNameError {
    fault: Fault,
    at: usize,
}

impl HostNameError {
    /// The error of `fault` at the byte `at`.
    const fn new(fault: Fault, at: usize) -> Self {
        Self { fault, at }
    }

    /// What is wrong, one of the faults [`Fault`] names.
    #[must_use]
    pub const fn reason(&self) -> Fault {
        self.fault
    }

    /// The fault's kind, in `snake_case`, as [`Fault::kind`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.fault.kind()
    }

    /// The byte of the text the fault is at, the first being 0: the byte
    /// that is not allowed, the first byte of the empty or numeric label or
    /// of the hyphen at its edge, or the first byte past a bound. A text
    /// that is empty is at 0.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.at
    }
}

impl fmt::Display for HostNameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}, at byte {}", self.fault, self.at)
    }
}

impl std::error::Error for HostNameError {}

#[cfg(test)]
mod tests;
