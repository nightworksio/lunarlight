//! The values a message is given.

use std::borrow::Cow;
use std::fmt;
use std::time::Duration;

use crate::Said;

/// A value a message is given, of a closed set, so that whoever puts the
/// message into a language knows how each is written there.
///
/// A value becomes one by a conversion of its own type. There is none from
/// whatever can be displayed, and none from a type that holds a credential.
///
/// Its `Debug` shows no text and no list of them. Either may be what another
/// system said, with a credential in it, and a `Debug` lands in a log that
/// nobody asked for one. This crate names no other, so it has no rule to know
/// a credential by.
#[derive(Clone, PartialEq, Eq)]
pub enum Argument<'a> {
    /// A text, which is written as it is.
    Text(Cow<'a, str>),
    /// Words the application wrote itself, which every language writes as
    /// they are.
    Phrase(Phrase<'a>),
    /// A whole number.
    Whole(Whole),
    /// A decimal, as it is written.
    Decimal(Decimal<'a>),
    /// An instant.
    Instant(Instant<'a>),
    /// A length of time.
    Lasting(Lasting),
    /// A size in bytes.
    Bytes(ByteSize),
    /// Several texts, all of which are meant.
    List(List<'a>),
    /// A name of a closed set, which no language translates.
    Name(Name),
    /// Another message, said in the same language as the one it is in.
    Said(Said<'a>),
    /// A value that is not shown to whoever reads this.
    Withheld,
}

impl fmt::Debug for Argument<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(_) => f.write_str("Text([withheld])"),
            Self::Phrase(phrase) => fmt::Debug::fmt(phrase, f),
            Self::Whole(number) => fmt::Debug::fmt(number, f),
            Self::Decimal(decimal) => fmt::Debug::fmt(decimal, f),
            Self::Instant(instant) => fmt::Debug::fmt(instant, f),
            Self::Lasting(lasting) => fmt::Debug::fmt(lasting, f),
            Self::Bytes(size) => fmt::Debug::fmt(size, f),
            Self::List(list) => fmt::Debug::fmt(list, f),
            Self::Name(name) => fmt::Debug::fmt(name, f),
            Self::Said(said) => fmt::Debug::fmt(said, f),
            Self::Withheld => f.write_str("[withheld]"),
        }
    }
}

impl Argument<'_> {
    /// The argument with each text in it as `held` answers it.
    pub(crate) fn with_texts(self, held: &mut dyn FnMut(&str) -> String) -> Self {
        match self {
            Self::Text(text) => Self::Text(Cow::Owned(held(&text))),
            Self::Phrase(phrase) => Self::Phrase(Phrase(Cow::Owned(held(&phrase.0)))),
            Self::List(list) => {
                let texts = list.texts().map(|text| Cow::Owned(held(text)));
                Self::List(List(texts.collect()))
            }
            Self::Said(said) => Self::Said(said.with_texts(held)),
            other => other,
        }
    }

    /// The argument, holding every text itself.
    #[must_use]
    pub fn into_owned(self) -> Argument<'static> {
        match self {
            Self::Text(text) => Argument::Text(owned(text)),
            Self::Phrase(phrase) => Argument::Phrase(Phrase(owned(phrase.0))),
            Self::Whole(number) => Argument::Whole(number),
            Self::Decimal(decimal) => Argument::Decimal(Decimal(owned(decimal.0))),
            Self::Instant(instant) => Argument::Instant(Instant(owned(instant.0))),
            Self::Lasting(lasting) => Argument::Lasting(lasting),
            Self::Bytes(size) => Argument::Bytes(size),
            Self::List(list) => Argument::List(List(list.0.into_iter().map(owned).collect())),
            Self::Name(name) => Argument::Name(name),
            Self::Said(said) => Argument::Said(said.into_owned()),
            Self::Withheld => Argument::Withheld,
        }
    }
}

/// `text`, holding itself what it borrowed.
fn owned(text: Cow<'_, str>) -> Cow<'static, str> {
    Cow::Owned(text.into_owned())
}

impl<'a> From<&'a str> for Argument<'a> {
    fn from(text: &'a str) -> Self {
        Self::Text(Cow::Borrowed(text))
    }
}

