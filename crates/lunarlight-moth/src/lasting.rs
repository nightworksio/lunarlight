//! What keeps a host at a request's work once its client went away.

use std::fmt;
#[cfg(any(feature = "idempotency", test))]
use std::future::poll_fn;
#[cfg(any(feature = "idempotency", test))]
use std::sync::{Arc, Mutex, PoisonError};
#[cfg(any(feature = "idempotency", test))]
use std::task::{Poll, Waker};

use lunarlight_port::Boxed;

/// What a host does with a future that lasts as long as work does: wait for it.
#[cfg(any(feature = "idempotency", test))]
type Wait = Arc<dyn Fn(Boxed<'static, ()>) + Send + Sync>;

/// What a host whose platform cuts a request's work as its client goes away puts
/// beside the request, before it hands it over with
/// [`App::answer_from`](crate::App::answer_from), so that the work that is to go on
/// does.
///
/// It is called for work that goes on without its client and for no other: a request
/// that names an `Idempotency-Key`, of a group held to an `Idempotent` that is
/// `finishing`. It is handed a future before anything of the work is done, which is
/// over as the work is, and the host waits for that where its platform lets it: with
/// `waitUntil`, for a Worker. It may be called more than once for a request that waits
/// for another.
///
/// The future does none of the work, so a host that lets go of the answer itself needs
/// none of this, nor does one that holds its answers whatever becomes of their clients.
/// An application built without the `idempotency` feature has no such work, so there
/// nothing is called.
///
/// ```
/// use std::sync::{Arc, Mutex};
///
/// use http::Request;
/// use lunarlight_moth::Lasting;
///
/// let waited = Arc::new(Mutex::new(Vec::new()));
/// let waits = Arc::clone(&waited);
/// let mut request = Request::new(Vec::<u8>::new());
/// request.extensions_mut().insert(Lasting::new(move |work| {
///     if let Ok(mut waits) = waits.lock() {
///         waits.push(work);
///     }
/// }));
/// # drop(request);
/// ```
#[derive(Clone)]
pub struct Lasting(#[cfg(any(feature = "idempotency", test))] Wait);

impl Lasting {
    /// What has `wait` wait for each future it is handed.
    #[must_use]
    pub fn new(wait: impl Fn(Boxed<'static, ()>) + Send + Sync + 'static) -> Self {
        #[cfg(any(feature = "idempotency", test))]
        let made = Self(Arc::new(wait));
        #[cfg(not(any(feature = "idempotency", test)))]
        let made = {
            drop(wait);
            Self()
        };
        made
    }

    /// Has the host wait until what this answers is dropped.
    #[cfg(any(feature = "idempotency", test))]
    pub(crate) fn lasts(&self) -> Lasts {
        let over = Arc::new(Mutex::new(Over::default()));
        let waited = Arc::clone(&over);
        (self.0)(Box::pin(poll_fn(move |context| {
            let mut over = waited.lock().unwrap_or_else(PoisonError::into_inner);
            if over.is {
                return Poll::Ready(());
            }
            over.waker = Some(context.waker().clone());
            Poll::Pending
        })));
        Lasts(over)
    }
}

/// That it is there alone.
impl fmt::Debug for Lasting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Lasting").finish_non_exhaustive()
    }
}

/// Whether the work is over, and what waits for that.
#[cfg(any(feature = "idempotency", test))]
#[derive(Default)]
struct Over {
    is: bool,
    waker: Option<Waker>,
}

/// Work a host waits for, which is over as this is dropped.
#[cfg(any(feature = "idempotency", test))]
pub(crate) struct Lasts(Arc<Mutex<Over>>);

#[cfg(any(feature = "idempotency", test))]
impl Drop for Lasts {
    fn drop(&mut self) {
        let waker = {
            let mut over = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            over.is = true;
            over.waker.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_testkit::{Counted, poll_with};

    use super::*;

    #[test]
    fn a_host_waits_until_the_work_is_over() {
        let waited = Arc::new(Mutex::new(Vec::new()));
        let waits = Arc::clone(&waited);
        let lasting = Lasting::new(move |work| waits.lock().unwrap().push(work));
        assert_eq!(format!("{lasting:?}"), "Lasting { .. }");
        let (lasts, over) = (lasting.lasts(), lasting.lasts());
        drop(over);
        let mut waited = std::mem::take(&mut *waited.lock().unwrap());
        let (counted, waker) = Counted::waker();
        assert!(poll_with(waited[0].as_mut(), &waker).is_pending());
        assert!(poll_with(waited[1].as_mut(), &waker).is_ready());
        assert_eq!(counted.woken(), 0);
        drop(lasts);
        assert_eq!(counted.woken(), 1);
        assert!(poll_with(waited[0].as_mut(), &waker).is_ready());
    }
}
