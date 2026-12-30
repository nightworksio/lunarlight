//! What an application holds for its collector, its tracer's spans and its
//! logger's records, sent through a client once it has answered, as its host
//! lets it.

use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use lunarlight_http::Http;
use lunarlight_moth::{After, Then};
use lunarlight_port::Boxed;
use lunarlight_trace::{Logger, Tracer};

/// What holds records in a queue of a bounded length until they are sent.
pub(crate) trait Holding: Clone + Send + Sync + 'static {
    /// How many it holds.
    fn pending(&self) -> usize;

    /// Whether what it holds is due to be sent.
    fn due(&self) -> bool;

    /// Sends what it holds through `http`. What failed, or was cut where
    /// the host stopped first, is counted in its counts, which is where a
    /// send's outcome is read.
    fn send<H: Http>(&self, http: &H) -> impl Future<Output = ()> + Send;
}

impl Holding for Tracer {
    fn pending(&self) -> usize {
        Self::pending(self)
    }

    fn due(&self) -> bool {
        Self::due(self)
    }

    async fn send<H: Http>(&self, http: &H) {
        self.flush(http).await.ok();
    }
}

impl Holding for Logger {
    fn pending(&self) -> usize {
        Self::pending(self)
    }

    fn due(&self) -> bool {
        Self::due(self)
    }

    async fn send<H: Http>(&self, http: &H) {
        self.flush(http).await.ok();
    }
}

/// What sends what `S` holds through `http` after its application has
/// answered: all of it where the host may stop once it is done, and
/// otherwise what is due: a whole batch, half of the bytes that may be
/// held, or one whose oldest record has waited its most.
///
/// One send at a time is under way where the host goes on, so a host that
/// asks again before the collector has answered does not send what the
/// one under way is sending; one that may stop sends what is held at once,
/// as it may never ask again.
pub(crate) struct Sending<S, H> {
    held: S,
    http: Arc<H>,
    /// Whether a send is under way.
    busy: Arc<AtomicBool>,
}

impl<S, H> Sending<S, H> {
    /// What sends what `held` holds through `http`.
    pub(crate) fn new(held: S, http: H) -> Self {
        Self {
            held,
            http: Arc::new(http),
            busy: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl<S: Holding, H: Http + Send + 'static> After for Sending<S, H> {
    fn after(&self, then: Then) -> Option<Boxed<'static, ()>> {
        let stops = then == Then::Stops;
        if stops {
            if self.held.pending() == 0 {
                return None;
            }
        } else if !self.held.due() || self.busy.swap(true, Ordering::AcqRel) {
            return None;
        }
        let under_way = (!stops).then(|| UnderWay(Arc::clone(&self.busy)));
        let (held, http) = (self.held.clone(), Arc::clone(&self.http));
        Some(Box::pin(async move {
            held.send(&*http).await;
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
