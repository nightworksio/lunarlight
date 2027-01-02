//! Work begun by a key, gone on with where the client it was for went away.

use std::future::{Future, pending};
use std::pin::Pin;
use std::task::{Context, Poll, ready};

use lunarlight_port::Boxed;

use super::Came;
use crate::answer::{Answer, Answered, Outcome};
use crate::lasting::Lasts;
use crate::later::Place;
use crate::log::Logger;
use crate::panics::{Panicked, caught};
use crate::refusal::Refusal;
use crate::wake::Wake;

/// What the work is named in the log where it is left undone.
const NAMED: &str = "a request with an idempotency key whose client went away";

/// An attempt at a request's work, waited for as its client's answer, and left
/// in a place held for it where the client goes away before it is done: a host
/// drops the answer of a client that hung up, and the attempt with it.
pub(super) struct Finishing {
    work: Boxed<'static, Came>,
    /// Where the work is left, until it is done.
    place: Option<Place>,
    /// What its host waits for, until it is done or let go of.
    lasts: Option<Lasts>,
    logger: Logger,
}

impl Finishing {
    /// `attempt`, to be left in `place` where nobody waits for it. A panic of
    /// it ends here, answered and written through `logger` as the pipeline does,
    /// so that none is polled again. `lasts` is what the host waits for it by.
    pub(super) fn new(
        attempt: impl Future<Output = Came> + Send + 'static,
        place: Place,
        lasts: Option<Lasts>,
        logger: Logger,
    ) -> Self {
        let panics = logger.clone();
        let work = async move {
            caught(attempt).await.unwrap_or_else(|panic| {
                panics.error(&panic.line());
                Ok(Refusal::from(Panicked).answer())
            })
        };
        Self {
            work: Box::pin(work),
            place: Some(place),
            lasts,
            logger,
        }
    }
}

impl Future for Finishing {
    type Output = Came;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Came> {
        let came = ready!(self.work.as_mut().poll(context));
        // It is done, so there is nothing to leave or to wait for.
        self.place = None;
        self.lasts = None;
        Poll::Ready(came)
    }
}

impl Drop for Finishing {
    fn drop(&mut self) {
        let Some(place) = self.place.take() else {
            return;
        };
        let work = std::mem::replace(&mut self.work, Box::pin(pending()));
        let logger = self.logger.clone();
        place.leave(
            NAMED,
            async move { woken(work.await) },
            move |undone| async move {
                logger.warning(&format!(
                    "the work of an idempotency key was not finished once its client went away, so its key is held until it ends: {undone}"
                ));
            },
        );
    }
}

/// The job that the answer nobody is sent was to wake, which is run all the
/// same.
fn woken(came: Came) -> Option<Wake> {
    match came {
        Ok(Answered(Outcome::Response(mut response))) => Wake::taken(&mut response),
        _ => None,
    }
}
