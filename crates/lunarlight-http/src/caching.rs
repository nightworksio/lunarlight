//! What an answer says of being kept: how long and by whom, in a
//! `Cache-Control` (RFC 9111, section 5.2). What of a request it depends on
//! is said in a `Vary`, by [`coding::vary`](crate::coding::vary).
//!
//! ```
//! use core::time::Duration;
//!
//! use lunarlight_http::caching::{CacheControl, CacheDirective};
//!
//! let kept = CacheControl::new([
//!     CacheDirective::Public,
//!     CacheDirective::MaxAge(Duration::from_secs(60)),
//! ])?;
//! assert_eq!(kept.to_string(), "public, max-age=60");
//! let refused = CacheControl::new([CacheDirective::Public, CacheDirective::NoStore]);
//! assert_eq!(refused.unwrap_err().kind(), "contradiction");
//! # Ok::<(), lunarlight_http::caching::CacheControlError>(())
//! ```

use core::fmt;
use core::time::Duration;

use lunarlight_said::Sentence;

use crate::messages;

/// The most seconds a directive names, 2^31: what RFC 9111, section 1.2.2,
/// has a cache read any more as, and longer than anything is kept.
pub const MOST_SECONDS: u64 = 2_147_483_648;

/// Two directives that say opposite things, by their names. A cache told
/// both does what it makes of them, and the next cache another thing.
///
/// A `no-store` beside a `must-understand` contradicts none: a cache that
/// understands the answer's status passes over it, and one that does not
/// holds to it (RFC 9111, section 5.2.2.3).
pub const CONTRADICTIONS: [(&str, &str); 14] = [
    ("public", "private"),
    ("public", "no-store"),
    ("private", "s-maxage"),
    ("private", "proxy-revalidate"),
    ("no-store", "max-age"),
    ("no-store", "s-maxage"),
    ("no-store", "immutable"),
    ("no-store", "stale-while-revalidate"),
    ("no-store", "stale-if-error"),
    ("no-cache", "immutable"),
    ("no-cache", "stale-while-revalidate"),
    ("no-cache", "stale-if-error"),
    ("must-revalidate", "stale-while-revalidate"),
    ("must-revalidate", "stale-if-error"),
];

/// The directive that keeps an answer out of every cache.
const NO_STORE: &str = "no-store";

/// The directive a `no-store` beside contradicts nothing with.
const MUST_UNDERSTAND: &str = "must-understand";

/// What only a cache many share is told, which an answer kept by its one
/// client's alone does not say.
const SHARED: [&str; 3] = ["public", "s-maxage", "proxy-revalidate"];

/// One thing a `Cache-Control` tells a cache of an answer. A time is
/// written in whole seconds, rounded down, and [`MOST_SECONDS`] at most.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CacheDirective {
    /// Any cache may keep it, whatever credential the request carried.
    Public,
    /// Its one client's own cache may keep it, and none that several share.
    Private,
    /// No cache keeps it.
    NoStore,
    /// A cache that keeps it asks whether it still holds before each use.
    NoCache,
    /// It is handed on as it is, not compressed or made smaller.
    NoTransform,
    /// Once it is past its time, it is not used without asking.
    MustRevalidate,
    /// As [`MustRevalidate`](Self::MustRevalidate), for a cache several
    /// share.
    ProxyRevalidate,
    /// Only a cache that understands its status keeps it.
    MustUnderstand,
    /// It does not change while it is fresh, so a reload does not ask (RFC
    /// 8246).
    Immutable,
    /// It is fresh for this long.
    MaxAge(Duration),
    /// It is fresh for this long in a cache several share.
    SharedMaxAge(Duration),
    /// Once it is past its time, it may be used for this long while a cache
    /// asks for another (RFC 5861).
    StaleWhileRevalidate(Duration),
    /// Once it is past its time, it may be used for this long where asking
    /// for another fails (RFC 5861).
    StaleIfError(Duration),
}

impl CacheDirective {
    /// Its name, as the header writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::Private => "private",
            Self::NoStore => NO_STORE,
            Self::NoCache => "no-cache",
            Self::NoTransform => "no-transform",
            Self::MustRevalidate => "must-revalidate",
            Self::ProxyRevalidate => "proxy-revalidate",
            Self::MustUnderstand => MUST_UNDERSTAND,
            Self::Immutable => "immutable",
            Self::MaxAge(_) => "max-age",
            Self::SharedMaxAge(_) => "s-maxage",
            Self::StaleWhileRevalidate(_) => "stale-while-revalidate",
            Self::StaleIfError(_) => "stale-if-error",
        }
    }

    /// The whole seconds it names, where it names a time.
    #[must_use]
    pub const fn seconds(self) -> Option<u64> {
        let (Self::MaxAge(time)
        | Self::SharedMaxAge(time)
        | Self::StaleWhileRevalidate(time)
        | Self::StaleIfError(time)) = self
        else {
            return None;
        };
        Some(match time.as_secs() {
            fewer @ ..MOST_SECONDS => fewer,
            _ => MOST_SECONDS,
        })
    }

    /// The directive `text` writes, its name in any case.
    fn read(text: &str) -> Option<Self> {
        let (name, seconds) = match text.split_once('=') {
            Some((name, seconds)) => (name, Some(self::seconds(seconds)?)),
            None => (text, None),
        };
        let name = name.to_ascii_lowercase();
        Some(match (name.as_str(), seconds) {
            ("public", None) => Self::Public,
            ("private", None) => Self::Private,
            (NO_STORE, None) => Self::NoStore,
            ("no-cache", None) => Self::NoCache,
            ("no-transform", None) => Self::NoTransform,
            ("must-revalidate", None) => Self::MustRevalidate,
            ("proxy-revalidate", None) => Self::ProxyRevalidate,
            (MUST_UNDERSTAND, None) => Self::MustUnderstand,
            ("immutable", None) => Self::Immutable,
            ("max-age", Some(time)) => Self::MaxAge(time),
            ("s-maxage", Some(time)) => Self::SharedMaxAge(time),
            ("stale-while-revalidate", Some(time)) => Self::StaleWhileRevalidate(time),
            ("stale-if-error", Some(time)) => Self::StaleIfError(time),
            _ => return None,
        })
    }
}

