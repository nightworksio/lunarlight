//! A delivery that is its vendor's, and accepting it once.

use std::cell::RefCell;
use std::future::{Future, ready};
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendClassObject, ZendObject, Zval};
use ext_php_rs::zend::ExecutorGlobals;
use jiff::Timestamp;
use lunarlight_webhook::{Refused, Seen, SeenError};
use send_wrapper::SendWrapper;

use super::{refusal, time};
use crate::failure;

/// A delivery that is its vendor's.
#[php_class]
#[php(name = "Lunarlight\\Native\\Webhook\\Verified")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Verified(lunarlight_webhook::Verified);

impl From<lunarlight_webhook::Verified> for Verified {
    fn from(verified: lunarlight_webhook::Verified) -> Self {
        Self(verified)
    }
}

#[php_impl]
impl Verified {
    /// What the vendor proved, as the package's `Proof`.
    ///
    /// # Errors
    ///
    /// An `Error` where the package's `Proof` is not loaded.
    #[php(getter)]
    pub fn get_proof(&self) -> PhpResult<Zval> {
        failure::case("Lunarlight\\Webhook\\Proof", self.0.proof().name())
    }

    /// Which delivery it is, with its vendor's name in front. Nothing where
    /// nothing was signed.
    #[php(getter)]
    pub fn get_id(&self) -> Option<String> {
        self.0.id().map(str::to_owned)
    }

    /// Until when its signed time is accepted, which a store remembers it
    /// for at least. Nothing where no time was signed.
    ///
    /// # Errors
    ///
    /// Whatever PHP throws while it makes the date.
    #[php(getter)]
    pub fn get_until(&self) -> PhpResult<Option<Zval>> {
        self.0.until().map(time::date).transpose()
    }

    /// The delivery, unless `seen` was told of it before. It is remembered
    /// until `until`, and never for less long than its signed time is
    /// accepted.
    ///
    /// # Errors
    ///
    /// The package's `Refused` where the delivery was accepted before, where
    /// nothing says which delivery it is, and where the store does not
    /// answer.
    pub fn once<'a>(
        self_: &'a ZendClassObject<Verified>,
        seen: &ZendObject,
        until: &Zval,
    ) -> PhpResult<&'a ZendClassObject<Verified>> {
        let verified = self_.try_borrow()?.0.clone();
        let asked = time::instant(Some(until))?;
        let given = failure::call("DateTimeImmutable::createFromInterface", vec![until])?;
        let store = Store(SendWrapper::new(Parts {
            seen,
            asked,
            given,
            thrown: RefCell::new(None),
        }));
        // The store answers at once, so the engine's future is ready when it
        // is first asked; one that is not is a store that did not answer.
        let answered = {
            let mut once = pin!(verified.once(&store, asked));
            match once.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
                Poll::Ready(answered) => answered,
                Poll::Pending => Err(Refused::Unkept {
                    reason: SeenError::new("the store did not answer"),
                }),
            }
        };
        match answered {
            Ok(_) => Ok(self_),
            Err(refused) => Err(refusal(&refused, store.thrown())),
        }
    }
}

/// The package's store, as the engine asks one.
///
/// The engine's port is `Sync`, and nothing of PHP's is. PHP calls into the
/// extension on the thread of its request and the engine asks the store only
/// during `once`, on that thread, which the wrapper checks instead of taking
/// it on trust: a store asked from another thread does not answer, and the
/// delivery is refused.
struct Store<'a>(SendWrapper<Parts<'a>>);

/// What a store is asked with, all of it PHP's.
struct Parts<'a> {
    seen: &'a ZendObject,
    /// The instant the caller asked for, and the date it gave it as, which
    /// the store is handed where that is the later one, as the package hands
    /// it.
    asked: Timestamp,
    given: Zval,
    /// What the store threw, kept for the refusal.
    thrown: RefCell<Option<Zval>>,
}

impl Seen for Store<'_> {
    fn insert(
        &self,
        id: &str,
        until: Timestamp,
    ) -> impl Future<Output = Result<bool, SeenError>> + Send {
        ready(self.inserted(id, until))
    }
}

impl Store<'_> {
    /// What the store threw, where it threw and this is the thread it was
    /// asked on.
    fn thrown(&self) -> Option<Zval> {
        self.0.valid().then(|| self.0.thrown.take()).flatten()
    }

    fn inserted(&self, id: &str, until: Timestamp) -> Result<bool, SeenError> {
        if !self.0.valid() {
            return Err(SeenError::new("the store was asked on another thread"));
        }
        self.0.asked(id, until)
    }
}

impl Parts<'_> {
    fn asked(&self, id: &str, until: Timestamp) -> Result<bool, SeenError> {
        let failed = || SeenError::new("the store failed");
        let until = if until == self.asked {
            self.given.shallow_clone()
        } else {
            time::date(until).map_err(|_| failed())?
        };
        let answered = self.seen.try_call_method("insert", vec![&id, &until]);
        if let Some(thrown) = ExecutorGlobals::take_exception() {
            let thrown = thrown.into_zval(false).ok();
            self.thrown.replace(thrown);
            return Err(failed());
        }
        answered
            .ok()
            .and_then(|answer| answer.bool())
            .ok_or_else(failed)
    }
}
