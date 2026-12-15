//! A tracer's spans sent through a client once its application has
//! answered, as its host lets it.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use lunarlight_http::{Boxed, Http};
use lunarlight_moth::{After, Then};

use lunarlight_trace::Tracer;

/// What sends a tracer's spans through `http` after its application has
/// answered: what is held where the host may stop once it is done, and
/// otherwise what is due, a whole batch or one whose oldest span has
/// waited its most.
///
/// One send at a time is under way where the host goes on, so a host that
/// asks again before the collector has answered does not send what the
/// one under way is sending; one that may stop sends what is held at once,
/// as it may never ask again.
pub(crate) struct Sending<H> {
    tracer: Tracer,
    http: Arc<H>,
    /// Whether a send is under way.
    busy: Arc<AtomicBool>,
}

impl<H> Sending<H> {
    /// What sends `tracer`'s spans through `http`.
    pub(crate) fn new(tracer: Tracer, http: H) -> Self {
        Self {
            tracer,
            http: Arc::new(http),
            busy: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl<H: Http + Send + 'static> After for Sending<H> {
    fn after(&self, then: Then) -> Option<Boxed<'static, ()>> {
        let stops = then == Then::Stops;
        if stops {
            if self.tracer.pending() == 0 {
                return None;
            }
        } else if !self.tracer.due() || self.busy.swap(true, Ordering::AcqRel) {
            return None;
        }
        let under_way = (!stops).then(|| UnderWay(Arc::clone(&self.busy)));
        let (tracer, http) = (self.tracer.clone(), Arc::clone(&self.http));
        Some(Box::pin(async move {
            // What failed, or was cut where the host stopped first, is
            // counted in the tracer's counts, which is where a send's
            // outcome is read.
            tracer.flush(&*http).await.ok();
            drop(under_way);
        }))
    }
}

/// A send under way, which is done once this is dropped, whether the send
/// ended or was cut.
struct UnderWay(Arc<AtomicBool>);

impl Drop for UnderWay {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests;
