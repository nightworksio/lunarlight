//! A secret's value, and how it is shown wherever a value would be.

use std::fmt;
use std::num::NonZeroUsize;
use std::sync::Arc;

use jiff::Timestamp;
use serde::{Serialize, Serializer};
use subtle::ConstantTimeEq;
use zeroize::{Zeroize, Zeroizing};

use crate::bound::{Bound, BoundError, Carried, Misdirected};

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
/// one, when it stops being good where it is issued for a time, and the
/// hosts it may be sent to where it is bound to any.
///
/// Its `Debug`, its `Display` and its `Serialize` write the name alone, as
/// [`Secret::redacted`] spells it, so no derive on a type that holds one can
/// print the value. The value leaves through [`Secret::expose`] and nothing
/// else. Two secrets compare equal in time that does not depend on where
/// their values differ, and a value is overwritten with zeroes when it is
/// dropped.
///
/// A secret [bound](Self::bound_to) to hosts keeps them through every
/// clone and through every value [made from it](Self::derived), and the
/// types a secret reaches a request through refuse a request that would
/// take it anywhere else.
///
/// A secret is no argument of a message a person is told, public or
/// private, since no type of this crate that holds a value converts into
/// one:
///
/// ```compile_fail,E0277
/// use lunarlight_said::Message;
/// use lunarlight_secret::Secret;
///
/// let key: Secret<String> = Secret::new("hunter2");
/// let told = Message::plain("acme.key", "it is refused").private("key", key);
/// ```
#[derive(Clone)]
pub struct Secret<T: Zeroize> {
    name: Option<String>,
    expires: Option<Timestamp>,
    /// Shared by every clone and by every value made from the secret, and
    /// one pointer wide, so a type that holds a secret stays small.
    bound: Option<Arc<Bound>>,
    value: Zeroizing<T>,
}

impl<T: Zeroize> Secret<T> {
    /// A secret with no name, whose value is `value`: a key made in this
    /// process, or one whose name would say nothing.
    #[must_use]
    pub fn new(value: impl Into<T>) -> Self {
        Self::made(None, value.into())
    }

    /// The secret `name`, whose value is `value`.
    ///
    /// The name is shown wherever the value would be, so it is the name the
    /// configuration gives the secret and never a part of the secret itself.
    #[must_use]
    pub fn named(name: impl Into<String>, value: impl Into<T>) -> Self {
        Self::made(Some(name.into()), value.into())
    }

    /// The secret `name` where there is a name, and one with no name where
    /// there is none, whose value is `value`.
    ///
    /// A value made from another secret, such as a key read from it or the
    /// text it is written into, keeps that secret's name this way, so
    /// whatever shows the value names the secret it came from.
    #[must_use]
    pub fn named_if(name: Option<&str>, value: impl Into<T>) -> Self {
        Self::made(name.map(str::to_owned), value.into())
    }

