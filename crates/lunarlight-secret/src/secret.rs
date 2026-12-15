//! A secret's value, and how it is shown wherever a value would be.

use std::fmt;

use jiff::Timestamp;
use serde::{Serialize, Serializer};
use zeroize::{Zeroize, Zeroizing};

/// What is shown in place of a secret's value.
///
/// One spelling for the whole of Lunarlight, so a reader of a log, a recorded
/// exchange or an error's detail learns one marker, and a scan for it finds
/// every place a value was taken out.
pub const REDACTED: &str = "[REDACTED]";

/// What every redaction opens with, named or not: [`REDACTED`] without its
/// closing bracket.
///
/// It is what a scan for a place a value was taken out looks for, and what
/// a text already redacted is told by, so a redactor outside this crate
/// recognises one without writing the marker out itself.
pub const REDACTED_PREFIX: &str = "[REDACTED";

/// The value of a [stand-in](Secret::stand_in): plain enough for every
/// rule a credential is held to (printable ASCII, no white space, a token
/// of RFC 6750's `Bearer` and a field-value of RFC 9110), and plainly no
/// credential, so a request written with it is written as a real one is
/// and could reach nothing.
pub const STAND_IN: &str = "stand-in";

/// What a named secret is shown opening with, its name and a `]` following:
/// [`REDACTED_PREFIX`] and a `:`.
pub(crate) const NAMED: &str = "[REDACTED:";

/// How a secret named `name` is shown wherever its value would be:
/// `[REDACTED:NAME]`, or [`REDACTED`] where it has no name.
///
/// It is what [`Secret::redacted`] answers, for a caller that writes a
/// redaction by a name it holds no secret of, such as a redactor that
/// withholds a whole text it could not read under a name of its own. The
/// name is written as it is.
#[must_use]
pub fn redaction(name: Option<&str>) -> String {
    Redaction(name).to_string()
}

/// The redaction of a secret by its name, written where it is shown.
struct Redaction<'a>(Option<&'a str>);

impl fmt::Display for Redaction<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Some(name) => write!(f, "{NAMED}{name}]"),
            None => f.write_str(REDACTED),
        }
    }
}

/// A secret's value, with the name its configuration gives it where it has
/// one, and when it stops being good where it is issued for a time.
///
/// Its `Debug`, its `Display` and its `Serialize` write the name alone, as
/// [`Secret::redacted`] spells it, so no derive on a type that holds one can
/// print the value. The value leaves through [`Secret::expose`] and nothing
/// else. Two secrets compare equal in time that does not depend on where
/// their values differ, and a value is overwritten with zeroes when it is
/// dropped.
#[derive(Clone)]
pub struct Secret<T: Zeroize> {
    name: Option<String>,
    expires: Option<Timestamp>,
    value: Zeroizing<T>,
}

impl<T: Zeroize> Secret<T> {
    /// A secret with no name, whose value is `value`: a key made in this
    /// process, or one whose name would say nothing.
    #[must_use]
    pub fn new(value: impl Into<T>) -> Self {
        Self {
            name: None,
            expires: None,
            value: Zeroizing::new(value.into()),
        }
    }

    /// The secret `name`, whose value is `value`.
    ///
    /// The name is shown wherever the value would be, so it is the name the
    /// configuration gives the secret and never a part of the secret itself.
    #[must_use]
    pub fn named(name: impl Into<String>, value: impl Into<T>) -> Self {
        Self {
            name: Some(name.into()),
            expires: None,
            value: Zeroizing::new(value.into()),
        }
    }

    /// The secret `name` where there is a name, and one with no name where
    /// there is none, whose value is `value`.
    ///
    /// A value made from another secret, such as a key read from it or the
    /// text it is written into, keeps that secret's name this way, so
    /// whatever shows the value names the secret it came from.
    #[must_use]
    pub fn named_if(name: Option<&str>, value: impl Into<T>) -> Self {
        Self {
            name: name.map(str::to_owned),
            expires: None,
            value: Zeroizing::new(value.into()),
        }
    }