impl From<String> for Argument<'_> {
    fn from(text: String) -> Self {
        Self::Text(Cow::Owned(text))
    }
}

impl<'a> From<Phrase<'a>> for Argument<'a> {
    fn from(phrase: Phrase<'a>) -> Self {
        Self::Phrase(phrase)
    }
}

impl From<Whole> for Argument<'_> {
    fn from(number: Whole) -> Self {
        Self::Whole(number)
    }
}

impl<'a> From<Decimal<'a>> for Argument<'a> {
    fn from(decimal: Decimal<'a>) -> Self {
        Self::Decimal(decimal)
    }
}

impl<'a> From<Instant<'a>> for Argument<'a> {
    fn from(instant: Instant<'a>) -> Self {
        Self::Instant(instant)
    }
}

impl From<Lasting> for Argument<'_> {
    fn from(lasting: Lasting) -> Self {
        Self::Lasting(lasting)
    }
}

impl From<ByteSize> for Argument<'_> {
    fn from(size: ByteSize) -> Self {
        Self::Bytes(size)
    }
}

impl<'a> From<List<'a>> for Argument<'a> {
    fn from(list: List<'a>) -> Self {
        Self::List(list)
    }
}

impl From<Name> for Argument<'_> {
    fn from(name: Name) -> Self {
        Self::Name(name)
    }
}

impl<'a> From<Said<'a>> for Argument<'a> {
    fn from(said: Said<'a>) -> Self {
        Self::Said(said)
    }
}

/// Words the application wrote itself for whoever reads it, such as a
/// phrase of its own settings, said within a sentence of its catalog: "the
/// bot will {$what}".
///
/// No catalog has them, so none translates them, and every language writes
/// them as they are. A sentence they are said in stays in its reader's
/// language, where another message the catalogs lack would send it whole
/// to English.
///
/// Its `Debug` shows none of the words, as a text's shows none: a setting
/// may hold what was never meant for a log.
#[derive(Clone, PartialEq, Eq)]
pub struct Phrase<'a>(Cow<'a, str>);

impl<'a> Phrase<'a> {
    /// These words.
    #[must_use]
    pub fn of(words: impl Into<Cow<'a, str>>) -> Self {
        Self(words.into())
    }

    /// The words.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Phrase<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Phrase([withheld])")
    }
}

impl fmt::Display for Phrase<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A whole number, of any of Rust's widths up to 64 bits.
///
/// Its `Display` is its digits alone, `65536`, as a number in a message to
/// whoever runs a program is written; [`grouped`](Self::grouped) parts
/// them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Whole(i128);

impl Whole {
    /// The number.
    #[must_use]
    pub const fn get(self) -> i128 {
        self.0
    }

    /// Whether English counts it in the singular: 1, and 1 below nothing.
    #[must_use]
    pub const fn is_one(self) -> bool {
        matches!(self.0, 1 | -1)
    }

    /// Whether English counts it in the plural, as it counts nothing.
    #[must_use]
    pub const fn is_many(self) -> bool {
        !self.is_one()
    }

    /// How far it is from nothing, in 64 bits, which each it is made of fits.
    /// It is written by this: the code that writes a number of 128 bits is the
    /// largest function a message would bring into a wasm module.
    fn magnitude(self) -> u64 {
        u64::try_from(self.0.unsigned_abs()).unwrap_or(u64::MAX)
    }

    /// The number as English writes one for a reader, a comma between each
    /// three digits from the last: `65,536`.
    #[must_use]
    pub fn grouped(self) -> String {
        let digits = self.magnitude().to_string();
        let mut written = String::from(if self.0 < 0 { "-" } else { "" });
        for (at, digit) in digits.chars().enumerate() {
            let left = digits.len().saturating_sub(at);
            if at > 0 && left.is_multiple_of(3) {
                written.push(',');
            }
            written.push(digit);
        }
        written
    }
}

impl fmt::Display for Whole {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad_integral(self.0 >= 0, "", &self.magnitude().to_string())
    }
}

