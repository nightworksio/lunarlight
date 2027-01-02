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

// The grammar a name is held to is `lunarlight-idna`'s, read once for every
// component: its bounds and the faults it names.
use lunarlight_idna::host::{Fault, Rules, check};
use lunarlight_said::Message;

/// What parts the labels of a name, and what one more at its end stands for
/// the root.
const DOT: u8 = b'.';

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
/// It is the grammar of RFC 952 as RFC 1123 (section 2.1) relaxes it, as
/// `lunarlight_idna`'s host check reads it with the root's dot taken. Each
/// label is 1 to
/// [`MOST_LABEL_BYTES`](lunarlight_idna::host::MOST_LABEL_BYTES) bytes of
/// letters, digits and hyphens, and neither begins nor ends with a hyphen;
/// the name is at most [`MOST_BYTES`](lunarlight_idna::host::MOST_BYTES).
/// One label is a name, as `localhost` is: how many labels a name must have
/// is the caller's rule, not the grammar's.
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
        checked(text)?;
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

/// Nothing where `text` is a host name, its root's dot taken; otherwise
/// its first fault.
fn checked(text: &str) -> Result<(), HostNameError> {
    check(text, Rules::new().rooted()).map_err(|(fault, at)| HostNameError::new(fault, at))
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

impl HostNameError {
    fn message(&self) -> Message<'_> {
        lunarlight_said::joined::at_byte(&self.fault, self.at)
    }
}

lunarlight_said::says!(HostNameError);

impl std::error::Error for HostNameError {}

#[cfg(test)]
mod tests;