    /// The secret `name`, if any, whose value is `value`, with no expiry
    /// and bound to nothing: what every constructor starts from.
    fn made(name: Option<String>, value: T) -> Self {
        Self {
            name,
            expires: None,
            bound: None,
            value: Zeroizing::new(value),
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

    /// The same secret, sent to `hosts` alone and over `https` alone: each
    /// a host name or an address as [`Bound::new`] reads one, matched
    /// exactly, with no wildcard and whatever the port.
    ///
    /// It is said where the secret is read, by the code that knows the
    /// service it is for, so that a configuration that keeps the secret's
    /// name and writes another URL does not send it there.
    ///
    /// ```
    /// use lunarlight_secret::{MisdirectedKind, Secret};
    ///
    /// let key: Secret<String> = Secret::named("API_KEY", "not-a-real-key");
    /// let key = key.only_to(["api.example"])?;
    /// assert_eq!(key.misdirected(Some("API.Example."), true), None);
    /// let refused = key.misdirected(Some("api.evil.example"), true).unwrap();
    /// assert_eq!(refused.reason(), MisdirectedKind::Unlisted);
    /// assert_eq!(refused.secret(), Some("API_KEY"));
    /// assert_eq!(refused.host(), Some("api.evil.example"));
    /// # Ok::<(), lunarlight_secret::BoundError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`BoundError`] where an entry is not a host on its own, naming its
    /// place and never the entry.
    pub fn only_to<S: AsRef<str>>(
        self,
        hosts: impl IntoIterator<Item = S>,
    ) -> Result<Self, BoundError> {
        Ok(self.bound_to(Bound::new(hosts)?))
    }

    /// The same secret, sent only where `bound` lets it go, and only where
    /// what it was bound to before lets it go too: a secret bound a second
    /// time is [narrowed](Bound::narrowed), and nothing widens a binding
    /// or takes it off.
    #[must_use]
    pub fn bound_to(mut self, bound: Bound) -> Self {
        let narrowed = match self.bound.take() {
            Some(held) => held.narrowed(&bound),
            None => bound,
        };
        self.bound = Some(Arc::new(narrowed));
        self
    }

    /// The hosts it may be sent to, where it is bound to any. A secret
    /// bound to none may be sent anywhere.
    #[must_use]
    pub fn bound(&self) -> Option<&Bound> {
        self.bound.as_deref()
    }

    /// A secret whose value is `value`, made from this one: a key read
    /// from it, its encoding, a signature made with it or the text it is
    /// written into. It keeps this secret's name, so whatever shows the
    /// value names the secret it came from, and the hosts this secret is
    /// bound to, so what is made from a bound secret goes where the secret
    /// may and nowhere else. When this secret expires is not kept: what is
    /// made from it is good for as long as its own maker says.
    #[must_use]
    pub fn derived<U: Zeroize>(&self, value: impl Into<U>) -> Secret<U> {
        Secret {
            name: self.name.clone(),
            expires: None,
            bound: self.bound.clone(),
            value: Zeroizing::new(value.into()),
        }
    }

    /// The secret as something that holds its value in bytes of its own
    /// carries it: its name and its hosts, without its value. Nothing where
    /// it is bound to no hosts, since there is nothing to hold it to.
    #[must_use]
    pub fn carried(&self) -> Option<Carried> {
        let bound = self.bound.as_deref()?.clone();
        Some(Carried::new(self.name.clone(), bound))
    }

    /// Why the secret may not be sent to `host`, the host of a request's
    /// URL as it is written, over `https` where `secure` says so and over
    /// plain `http` otherwise; or nothing where it may, as it always may
    /// where it is bound to no hosts. Nothing for `host` is a URL with no
    /// host that every reader of it finds, which a bound secret is not
    /// sent to.
    ///
    /// It names the secret and the host, and never the value.
    #[must_use]
    pub fn misdirected(&self, host: Option<&str>, secure: bool) -> Option<Misdirected> {
        self.bound.as_ref()?.misdirected(self.name(), host, secure)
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
    ///
    /// A value that left this way has left what the secret is
    /// [bound](Self::bound_to) to as well: nothing holds plain bytes to a
    /// host. A bound secret reaches a request through a type that carries
    /// it, a header's or a URL's [`SecretText`](crate::SecretText) or a
    /// body sealed from one, and what is made from it is
    /// [`derived`](Self::derived) from it, so the binding goes along.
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

/// Equal by the name, the expiry, the hosts it is bound to and the whole
/// value. Every byte of the
/// value is compared whatever the first difference, so the time taken says
/// nothing of where two values differ.
impl<T: Zeroize + AsRef<[u8]>> PartialEq for Secret<T> {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.expires == other.expires
            && self.bound == other.bound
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
/// in turn by their place modulo the held length, whatever the first
/// difference. An empty held value is read as one zero byte, so that every
/// byte presented is compared with something there too. So the time taken
/// follows the length presented, which its sender knows already, and tells
/// neither where the two differ, nor how long the held one is, nor whether
/// it is empty. [`Secret::matches`] and the equality of two secrets compare
/// their values with it.
///
/// Each byte and the two lengths are compared through `subtle`, whose
/// answer is a `Choice` the compiler is kept from reading early, so no
/// optimisation turns the loop into one that stops at the first
/// difference.
#[must_use]
pub fn same(held: &[u8], presented: &[u8]) -> bool {
    // Of an empty held value, the one place read holds no byte, which is
    // read as a zero.
    let length = NonZeroUsize::new(held.len()).unwrap_or(NonZeroUsize::MIN);
    let equal = presented.iter().enumerate().fold(
        held.len().ct_eq(&presented.len()),
        |equal, (at, byte)| {
            let against = held.get(at % length).copied().unwrap_or_default();
            equal & byte.ct_eq(&against)
        },
    );
    bool::from(equal)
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