/// Writes the conversion of each width, none of which is wider.
macro_rules! whole {
    ($($width:ty),+) => {
        $(impl From<$width> for Whole {
            fn from(number: $width) -> Self {
                Self(i128::from(number))
            }
        })+
    };
}

whole!(u8, u16, u32, u64, i8, i16, i32, i64);

/// A length or a count. The standard library promises no width of it, and
/// every one there is fits.
impl From<usize> for Whole {
    fn from(number: usize) -> Self {
        Self(i128::from(u64::try_from(number).unwrap_or(u64::MAX)))
    }
}

/// A decimal as it is written, `-0.10`, its zeros kept: no float holds one
/// exactly, and a price of `1.10` is not `1.1`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decimal<'a>(Cow<'a, str>);

impl<'a> Decimal<'a> {
    /// The decimal `text` writes: digits, with a `-` before them or none,
    /// and with a point and more digits after them or none. Nothing for any
    /// other text.
    #[must_use]
    pub fn written(text: &'a str) -> Option<Self> {
        let unsigned = text.strip_prefix('-').unwrap_or(text);
        let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, "0"));
        (digits(whole) && digits(fraction)).then_some(Self(Cow::Borrowed(text)))
    }

    /// The decimal, as it was written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Decimal<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Whether `text` is ASCII digits, and at least one.
fn digits(text: &str) -> bool {
    !text.is_empty()
        && text
            .trim_start_matches(|one: char| one.is_ascii_digit())
            .is_empty()
}

/// An instant as RFC 3339 writes one, `2026-01-02T15:04:06Z`.
///
/// It is held as its text because a language writes it from there, in a
/// zone this crate knows nothing of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instant<'a>(Cow<'a, str>);

impl<'a> Instant<'a> {
    /// The instant `text` writes in the form of RFC 3339, its `T` and `Z` in
    /// capitals: a date, a time with a fraction of a second or none, and `Z`
    /// or an offset. Nothing for any other text. The form is held, and not
    /// whether the calendar has the date.
    #[must_use]
    pub fn written(text: &'a str) -> Option<Self> {
        let (date, rest) = text.split_once('T')?;
        let (time, zone) = rest.split_at(rest.find(['Z', '+', '-'])?);
        let (clock, fraction) = time.split_once('.').unwrap_or((time, "0"));
        let zoned = zone == "Z" || shaped(zone, "+00:00") || shaped(zone, "-00:00");
        (shaped(date, "0000-00-00") && shaped(clock, "00:00:00") && digits(fraction) && zoned)
            .then_some(Self(Cow::Borrowed(text)))
    }

    /// The instant, as it was written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Instant<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Whether `text` is `shape` with an ASCII digit for each `0` in it.
fn shaped(text: &str, shape: &str) -> bool {
    text.len() == shape.len()
        && text.bytes().zip(shape.bytes()).all(|(byte, held)| {
            if held == b'0' {
                byte.is_ascii_digit()
            } else {
                byte == held
            }
        })
}

/// A length of time.
///
/// Its `Display` is English in words, in the largest unit it is a whole
/// number of: `an hour`, `3 days`, `90 seconds`. A length that is no whole
/// number of seconds, or none at all, is said in seconds with their
/// fraction: `1.5 seconds`, `0 seconds`. A reader is told the length as a
/// person says it, and is told it exactly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Lasting(Duration);

/// A unit a length of time is said in, the largest first. A month and a
/// year are none: they are of no one length.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TimeUnit {
    /// Seven days.
    Week,
    /// A day of 24 hours, as a length and not as a date counts one.
    Day,
    /// An hour.
    Hour,
    /// A minute.
    Minute,
    /// A second.
    Second,
}

impl TimeUnit {
    /// Every unit, the largest first: the first a length is a whole
    /// number of is the one it is said in.
    const ALL: [Self; 5] = [
        Self::Week,
        Self::Day,
        Self::Hour,
        Self::Minute,
        Self::Second,
    ];

    /// How many seconds it is.
    #[must_use]
    pub const fn seconds(self) -> u64 {
        match self {
            Self::Week => 604_800,
            Self::Day => 86_400,
            Self::Hour => 3_600,
            Self::Minute => 60,
            Self::Second => 1,
        }
    }

