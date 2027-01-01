//! A domain name as UTS #46 (Unicode IDNA Compatibility Processing,
//! revision 35, at Unicode 17.0.0) reads it: mapped, normalised, each label
//! checked, and written in ASCII or in Unicode.
//!
//! The mapping folds case and width and drops what is invisible, so that a
//! name a person types reaches the name that was registered. The checks are
//! the options UTS #46 names, each a field of [`Options`], since a browser
//! reading a URL and a registry taking a name ask different ones of it.

use lunarlight_said::Message;
use lunarlight_unicode::idna::Tables;
use lunarlight_unicode::uts46::{Mapping, Status};

use crate::host::{MOST_BYTES, MOST_LABEL_BYTES};
use crate::label::{ACE, bidi_rule, hyphens_third_and_fourth, is_bidi, joiners};
use crate::messages;
use crate::normal::nfc;
use crate::punycode;

/// The most characters a label may hold once it is mapped. Punycode puts
/// each character in its place among those before it, and the rule of a
/// non-joiner reads the label each side of it, so either takes time that
/// grows with the square of the label's length: a label of more is refused
/// before it is read. DNS takes 63 bytes, and a label any reader meets is
/// far below this.
pub const MOST_LABEL_CHARACTERS: usize = 4096;

/// The capital `ẞ`, which the mapping writes as `ß`, and `ß` itself.
/// Transitional processing writes either as `ss`, as IDNA2003 did (UTS #46,
/// section 4).
const CAPITAL_SHARP_S: char = '\u{1e9e}';
const SHARP_S: char = '\u{df}';

/// [`ACE`] as the characters a mapped label is read as, so a label is
/// matched against it without building it again for each label.
const ACE_CHARACTERS: [char; 4] = ['x', 'n', '-', '-'];

/// The options of UTS #46 (section 4), each named as UTS #46 names it.
///
/// [`Options::new`] sets those a browser reads a URL's host with, as the
/// URL Standard's *domain to ASCII* does where it is not strict: the Bidi
/// rule and the joiners' rules checked, nontransitional, and no rule of
/// hyphens, of STD3's characters or of DNS's lengths.
/// [`Options::strict`] adds the three.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Options {
    /// The options that are on, a bit each.
    on: u8,
}

/// The bit of each option in [`Options`]' set.
const HYPHENS: u8 = 1;
const BIDI: u8 = 1 << 1;
const JOINERS: u8 = 1 << 2;
const STD3: u8 = 1 << 3;
const TRANSITIONAL: u8 = 1 << 4;
const DNS_LENGTH: u8 = 1 << 5;

impl Default for Options {
    fn default() -> Self {
        Self::new()
    }
}

impl Options {
    /// The options a browser reads a URL's host with.
    #[must_use]
    pub const fn new() -> Self {
        Self { on: BIDI | JOINERS }
    }

    /// The options of a name held to every rule: those of [`Options::new`],
    /// and the rule of hyphens, STD3's characters and DNS's lengths.
    #[must_use]
    pub const fn strict() -> Self {
        Self::new()
            .with_check_hyphens(true)
            .with_use_std3_ascii_rules(true)
            .with_verify_dns_length(true)
    }

    /// These options with `bit` turned on or off.
    const fn with(self, bit: u8, on: bool) -> Self {
        Self {
            on: if on { self.on | bit } else { self.on & !bit },
        }
    }

    /// Whether a label is refused that starts or ends with a hyphen, or
    /// holds two in its third and fourth places. Where it is not, a label
    /// that starts with `xn--` once it is read is refused instead.
    #[must_use]
    pub const fn with_check_hyphens(self, check: bool) -> Self {
        self.with(HYPHENS, check)
    }

    /// Whether a name with a label written right to left holds every label
    /// to RFC 5893's Bidi rule.
    #[must_use]
    pub const fn with_check_bidi(self, check: bool) -> Self {
        self.with(BIDI, check)
    }

    /// Whether each ZERO WIDTH JOINER and NON-JOINER is held to its rule
    /// (RFC 5892, appendix A.1 and A.2).
    #[must_use]
    pub const fn with_check_joiners(self, check: bool) -> Self {
        self.with(JOINERS, check)
    }

    /// Whether a label's ASCII is held to STD3's: letters, digits and the
    /// hyphen.
    #[must_use]
    pub const fn with_use_std3_ascii_rules(self, check: bool) -> Self {
        self.with(STD3, check)
    }

    /// Whether the four characters IDNA2003 and IDNA2008 read apart, `ß`,
    /// final sigma and the two joiners, are mapped as IDNA2003 mapped them,
    /// and the capital `ẞ` as `ß` is.
    #[must_use]
    pub const fn with_transitional_processing(self, transitional: bool) -> Self {
        self.with(TRANSITIONAL, transitional)
    }

