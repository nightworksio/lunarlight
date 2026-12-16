//! `Lunarlight\Http\Jar`, which keeps the cookies answers set and offers
//! them back to the requests they belong to, within bounds and until they
//! expire, and `Scope`, which requests those are.
//!
//! A jar holds sessions, so a dump shows how many cookies it holds and
//! nothing of them, and the `Cookie` header it writes is a `SecretText`.
//! It is told the time by the clock it was given, the extension's own or
//! PSR-20's, each time it keeps, offers or counts its cookies; the crate's
//! jar reads that moment through a clock of its own, set before each call.
//! A jar handed to a `Session` is that session's: it keeps the cookies the
//! session's answers set, and the jar's own calls read the same ones.

use std::cell::{Cell, Ref, RefCell};
use std::num::NonZeroUsize;
use std::rc::Rc;

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use jiff::Timestamp;
use lunarlight_http::jar;

use super::refusal::Refusal as _;
use super::refusal::{Kind, kinds};
use super::{JarError, SetCookie, held, secret_text, text_of};
use crate::secret::SecretText;
use crate::{failure, number, time};

kinds!(
    /// Which requests a cookie is sent with.
    Scope = "Lunarlight\\Http\\Scope", default Origin, [
        /// Those to the scheme, host and port that set it, and no other: a
        /// `Domain` widens nothing.
        Origin = "Origin": "origin",
        /// Those RFC 6265 sends it with: to the host that set it on any
        /// port and over either scheme, or to the domain its `Domain`
        /// names and every host under it.
        Host = "Host": "host",
    ]
);

impl Scope {
    /// The crate's case this one is.
    const fn read(self) -> jar::Scope {
        match self {
            Self::Origin => jar::Scope::Origin,
            Self::Host => jar::Scope::Host,
        }
    }

    /// The case the crate's is.
    const fn of_read(read: jar::Scope) -> Self {
        match read {
            jar::Scope::Origin => Self::Origin,
            jar::Scope::Host => Self::Host,
        }
    }
}

thread_local! {
    /// The moment the jar's call on this thread was told, which the
    /// crate's jar reads as its clock's.
    static TOLD: Cell<Timestamp> = const { Cell::new(Timestamp::UNIX_EPOCH) };
}

/// The clock the crate's jar reads: the moment PHP's clock told just
/// before the call.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Told;

impl lunarlight_clock::Clock for Told {
    fn now(&self) -> Timestamp {
        TOLD.with(Cell::get)
    }
}

/// A cookie jar. By default each cookie is held to the scheme, host and
/// port that set it, so services on one address are handed none of each
/// other's sessions; `Scope::Host` keeps them as RFC 6265 does. Either way
/// a cookie is checked as RFC 6265bis checks one, lives as its `Max-Age`
/// or `Expires` says and never past 400 days, and is held to so many for
/// one origin and in all, the one used longest ago going first.
#[php_class]
#[php(name = "Lunarlight\\Http\\Jar")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Default)]
pub struct Jar {
    kept: RefCell<Keeping>,
    clock: Option<Zval>,
}

/// Where a jar's cookies are: in the jar, or in the session it was handed
/// to, which keeps the crate's jar.
#[derive(Default)]
enum Keeping {
    /// None: PHP made the jar with no constructor, which it never does.
    #[default]
    Unmade,
    /// The jar's own.
    Own(jar::Jar<Told>),
    /// The session's.
    Session(Rc<lunarlight_http::Session<Told>>),
}

impl Keeping {
    /// The crate's jar, where there is one.
    fn jar(&self) -> Option<&jar::Jar<Told>> {
        match self {
            Self::Unmade => None,
            Self::Own(jar) => Some(jar),
            Self::Session(session) => Some(session.jar()),
        }
    }
}

#[php_impl]
impl Jar {
    /// The most cookies kept for one origin, or one domain by host, unless
    /// the jar is told otherwise.
    const PER_KEY: i64 = 50;

    /// The most cookies kept in all, unless the jar is told otherwise.
    const TOTAL: i64 = 3000;

    /// A jar told the time by `clock`, a `Lunarlight\Clock\Clock` or a
    /// PSR-20 `ClockInterface`, or PHP's own where it is left out, keeping
    /// cookies by `scope`, at most `per_key` for one origin and `total` in
    /// all, and refusing a `Domain` that is one of `public_suffixes` or has
    /// one label.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `clock` is no clock or a suffix no text, and a
    /// `ValueError` where a count is below 1.
    #[php(defaults(scope = Scope::Origin, per_key = 50, total = 3000))]
    pub fn __construct(
        clock: Option<&Zval>,
        scope: Scope,
        per_key: i64,
        total: i64,
        public_suffixes: Option<&ZendHashTable>,
    ) -> PhpResult<Self> {
        let clock = clock.filter(|clock| !clock.is_null());
        if clock.is_some() {
            // A clock that is none is refused when the jar is made, not
            // when it is first asked.
            time::told(clock)?;
        }
        let suffixes = public_suffixes
            .into_iter()
            .flat_map(ZendHashTable::values)
            .map(text_of)
            .collect::<PhpResult<Vec<_>>>()?;
        let jar = jar::Jar::new(Told)
            .scope(scope.read())
            .limits(at_least_one(per_key)?, at_least_one(total)?)
            .public_suffixes(suffixes);
        Ok(Self {
            kept: RefCell::new(Keeping::Own(jar)),
            clock: clock.map(Zval::shallow_clone),
        })
    }