    /// Its name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Week => "week",
            Self::Day => "day",
            Self::Hour => "hour",
            Self::Minute => "minute",
            Self::Second => "second",
        }
    }

    /// English's words for one of it, and for several.
    const fn english(self) -> (&'static str, &'static str) {
        match self {
            Self::Week => ("a week", "weeks"),
            Self::Day => ("a day", "days"),
            Self::Hour => ("an hour", "hours"),
            Self::Minute => ("a minute", "minutes"),
            Self::Second => ("a second", "seconds"),
        }
    }
}

impl Lasting {
    /// This length of time.
    #[must_use]
    pub const fn of(time: Duration) -> Self {
        Self(time)
    }

    /// The length of time.
    #[must_use]
    pub const fn get(self) -> Duration {
        self.0
    }

    /// How many it is of the largest unit it is a whole number of, and
    /// that unit: what a language says it in. Nothing where it is no whole
    /// number of seconds, or none at all, which is said in
    /// [`seconds`](Self::seconds).
    #[must_use]
    pub fn whole(self) -> Option<(u64, TimeUnit)> {
        let seconds = self.0.as_secs();
        if self.0.subsec_nanos() != 0 || seconds == 0 {
            return None;
        }
        TimeUnit::ALL.into_iter().find_map(|unit| {
            let size = unit.seconds();
            let count = seconds.checked_div(size)?;
            (seconds.checked_rem(size) == Some(0)).then_some((count, unit))
        })
    }

    /// Its seconds as a decimal with no zero at its end, `1.5`.
    #[must_use]
    pub fn seconds(self) -> String {
        let nanoseconds = format!("{:09}", self.0.subsec_nanos());
        let fraction = nanoseconds.trim_end_matches('0');
        let point = if fraction.is_empty() { "" } else { "." };
        format!("{}{point}{fraction}", self.0.as_secs())
    }
}

impl fmt::Display for Lasting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.whole() {
            Some((1, unit)) => f.write_str(unit.english().0),
            Some((count, unit)) => write!(f, "{count} {}", unit.english().1),
            None => write!(f, "{} seconds", self.seconds()),
        }
    }
}

/// A size in bytes, whose `Display` is English, `1 byte` and `512 bytes`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ByteSize(u64);

impl ByteSize {
    /// This many bytes.
    #[must_use]
    pub const fn of(bytes: u64) -> Self {
        Self(bytes)
    }

    /// How many bytes it is.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for ByteSize {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let unit = if self.0 == 1 { "byte" } else { "bytes" };
        write!(f, "{} {unit}", self.0)
    }
}

/// Several texts, all of which are meant.
///
/// Its `Display` lists them as CLDR has English list them: `a`, `a and b`,
/// and `a, b, and c`.
#[derive(Clone, PartialEq, Eq)]
pub struct List<'a>(Vec<Cow<'a, str>>);

/// None of the texts, as an [`Argument`] shows none.
impl fmt::Debug for List<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("List([withheld])")
    }
}

impl<'a> List<'a> {
    /// These texts, in this order.
    #[must_use]
    pub fn of<S: AsRef<str>>(texts: &'a [S]) -> Self {
        let borrowed = texts.iter().map(|text| Cow::Borrowed(text.as_ref()));
        Self(borrowed.collect())
    }

    /// Each text, in its order.
    pub fn texts(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|text| &**text)
    }
}

impl fmt::Display for List<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0.as_slice() {
            [] => Ok(()),
            [one] => f.write_str(one),
            [one, other] => write!(f, "{one} and {other}"),
            [before @ .., last] => write!(f, "{}, and {last}", before.join(", ")),
        }
    }
}

/// A name of a closed set, which no language translates: a vendor, a
/// format, the kind of an error. It is one the program was written with, so
/// it lives as long as the program does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Name(&'static str);

impl Name {
    /// This name.
    #[must_use]
    pub const fn of(name: &'static str) -> Self {
        Self(name)
    }

    /// The name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

#[cfg(test)]
mod tests;