    /// Whether the name written in ASCII is held to the lengths DNS takes:
    /// each label of 1 to 63 bytes and the name of 1 to 253. The dot of its
    /// root ends a name in a label of no byte, which UTS #46 refuses here.
    #[must_use]
    pub const fn with_verify_dns_length(self, verify: bool) -> Self {
        self.with(DNS_LENGTH, verify)
    }

    /// Whether the rule of hyphens is checked.
    #[must_use]
    pub const fn check_hyphens(&self) -> bool {
        self.on & HYPHENS != 0
    }

    /// Whether the Bidi rule is checked.
    #[must_use]
    pub const fn check_bidi(&self) -> bool {
        self.on & BIDI != 0
    }

    /// Whether the joiners' rules are checked.
    #[must_use]
    pub const fn check_joiners(&self) -> bool {
        self.on & JOINERS != 0
    }

    /// Whether STD3's characters are checked.
    #[must_use]
    pub const fn use_std3_ascii_rules(&self) -> bool {
        self.on & STD3 != 0
    }

    /// Whether the processing is transitional.
    #[must_use]
    pub const fn transitional_processing(&self) -> bool {
        self.on & TRANSITIONAL != 0
    }

    /// Whether DNS's lengths are checked.
    #[must_use]
    pub const fn verify_dns_length(&self) -> bool {
        self.on & DNS_LENGTH != 0
    }
}

/// Why a name is refused: the first rule one of its labels breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Error {
    /// A label holds a character no label may hold.
    Disallowed,
    /// A label starts with `xn--` and writes no label in Punycode: its
    /// digits are none, it holds a character past ASCII, or what it writes
    /// is empty or ASCII alone.
    Punycode,
    /// A label starts or ends with a hyphen, or holds two in its third and
    /// fourth places, or, where that is not checked, starts with `xn--`
    /// once it is read.
    Hyphen,
    /// A label begins with a combining mark.
    Mark,
    /// A label is not in Normalization Form C.
    Normalization,
    /// A joiner is where its rule does not take it.
    Joiner,
    /// A label of a name written right to left breaks the Bidi rule.
    Bidi,
    /// A label holds ASCII that STD3 does not take.
    Std3,
    /// The name or a label is longer or shorter than DNS takes.
    Length,
    /// A label holds more characters than [`MOST_LABEL_CHARACTERS`].
    TooLong,
}

impl Error {
    /// The kind of refusal, as the vectors name it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Disallowed => "disallowed",
            Self::Punycode => "punycode",
            Self::Hyphen => "hyphen",
            Self::Mark => "mark",
            Self::Normalization => "normalization",
            Self::Joiner => "joiner",
            Self::Bidi => "bidi",
            Self::Std3 => "std3",
            Self::Length => "length",
            Self::TooLong => "too_long",
        }
    }
}

impl Error {
    const fn message(self) -> Message<'static> {
        match self {
            Self::Disallowed => messages::name_disallowed(),
            Self::Punycode => messages::name_punycode(),
            Self::Hyphen => messages::name_hyphen(),
            Self::Mark => messages::name_mark(),
            Self::Normalization => messages::name_normalization(),
            Self::Joiner => messages::name_joiner(),
            Self::Bidi => messages::name_bidi(),
            Self::Std3 => messages::name_std3(),
            Self::Length => messages::name_length(),
            Self::TooLong => messages::name_too_long(),
        }
    }
}

lunarlight_said::says!(Error);

impl std::error::Error for Error {}

/// `domain` written in ASCII as UTS #46's `ToASCII` writes it: mapped,
/// normalised, each label checked, and each that holds a character past
/// ASCII written in Punycode after `xn--`.
///
/// ```
/// use lunarlight_idna::{Error, Options, to_ascii};
///
/// assert_eq!(to_ascii("Bücher.example", Options::new()).as_deref(), Ok("xn--bcher-kva.example"));
/// assert_eq!(to_ascii("fa\u{df}.de", Options::new()).as_deref(), Ok("xn--fa-hia.de"));
/// assert_eq!(
///     to_ascii("fa\u{df}.de", Options::new().with_transitional_processing(true)).as_deref(),
///     Ok("fass.de"),
/// );
/// assert_eq!(to_ascii("xn--zz-.example", Options::new()), Err(Error::Punycode));
/// assert_eq!(to_ascii("xn--a.example", Options::new()), Err(Error::Disallowed));
/// ```
///
/// # Errors
///
/// The first rule a label breaks, in the order UTS #46 checks them.
pub fn to_ascii(domain: &str, options: Options) -> Result<String, Error> {
    let labels = processed(domain, options)?;
    let mut written = Vec::with_capacity(labels.len());
    for label in &labels {
        if label.iter().all(char::is_ascii) {
            written.push(label.iter().collect::<String>());
        } else {
            let encoded = punycode::encode(label).ok_or(Error::Punycode)?;
            written.push(format!("{ACE}{encoded}"));
        }
    }
    let name = written.join(".");
    if options.verify_dns_length() && !dns_length(&name) {
        return Err(Error::Length);
    }
    Ok(name)
}

