//! Work run apart, so that one that panics stops itself and nothing else,
//! and the signal every part of the host stops by.

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

use tokio::sync::watch;
use tokio::task::{JoinError, JoinHandle};

/// What `work` answers, run as a task of its own; nothing where it
/// panicked.
///
/// A scheduled job and a poll of the queues run the application's code,
/// which may panic. Run in the loop that schedules them, one panic would
/// end the loop, and the job would never run again, or no queue be polled,
/// with nothing said. Run apart, the panic ends that run alone. Dropping
/// the answer before it is done stops the work, so a loop that is cut cuts
/// what it runs.
pub(crate) async fn isolated<T: Send + 'static>(
    work: impl Future<Output = T> + Send + 'static,
) -> Option<T> {
    Aborting(tokio::spawn(work)).await.ok()
}

/// A task that is stopped when it is dropped.
struct Aborting<T>(JoinHandle<T>);

impl<T> Future for Aborting<T> {
    type Output = Result<T, JoinError>;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        Pin::new(&mut self.0).poll(context)
    }
}

/// Stopping a task that is done does nothing.
impl<T> Drop for Aborting<T> {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Done once `stop` says the host stops.
///
/// The host keeps the sender until it is done, so a sender that is gone
/// is a host that stopped as well.
pub(crate) async fn stopped(mut stop: watch::Receiver<bool>) {
    stop.wait_for(|stopped| *stopped).await.ok();
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::task::Poll;

    use lunarlight_port::poll_once;

    use super::*;

    /// Work that panics once it was first polled.
    async fn panicking() -> u8 {
        tokio::task::yield_now().await;
        panic!("a job of the test's")
    }

    #[tokio::test]
    async fn work_run_apart_answers_or_says_it_panicked() {
        assert_eq!(isolated(async { 7 }).await, Some(7));
        assert_eq!(isolated(panicking()).await, None);
    }

    #[tokio::test]
    async fn work_whose_answer_is_dropped_is_stopped() {
        let (tell, began) = tokio::sync::oneshot::channel();
        // What the work holds, which is let go of where the work is stopped.
        let finished = Arc::new(());
        let marked = Arc::clone(&finished);
        let mut tell = Some(tell);
        // Work that never ends: it says it began, and how many hold what
        // it holds, and waits.
        let waiting = isolated(std::future::poll_fn(move |_| {
            let _told = tell
                .take()
                .map(|tell| tell.send(Arc::strong_count(&marked)));
            Poll::<()>::Pending
        }));
        let mut waiting = Box::pin(waiting);
        assert!(poll_once(waiting.as_mut()).is_pending());
        assert_eq!(began.await.unwrap(), 2);
        drop(waiting);
        for _ in 0..100 {
            if Arc::strong_count(&finished) == 1 {
                break;
            }
            tokio::task::yield_now().await;
        }
        assert_eq!(
            Arc::strong_count(&finished),
            1,
            "the task is gone, and what it held"
        );
    }

    #[tokio::test]
    async fn a_host_stops_when_it_says_so_or_is_gone() {
        let (stop, told) = watch::channel(false);
        let mut waiting = Box::pin(stopped(told.clone()));
        assert!(poll_once(waiting.as_mut()).is_pending());
        stop.send_replace(true);
        waiting.await;
        let (stop, told) = watch::channel(false);
        drop(stop);
        stopped(told).await;
    }
}