/// The time the digits of `text` name, as many as there are: one past what
/// a number holds is [`MOST_SECONDS`].
fn seconds(text: &str) -> Option<Duration> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let seconds = text.parse().unwrap_or(MOST_SECONDS);
    Some(Duration::from_secs(seconds.min(MOST_SECONDS)))
}

/// Its name, and `=` and its seconds where it names a time.
impl fmt::Display for CacheDirective {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())?;
        match self.seconds() {
            Some(seconds) => write!(f, "={seconds}"),
            None => Ok(()),
        }
    }
}

/// A `Cache-Control` of an answer: what it tells each cache on its way,
/// each directive once and none contradicting another.
///
/// Its `Display` is the header's value, its directives in the order they
/// were given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheControl(Vec<CacheDirective>);

impl CacheControl {
    /// The answer's `directives`.
    ///
    /// # Errors
    ///
    /// [`CacheControlError::Empty`] where there are none,
    /// [`CacheControlError::Repeated`] where one is given twice, and
    /// [`CacheControlError::Contradiction`] where two say opposite things,
    /// as [`CONTRADICTIONS`] lists them.
    pub fn new(
        directives: impl IntoIterator<Item = CacheDirective>,
    ) -> Result<Self, CacheControlError> {
        let directives: Vec<CacheDirective> = directives.into_iter().collect();
        let mut names: Vec<&'static str> = Vec::with_capacity(directives.len());
        for name in directives.iter().map(|directive| directive.name()) {
            if names.contains(&name) {
                return Err(CacheControlError::Repeated { name });
            }
            names.push(name);
        }
        if names.is_empty() {
            return Err(CacheControlError::Empty);
        }
        let held = |name: &str| names.contains(&name);
        let lifted = held(MUST_UNDERSTAND);
        let opposed = CONTRADICTIONS.into_iter().find(|(one, other)| {
            let of_no_store = *one == NO_STORE || *other == NO_STORE;
            held(one) && held(other) && !(lifted && of_no_store)
        });
        match opposed {
            Some((one, other)) => Err(CacheControlError::Contradiction { one, other }),
            None => Ok(Self(directives)),
        }
    }

    /// `private, no-store`: the answer is its one client's, and no cache
    /// keeps it. It is what an answer to someone who signed in says unless
    /// its writer knows better.
    #[must_use]
    pub fn unkept() -> Self {
        Self(vec![CacheDirective::Private, CacheDirective::NoStore])
    }

    /// The `Cache-Control` whose value is `text`, several lines of it
    /// joined with commas: what [`new`](Self::new) makes, with its names in
    /// any case and space around each directive.
    ///
    /// Nothing where it is not one of those: a directive this crate does
    /// not name, one said twice, two that contradict or a `private` of some
    /// fields alone. Whoever has to know what a cache does with it then
    /// takes it to say the least careful thing it could.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        let directives = text
            .split(',')
            .map(|member| CacheDirective::read(member.trim_matches([' ', '\t'])))
            .collect::<Option<Vec<_>>>()?;
        Self::new(directives).ok()
    }

    /// Its directives, in the order they were given.
    #[must_use]
    pub fn directives(&self) -> &[CacheDirective] {
        &self.0
    }

    /// Whether it holds the directive `name`, whatever time that names.
    #[must_use]
    pub fn holds(&self, name: &str) -> bool {
        self.0.iter().any(|directive| directive.name() == name)
    }

    /// The same, kept by no cache that several clients share: `private`
    /// first, and without what is said to such a cache alone. What it says
    /// to its one client's own cache stays.
    ///
    /// It is what an answer that is one client's by what it carries, such
    /// as a `Set-Cookie`, says whatever its writer said.
    #[must_use]
    pub fn unshared(&self) -> Self {
        if self.holds(CacheDirective::Private.name()) {
            return self.clone();
        }
        let own = self.0.iter().copied();
        let own = own.filter(|directive| !SHARED.contains(&directive.name()));
        Self([CacheDirective::Private].into_iter().chain(own).collect())
    }
}

impl fmt::Display for CacheControl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let written: Vec<String> = self.0.iter().map(ToString::to_string).collect();
        f.write_str(&written.join(", "))
    }
}

/// Why directives are no [`CacheControl`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CacheControlError {
    /// There are none.
    Empty,
    /// One is given twice.
    Repeated {
        /// Its name.
        name: &'static str,
    },
    /// Two say opposite things.
    Contradiction {
        /// The name of one.
        one: &'static str,
        /// The name of the other.
        other: &'static str,
    },
}

impl CacheControlError {
    /// The error's kind, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Repeated { .. } => "repeated",
            Self::Contradiction { .. } => "contradiction",
        }
    }
}

impl CacheControlError {
    /// What it says, with its id, for whoever puts it into another language.
    #[must_use]
    pub fn message(self) -> Sentence<'static> {
        match self {
            Self::Empty => messages::cache_control_empty(),
            Self::Repeated { name } => messages::cache_control_repeated(name),
            Self::Contradiction { one, other } => messages::cache_control_contradiction(one, other),
        }
    }
}

lunarlight_said::says!(CacheControlError);

impl std::error::Error for CacheControlError {}

#[cfg(test)]
mod tests;
