//! `Lunarlight\Http\Session`: a session with a service, held across the
//! flows sent through it, opened once and again where the service ends it.
//!
//! A session's cookies are kept in the jar it is opened over, and a token
//! it rides in is held as a secret; a dump shows how it is opened and
//! carried and whether it is open, and nothing it holds. Its jar is told
//! the time by the jar's own clock before each step of a flow.
//!
//! A token it rides in is bound to the host it was read from, or to the
//! hosts a `Bound` names, so a flow that asks for another host is refused
//! as unsendable rather than sent with it.

use std::cell::RefCell;
use std::rc::Rc;

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::gc::{GcRoots, GcTrace};
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_http::jar::Jar as Kept;

use super::flow::{self, Asked, Flow};
use super::jar::{Told, tell};
use super::{Jar, Request, held, status_of};
use crate::secret::Bound;
use crate::thrown::made_by_factories;

/// A session, opened by signing in, a `POST` whose answer sets it, or
/// handed over in a header of the answer that refuses a request, and
/// carried in cookies or in a header. A request refused with the status
/// that ends it opens it again and is sent once more. Only the extension
/// makes one, by `signingIn()` or `handed()`.
#[php_class]
#[php(name = "Lunarlight\\Http\\Session")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Session(Option<Opened>);

/// A session the extension opened, the clock its jar is told the time by,
/// and how it was opened, which a dump shows.
struct Opened {
    session: Rc<lunarlight_http::Session<Told>>,
    clock: Option<Zval>,
    opening: &'static str,
    carried: Option<String>,
    refused: u16,
}

// SAFETY: an opened session owns its clock, the one value of PHP's it
// keeps, and reports it once, without interior mutability: it is set as the
// session is opened and never changed. So PHP's cycle collector sees a
// clock that keeps the session, as it sees the jar's.
unsafe impl GcTrace for Opened {
    unsafe fn gc_trace(&self, roots: &mut GcRoots) {
        // SAFETY: the clock is this session's own, reported this once.
        unsafe { self.clock.gc_trace(roots) };
    }
}

#[php_impl]
impl Session {
    /// The status that ends a session signed in to, unless it is told
    /// otherwise.
    const SIGNED_OUT: i64 = 401;

    /// The status of the answer that hands a session over, unless it is
    /// told otherwise.
    const HANDED: i64 = 409;

    /// A session opened by sending `signIn`, whose answer sets it, over
    /// `jar`, which keeps its cookies from then on; carried in cookies, or
    /// in the header `carriedIn`, which the answer that signs in names it
    /// in, and ended by an answer of `refusedWith`, 401 where it is left
    /// out. A token in `carried_in` goes to the host of `sign_in` alone, or
    /// to those of `hosts` where it is given, for a service that answers at
    /// several.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `jar` keeps another session's cookies or
    /// `refusedWith` is no status, and an `Error` where PHP made `jar` or
    /// `signIn` with no constructor, which it never does.
    pub fn signing_in(
        jar: &Jar,
        signIn: &Request,
        carriedIn: Option<&str>,
        refusedWith: Option<i64>,
        hosts: Option<&Bound>,
    ) -> Result<Self, PhpException> {
        let signIn = held(signIn.0.as_ref())?.clone();
        let refused = refusedWith.map(status_of).transpose()?;
        let refused = refused.unwrap_or(lunarlight_http::session::SIGNED_OUT);
        let (session, clock) = jar.opened(|jar: Kept<Told>| {
            let session = lunarlight_http::Session::signing_in(jar, signIn);
            let session = match carriedIn {
                Some(header) => session.carried_in(header),
                None => session,
            };
            let session = session.refused_with(refused);
            match hosts {
                Some(hosts) => session.for_hosts(hosts.0.clone()),
                None => session,
            }
        })?;
        Ok(Self(Some(Opened {
            session,
            clock,
            opening: "sign_in",
            carried: carriedIn.map(str::to_owned),
            refused,
        })))
    }

    /// A session handed over in the header `header` of the answer that
    /// refuses a request, by the status `refusedWith`, 409 where it is left
    /// out, and carried back in that header, over `jar`. It is taken from,
    /// and carried to, the host that first handed it alone, or those of
    /// `hosts` where it is given.
    ///
    /// # Errors
    ///
    /// As `signingIn()`.
    pub fn handed(
        jar: &Jar,
        header: &str,
        refusedWith: Option<i64>,
        hosts: Option<&Bound>,
    ) -> Result<Self, PhpException> {
        let refused = refusedWith.map(status_of).transpose()?;
        let refused = refused.unwrap_or(lunarlight_http::session::HANDED);
        let (session, clock) = jar.opened(|jar: Kept<Told>| {
            let session = lunarlight_http::Session::handed(jar, header).refused_with(refused);
            match hosts {
                Some(hosts) => session.for_hosts(hosts.0.clone()),
                None => session,
            }
        })?;
        Ok(Self(Some(Opened {
            session,
            clock,
            opening: "handed",
            carried: Some(header.to_owned()),
            refused,
        })))
    }

    /// Whether it is open: signed in to or handed over, and not ended
    /// since.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    pub fn is_open(&self) -> Result<bool, PhpException> {
        Ok(held(self.0.as_ref())?.session.is_open())
    }

    /// Ends it here: the token it rides in is let go of, and the cookies
    /// its sign-in set, so the next flow opens it again.
    ///
    /// # Errors
    ///
    /// As `isOpen()`, and what the jar's clock throws.
    pub fn forget(&self) -> Result<(), PhpException> {
        let opened = held(self.0.as_ref())?;
        tell(opened.clock.as_ref())?;
        opened.session.forget();
        Ok(())
    }

    /// What `flow` finds, sent through the session: each request it asks
    /// for carries the session, which is opened first where it is not, and
    /// a request refused for a session that ended is sent once more after
    /// it is opened again. Each request is sent by `send`, which answers a
    /// `Response` or throws where nothing did.
    ///
    /// # Errors
    ///
    /// As `isOpen()`; what `flow`, `send` or the jar's clock throws, as it
    /// is; a `TypeError` where `send` is no callable or answers no
    /// `Response`, or `flow` answers no `Request` or `Step`; an `HttpError`
    /// of `unsendable` where a request is one no client sends, which is not
    /// sent; and a `SessionError` where the session is not opened.
    pub fn run(&self, flow: Flow<'_>, send: &Zval) -> Result<Zval, PhpException> {
        let opened = held(self.0.as_ref())?;
        let failed = RefCell::new(None);
        let signed = opened.session.signed(Asked::of(flow, &failed));
        flow::run(signed, &failed, send, || tell(opened.clock.as_ref()))
    }

    /// What a dump shows of it: how it is opened and carried, the status
    /// that ends it and whether it is open.
    ///
    /// # Errors
    ///
    /// As `isOpen()`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let opened = held(self.0.as_ref())?;
        let mut shown = ZendHashTable::new();
        shown.insert("opening", opened.opening)?;
        shown.insert("carried", opened.carried.as_deref().unwrap_or("cookies"))?;
        shown.insert("refused", i64::from(opened.refused))?;
        shown.insert("open", opened.session.is_open())?;
        Ok(shown)
    }
}
