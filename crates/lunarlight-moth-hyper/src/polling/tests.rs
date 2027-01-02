use std::sync::Mutex;
use std::task::Poll;

use jiff::Timestamp;
use lunarlight_clock::Clock as _;
use lunarlight_queue::{Consumer, Received, SqlQueue, WorkError};
use lunarlight_rand::Undrawn;
use lunarlight_store_sqlite::SqliteSql;
use lunarlight_testkit::{StoppedClock, StoppedTimer};

use super::*;
use crate::testing::{Errand, errand_queue, errands, redacted, said, send};

/// The pause after a poll that found less than a batch.
const PAUSE: Duration = Duration::from_secs(1);

/// Done once `clock` reads `second` seconds past the epoch, as it is
/// polled. It waits on no timer, so the test's timer lets time pass for
/// the poller's own waits alone, and not while a poll is under way.
fn reached(clock: &StoppedClock, second: i64) -> impl Future<Output = ()> + use<> {
    let clock = clock.clone();
    let at = Timestamp::from_second(second).unwrap();
    std::future::poll_fn(move |_| {
        if clock.now() >= at {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    })
}

/// A database in memory with the queue's table, and the queue in it on
/// `clock`, each message claimed for ten seconds, `batch` at a time.
async fn table(clock: &StoppedClock, batch: u32) -> Arc<SqlQueue<SqliteSql, StoppedClock>> {
    let store = SqliteSql::in_memory().unwrap();
    let queue = SqlQueue::new(store, clock.clone(), Duration::from_secs(10)).unwrap();
    let queue = queue.batch(batch);
    queue.lay_out().await.unwrap();
    Arc::new(queue)
}

/// The errands handed to a handler, in order.
type Handled = Arc<Mutex<Vec<u64>>>;

/// The consumers of the errands, whose handler notes each errand.
fn consuming() -> (Arc<Queues>, Handled) {
    let handled: Handled = Arc::new(Mutex::new(Vec::new()));
    let noted = Arc::clone(&handled);
    let note = move |received: Received<Errand>| {
        noted.lock().unwrap().push(received.message().0);
        async { Ok::<(), WorkError>(()) }
    };
    let consumer = Consumer::new(errand_queue().unwrap(), note, Undrawn);
    (Arc::new(Queues::new().with(consumer).unwrap()), handled)
}

#[tokio::test]
async fn a_poll_that_took_a_whole_batch_polls_again_at_once() {
    let clock = StoppedClock::default();
    let timer = StoppedTimer::new(&clock);
    let queue = table(&clock, 1).await;
    send(&*queue, &[("a", 1), ("b", 2)]).await.unwrap();
    let (queues, handled) = consuming();
    let (notes, kept) = redacted();
    let stop = reached(&clock, 1);
    timer
        .run(poll(queue, queues, &timer, PAUSE, stop, &notes))
        .await;
    assert_eq!(*handled.lock().unwrap(), [1, 2]);
    assert_eq!(timer.waits(), [Duration::ZERO, Duration::ZERO, PAUSE]);
    assert_eq!(said(&kept), Vec::<String>::new());
}

#[tokio::test]
async fn a_poll_is_not_cut_by_a_stop_and_no_other_begins_after_it() {
    let clock = StoppedClock::default();
    let timer = StoppedTimer::new(&clock);
    let queue = table(&clock, 10).await;
    send(&*queue, &[("a", 1), ("b", 2), ("c", 3)])
        .await
        .unwrap();
    let (queues, handled) = consuming();
    let (notes, _) = redacted();
    let stop = reached(&clock, 0);
    timer
        .run(poll(queue, queues, &timer, PAUSE, stop, &notes))
        .await;
    assert_eq!(*handled.lock().unwrap(), [1, 2, 3]);
    assert_eq!(timer.waits(), [PAUSE]);
}

#[tokio::test]
async fn a_poll_that_fails_is_noted_and_tried_again_after_the_pause() {
    let clock = StoppedClock::default();
    let timer = StoppedTimer::new(&clock);
    // No table is laid out, so each poll fails.
    let store = SqliteSql::in_memory().unwrap();
    let queue = SqlQueue::new(store, clock.clone(), Duration::from_secs(10)).unwrap();
    let (queues, _) = consuming();
    let (notes, kept) = redacted();
    let stop = reached(&clock, 2);
    timer
        .run(poll(Arc::new(queue), queues, &timer, PAUSE, stop, &notes))
        .await;
    assert_eq!(timer.waits(), [PAUSE, PAUSE]);
    let said = said(&kept);
    assert_eq!(said.len(), 2);
    assert!(
        said.iter()
            .all(|note| note.starts_with("error the queues could not be polled: ")),
        "{said:?}"
    );
}

/// A handler that panics.
async fn panicking(_: Received<Errand>) -> Result<(), WorkError> {
    panic!("a handler of the test's")
}

#[tokio::test]
async fn a_consumer_that_panics_is_noted_and_the_polls_go_on() {
    let clock = StoppedClock::default();
    let timer = StoppedTimer::new(&clock);
    let queue = table(&clock, 10).await;
    send(&*queue, &[("a", 1)]).await.unwrap();
    let consumer = Consumer::new(errand_queue().unwrap(), panicking, Undrawn);
    let queues = Arc::new(Queues::new().with(consumer).unwrap());
    let (notes, kept) = redacted();
    let stop = reached(&clock, 2);
    timer
        .run(poll(queue, queues, &timer, PAUSE, stop, &notes))
        .await;
    assert_eq!(timer.waits(), [PAUSE, PAUSE]);
    assert_eq!(
        said(&kept),
        ["error a poll of the queues stopped with a panic"]
    );
}

#[tokio::test]
async fn a_message_claimed_again_before_its_verdict_is_noted() {
    let clock = StoppedClock::default();
    let timer = StoppedTimer::new(&clock);
    let queue = table(&clock, 10).await;
    send(&*queue, &[("a", 1)]).await.unwrap();
    // The handler outlives the claim, and a second consumer takes the
    // message over before the first writes what came of it.
    let (other, later) = (Arc::clone(&queue), clock.clone());
    let handler = move |_: Received<Errand>| {
        let (other, later) = (Arc::clone(&other), later.clone());
        async move {
            later.advance(Duration::from_secs(11));
            let taken = other.claim(&errands().unwrap()).await.unwrap();
            assert_eq!(taken.len(), 1);
            Ok::<(), WorkError>(())
        }
    };
    let consumer = Consumer::new(errand_queue().unwrap(), handler, Undrawn);
    let queues = Arc::new(Queues::new().with(consumer).unwrap());
    let (notes, kept) = redacted();
    let stop = reached(&clock, 11);
    timer
        .run(poll(queue, queues, &timer, PAUSE, stop, &notes))
        .await;
    assert_eq!(
        said(&kept),
        [
            "warning messages claimed again before their verdict was written: 1; a message is claimed for less time than it is handled in"
        ]
    );
}