/// `domain` written in Unicode as UTS #46's `ToUnicode` writes it: mapped,
/// normalised, each label checked, and each A-label written as the label
/// it writes.
///
/// ```
/// use lunarlight_idna::{Options, to_unicode};
///
/// assert_eq!(to_unicode("XN--BCHER-KVA.example", Options::new()).as_deref(), Ok("bücher.example"));
/// ```
///
/// # Errors
///
/// The first rule a label breaks, in the order UTS #46 checks them.
pub fn to_unicode(domain: &str, options: Options) -> Result<String, Error> {
    let labels = processed(domain, options)?;
    Ok(labels
        .iter()
        .map(|label| label.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join("."))
}

/// The labels of `domain` once UTS #46's processing (section 4) has mapped
/// and normalised it, each A-label read as the label it writes, and every
/// label checked.
fn processed(domain: &str, options: Options) -> Result<Vec<Vec<char>>, Error> {
    let mapping = Mapping::get();
    let mut mapped = Vec::with_capacity(domain.len());
    for written in domain.chars() {
        let character = match written {
            CAPITAL_SHARP_S if options.transitional_processing() => SHARP_S,
            _ => written,
        };
        match mapping.status(character) {
            Status::Ignored => {}
            Status::Mapped(target) => mapped.extend_from_slice(target),
            Status::Deviation(target) if options.transitional_processing() => {
                mapped.extend_from_slice(target);
            }
            Status::Valid | Status::Disallowed | Status::Deviation(_) => mapped.push(character),
        }
    }
    let normalised = nfc(&mapped);
    let mut labels = Vec::new();
    for label in normalised.split(|character| *character == '.') {
        if label.len() > MOST_LABEL_CHARACTERS {
            return Err(Error::TooLong);
        }
        if let Some(encoded) = label.strip_prefix(ACE_CHARACTERS.as_slice()) {
            if !encoded.iter().all(char::is_ascii) {
                return Err(Error::Punycode);
            }
            let written: String = encoded.iter().collect();
            let decoded = punycode::decode(&written).ok_or(Error::Punycode)?;
            if decoded.is_empty() || decoded.iter().all(char::is_ascii) {
                return Err(Error::Punycode);
            }
            // Each character Punycode adds takes at least one of its
            // digits, so what it writes is no longer than the label, which
            // was held to its most. It is checked as nontransitional,
            // whatever the processing: what it writes was registered as it
            // is, a deviation among it.
            valid(&decoded, options)?;
            labels.push(decoded);
        } else {
            valid(label, options)?;
            labels.push(label.to_vec());
        }
    }
    if options.check_bidi() {
        let tables = Tables::get();
        // An empty label, which a name ending in its root's dot has, holds
        // nothing the rule could refuse.
        if is_bidi(tables, &labels)
            && !labels
                .iter()
                .filter(|label| !label.is_empty())
                .all(|label| bidi_rule(tables, label))
        {
            return Err(Error::Bidi);
        }
    }
    Ok(labels)
}

/// UTS #46's validity criteria (section 4.1), but the Bidi rule, which
/// reads the whole name. The criterion that a label holds no `.` is met
/// before: the name is parted at each, and Punycode adds no ASCII to what
/// it writes.
fn valid(label: &[char], options: Options) -> Result<(), Error> {
    if !crate::normal::is_nfc(label) {
        return Err(Error::Normalization);
    }
    if options.check_hyphens() {
        if hyphens_third_and_fourth(label)
            || label.first() == Some(&'-')
            || label.last() == Some(&'-')
        {
            return Err(Error::Hyphen);
        }
    } else if label.starts_with(&ACE_CHARACTERS) {
        return Err(Error::Hyphen);
    }
    if label
        .first()
        .is_some_and(|first| Tables::get().is_mark(*first))
    {
        return Err(Error::Mark);
    }
    let mapping = Mapping::get();
    for character in label {
        // A deviation is valid only where processing is nontransitional,
        // and transitional processing has mapped each away before.
        match mapping.status(*character) {
            Status::Valid | Status::Deviation(_) => {}
            _ => return Err(Error::Disallowed),
        }
        if options.use_std3_ascii_rules()
            && character.is_ascii()
            && !matches!(character, 'a'..='z' | '0'..='9' | '-')
        {
            return Err(Error::Std3);
        }
    }
    if options.check_joiners() && !joiners(label) {
        return Err(Error::Joiner);
    }
    Ok(())
}

/// Whether a name written in ASCII is of the lengths DNS takes, which
/// [`Options::verify_dns_length`] holds a name to: at most [`MOST_BYTES`]
/// bytes, and each label 1 to [`MOST_LABEL_BYTES`], the one after the dot of
/// the root, which holds none, with them.
fn dns_length(name: &str) -> bool {
    name.len() <= MOST_BYTES
        && name
            .split('.')
            .all(|label| (1..=MOST_LABEL_BYTES).contains(&label.len()))
}

#[cfg(test)]
mod tests;