    /// A stand-in for the secret `name`, for what writes a request it never
    /// sends, such as a dry run or a preview: its value is [`STAND_IN`],
    /// so a header written from it is held and sent as one written from the
    /// real secret would be, where an empty value would leave a header that
    /// cannot be written (`Bearer ` and nothing). It is shown by its name,
    /// as the real secret is, so what the dry run shows is what a real run
    /// would.
    #[must_use]
    pub fn stand_in(name: impl Into<String>) -> Self
    where
        T: From<&'static str>,
    {
        Self::named(name, STAND_IN)
    }

    /// The same secret, good until `expires` and not from then on: a
    /// credential issued for a time, such as a token minted for an hour.
    ///
    /// The instant is no secret, and [`Secret::expires`] answers it, but the
    /// secret is shown by its name alone, as every secret is. A redactor
    /// holds the value until a while after it, and the caller that sends the
    /// value asks [`Secret::expired_at`] whether to renew it first. The time
    /// is read by whoever asks, through their clock, so a secret reads none
    /// itself.
    #[must_use]
    pub fn with_expires(mut self, expires: Timestamp) -> Self {
        self.expires = Some(expires);
        self
    }

    /// The name the configuration gives it, where it has one.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// When it stops being good, where it was issued for a time.
    #[must_use]
    pub fn expires(&self) -> Option<Timestamp> {
        self.expires
    }

    /// Whether it is no longer good at `now`: from the instant it expires
    /// on, that instant included, as a token valid until a time is refused
    /// at it. A secret issued for no time never expires.
    #[must_use]
    pub fn expired_at(&self, now: Timestamp) -> bool {
        self.expires.is_some_and(|expires| now >= expires)
    }

    /// The value, for the adapter that sends it and nothing else.
    ///
    /// This is the only way out. Whatever is done with what it answers,
    /// serialising it included, is done by a caller that wrote `expose`.
    #[must_use]
    pub fn expose(&self) -> &T {
        &self.value
    }

    /// How the secret is shown wherever a value would be: `[REDACTED:NAME]`,
    /// or `[REDACTED]` where it has no name.
    #[must_use]
    pub fn redacted(&self) -> String {
        self.to_string()
    }
}

/// Equal by the name, the expiry and the whole value. Every byte of the
/// value is compared whatever the first difference, so the time taken says
/// nothing of where two values differ.
impl<T: Zeroize + AsRef<[u8]>> PartialEq for Secret<T> {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.expires == other.expires
            && same(self.value.as_ref(), other.value.as_ref())
    }
}

impl<T: Zeroize + AsRef<[u8]>> Eq for Secret<T> {}

impl<T: Zeroize + AsRef<[u8]>> Secret<T> {
    /// Whether `presented`, such as a token that came with a request, is
    /// the value, compared as [`same`] compares them: in time that tells
    /// neither where the two differ nor how long the value is.
    ///
    /// The name and the expiry are not asked, since what was presented has
    /// neither: whether the secret is still good is
    /// [`expired_at`](Self::expired_at)'s to say.
    #[must_use]
    pub fn matches(&self, presented: &[u8]) -> bool {
        same(self.value.as_ref(), presented)
    }
}

/// Whether `presented` is `held`, in time that says nothing of either but
/// the length presented: a credential that came with a request, compared
/// with the one kept, or any two values one of which a sender chose.
///
/// Every byte presented is compared with a byte held, the held ones taken
/// in turn and from the first again once they run out, whatever the first
/// difference. So the time taken follows the length presented, which its
/// sender knows already, and tells neither where the two differ nor how
/// long the held one is. [`Secret::matches`] and the equality of two
/// secrets compare their values with it.
#[must_use]
pub fn same(held: &[u8], presented: &[u8]) -> bool {
    let differs = presented
        .iter()
        .zip(held.iter().cycle())
        .fold(0_u8, |differs, (left, right)| differs | (left ^ right));
    std::hint::black_box(differs) == 0 && held.len() == presented.len()
}

/// The redaction, the same as `Debug` writes: a secret that reaches a
/// message through `{}` is as safe as one that reaches it through `{:?}`.
impl<T: Zeroize> fmt::Display for Secret<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&Redaction(self.name()), f)
    }
}

impl<T: Zeroize> fmt::Debug for Secret<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// Serialises the redaction. A type that holds a secret may derive
/// `Serialize` and still write no value: the value is serialised only by a
/// caller that hands a serialiser what [`Secret::expose`] answers.
impl<T: Zeroize> Serialize for Secret<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

#[cfg(test)]
mod tests;