    /// How it keeps cookies.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_kept_by(&self) -> PhpResult<Scope> {
        Ok(Scope::of_read(self.kept()?.kept_by()))
    }

    /// Keeps `cookie`, as the answer to a request to `url` set it.
    ///
    /// # Errors
    ///
    /// A `JarError` naming why it is not kept, and what the clock throws.
    #[php(sensitive(url))]
    pub fn set(&self, url: &str, cookie: &SetCookie) -> PhpResult<()> {
        let jar = self.told()?;
        jar.set(url, held(cookie.0.as_ref())?)
            .map_err(JarError::thrown)
    }

    /// The `Cookie` header of a request to `url`, or `null` where it
    /// carries none: the cookies it belongs to, the longest path first.
    ///
    /// # Errors
    ///
    /// What the clock throws.
    #[php(sensitive(url))]
    pub fn header(&self, url: &str) -> PhpResult<Option<SecretText>> {
        Ok(self.told()?.header(url).map(secret_text))
    }

    /// How many cookies it holds that have not expired.
    ///
    /// # Errors
    ///
    /// What the clock throws.
    pub fn count(&self) -> PhpResult<i64> {
        Ok(number::whole(self.told()?.len()))
    }

    /// Lets go of every cookie it holds.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    pub fn clear(&self) -> PhpResult<()> {
        self.kept()?.clear();
        Ok(())
    }

    /// What a dump shows of it: how it keeps cookies, and nothing of them.
    ///
    /// # Errors
    ///
    /// As `clear()`, and memory for the array.
    pub fn __debug_info(&self) -> PhpResult<ZBox<ZendHashTable>> {
        let mut shown = ZendHashTable::new();
        shown.insert("kept_by", Scope::of_read(self.kept()?.kept_by()).value())?;
        Ok(shown)
    }
}

impl Jar {
    /// The jar, told the time its clock tells now.
    ///
    /// # Errors
    ///
    /// What `time::told()` refuses, and an `Error` where PHP made it with
    /// no constructor.
    pub(crate) fn told(&self) -> PhpResult<Ref<'_, jar::Jar<Told>>> {
        // The clock is PHP's, and may call back into the jar, so it is asked
        // before the jar is borrowed.
        tell(self.clock.as_ref())?;
        self.kept()
    }

    /// The crate's jar, wherever it is kept.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor.
    fn kept(&self) -> PhpResult<Ref<'_, jar::Jar<Told>>> {
        Ref::filter_map(self.kept.borrow(), Keeping::jar)
            .map_err(|_| crate::thrown::unmade_object())
    }

    /// The session `open` opens over the crate's jar, which is the
    /// session's from then on, and the clock the jar is told the time by.
    ///
    /// # Errors
    ///
    /// A `ValueError` where the jar is a session's already, or is being
    /// read, as it is by a clock that opens a session over the jar it tells
    /// the time, and an `Error` where PHP made it with no constructor.
    pub(crate) fn opened(
        &self,
        open: impl FnOnce(jar::Jar<Told>) -> lunarlight_http::Session<Told>,
    ) -> PhpResult<(Rc<lunarlight_http::Session<Told>>, Option<Zval>)> {
        let mut kept = self
            .kept
            .try_borrow_mut()
            .map_err(|_| failure::value_error("a jar that is being read opens no session"))?;
        let session = match std::mem::take(&mut *kept) {
            Keeping::Own(jar) => Rc::new(open(jar)),
            Keeping::Session(session) => {
                *kept = Keeping::Session(session);
                return Err(failure::value_error(
                    "a jar keeps the cookies of one session",
                ));
            }
            Keeping::Unmade => return Err(crate::thrown::unmade_object()),
        };
        *kept = Keeping::Session(Rc::clone(&session));
        Ok((session, self.clock.as_ref().map(Zval::shallow_clone)))
    }
}

/// Sets the moment the crate's jar reads to the one `clock` tells now.
///
/// # Errors
///
/// What `time::told()` refuses.
pub(crate) fn tell(clock: Option<&Zval>) -> PhpResult<()> {
    let now = time::told(clock)?;
    TOLD.with(|told| told.set(now));
    Ok(())
}

/// `count`, a bound PHP set, which is at least 1.
///
/// # Errors
///
/// A `ValueError` where it is below 1.
fn at_least_one(count: i64) -> PhpResult<NonZeroUsize> {
    usize::try_from(count)
        .ok()
        .and_then(NonZeroUsize::new)
        .ok_or_else(|| failure::value_error("a jar holds at least 1 cookie"))
}
