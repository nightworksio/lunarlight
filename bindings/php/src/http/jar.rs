//! `Lunarlight\Http\Jar`, which keeps the cookies answers set and offers
//! them back to the requests they belong to, within bounds and until they
//! expire, and `Scope`, which requests those are.
//!
//! A jar holds sessions, so a dump shows how it keeps cookies and nothing
//! of them, not even how many, which only its clock can say, and the
//! `Cookie` header it writes is a `SecretText`.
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
    Scope = "Lunarlight\\Http\\Scope", default Origin, into_and_from jar::Scope, [
        /// Those to the scheme, host and port that set it, and no other: a
        /// `Domain` widens nothing.
        Origin = "Origin": "origin",
        /// Those RFC 6265 sends it with: to the host that set it on any
        /// port and over either scheme, or to the domain its `Domain`
        /// names and every host under it.
        Host = "Host": "host",
    ]
);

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
    /// None where PHP made the jar with no constructor, which it never
    /// does, and for the moment a session is opened over it.
    kept: RefCell<Option<Keeping>>,
    clock: Option<Zval>,
}

/// Where a jar's cookies are: in the jar, or in the session it was handed
/// to, which keeps the crate's jar.
enum Keeping {
    /// The jar's own.
    Own(Box<jar::Jar<Told>>),
    /// The session's.
    Session(Rc<lunarlight_http::Session<Told>>),
}

impl Keeping {
    /// The crate's jar.
    fn jar(&self) -> &jar::Jar<Told> {
        match self {
            Self::Own(jar) => jar,
            Self::Session(session) => session.jar(),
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
    /// cookies by `scope`, at most `perKey` for one origin and `total` in
    /// all, and refusing a `Domain` that has one label or that the rules
    /// make a public suffix: those of the Public Suffix List the extension
    /// carries where `publicSuffixList` is true, and `publicSuffixes`,
    /// each a line of the list as its file writes it, a name, a `*.`
    /// wildcard or a `!` exception, with comments and blank lines skipped
    /// and a name in Unicode matched by its A-label. A jar that keeps
    /// cookies by host takes the list: without it a `Domain` of `co.uk` is
    /// sent to every site under `co.uk`.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `clock` is no clock or a suffix no text, and a
    /// `ValueError` where a count is below 1.
    #[php(defaults(scope = Scope::Origin, perKey = 50, total = 3000, publicSuffixList = false))]
    pub fn __construct(
        clock: Option<&Zval>,
        scope: Scope,
        perKey: i64,
        total: i64,
        publicSuffixes: Option<&ZendHashTable>,
        publicSuffixList: bool,
    ) -> Result<Self, PhpException> {
        let clock = clock.filter(|clock| !clock.is_null());
        if clock.is_some() {
            // A clock that is none is refused when the jar is made, not
            // when it is first asked.
            time::told(clock)?;
        }
        let suffixes = publicSuffixes
            .into_iter()
            .flat_map(ZendHashTable::values)
            .map(text_of)
            .collect::<Result<Vec<_>, PhpException>>()?;
        let jar = jar::Jar::new(Told)
            .scope(scope.read())
            .limits(at_least_one(perKey)?, at_least_one(total)?);
        let jar = if publicSuffixList {
            jar.public_suffix_list()
        } else {
            jar
        };
        let jar = jar.public_suffixes(suffixes);
        Ok(Self {
            kept: RefCell::new(Some(Keeping::Own(Box::new(jar)))),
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
    pub fn get_kept_by(&self) -> Result<Scope, PhpException> {
        Ok(Scope::of_read(self.kept()?.kept_by()))
    }

    /// Keeps `cookie`, as the answer to a request to `url` set it.
    ///
    /// # Errors
    ///
    /// A `JarError` naming why it is not kept, and what the clock throws.
    #[php(sensitive(url))]
    pub fn set(&self, url: &str, cookie: &SetCookie) -> Result<(), PhpException> {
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
    pub fn header(&self, url: &str) -> Result<Option<SecretText>, PhpException> {
        Ok(self.told()?.header(url).map(secret_text))
    }

    /// How many cookies it holds that have not expired.
    ///
    /// # Errors
    ///
    /// What the clock throws.
    pub fn count(&self) -> Result<i64, PhpException> {
        Ok(number::whole(self.told()?.len()))
    }

    /// Lets go of every cookie it holds.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    pub fn clear(&self) -> Result<(), PhpException> {
        self.kept()?.clear();
        Ok(())
    }

    /// What a dump shows of it: how it keeps cookies, and nothing of them.
    ///
    /// # Errors
    ///
    /// As `clear()`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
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
    pub(crate) fn told(&self) -> Result<Ref<'_, jar::Jar<Told>>, PhpException> {
        // The clock is PHP's, and may call back into the jar, so it is asked
        // before the jar is borrowed.
        tell(self.clock.as_ref())?;
        self.kept()
    }

    /// The crate's jar, wherever it is kept.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    fn kept(&self) -> Result<Ref<'_, jar::Jar<Told>>, PhpException> {
        let kept = Ref::filter_map(self.kept.borrow(), |kept| kept.as_ref().map(Keeping::jar));
        kept.ok().ok_or_else(crate::thrown::unmade_object)
    }

    /// The session `open` opens over the crate's jar, which is the
    /// session's from then on, and the clock the jar is told the time by.
    ///
    /// # Errors
    ///
    /// A `ValueError` where the jar is a session's already, and an `Error`
    /// where PHP made it with no constructor. A jar is never read while
    /// PHP runs, as its clock is told before it is borrowed.
    pub(crate) fn opened(
        &self,
        open: impl FnOnce(jar::Jar<Told>) -> lunarlight_http::Session<Told>,
    ) -> Result<(Rc<lunarlight_http::Session<Told>>, Option<Zval>), PhpException> {
        let kept = self.kept.try_borrow_mut().ok();
        let read = "a jar that is being read opens no session";
        let mut kept = kept.ok_or(read).map_err(failure::value_error)?;
        let session = match kept.take().ok_or_else(crate::thrown::unmade_object)? {
            Keeping::Own(jar) => Rc::new(open(*jar)),
            Keeping::Session(session) => {
                *kept = Some(Keeping::Session(session));
                return Err(failure::value_error(
                    "a jar keeps the cookies of one session",
                ));
            }
        };
        *kept = Some(Keeping::Session(Rc::clone(&session)));
        Ok((session, self.clock.as_ref().map(Zval::shallow_clone)))
    }
}

/// Sets the moment the crate's jar reads to the one `clock` tells now.
///
/// # Errors
///
/// What `time::told()` refuses.
pub(crate) fn tell(clock: Option<&Zval>) -> Result<(), PhpException> {
    let now = time::told(clock)?;
    TOLD.with(|told| told.set(now));
    Ok(())
}

/// `count`, a bound PHP set, which is at least 1.
///
/// # Errors
///
/// A `ValueError` where it is below 1.
fn at_least_one(count: i64) -> Result<NonZeroUsize, PhpException> {
    usize::try_from(count)
        .ok()
        .and_then(NonZeroUsize::new)
        .ok_or_else(|| failure::value_error("a jar holds at least 1 cookie"))
}
