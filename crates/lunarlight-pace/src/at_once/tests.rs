use std::future::poll_fn;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::Poll;

use lunarlight_http::{DynHttp, Headers, Method};
use lunarlight_testkit::conformance::together;
use lunarlight_testkit::{poll_once, sendable};

use super::*;
use crate::testing::time;

const NOTES: &str = "https://api.example/notes";

fn get() -> Request {
    Request::new(Method::Get, NOTES.into())
}

fn most(most: usize) -> NonZeroUsize {
    NonZeroUsize::new(most).unwrap()
}

/// A client that counts the requests it has under way, and the most it
/// ever had, and lets each wait a turn before it answers.
#[derive(Default)]
struct Counting {
    now: AtomicUsize,
    most: AtomicUsize,
    sent: AtomicUsize,
}

impl Http for Counting {
    async fn send(&self, _: Request) -> Result<Response, HttpError> {
        let now = self.now.fetch_add(1, Ordering::SeqCst).saturating_add(1);
        self.most.fetch_max(now, Ordering::SeqCst);
        self.sent.fetch_add(1, Ordering::SeqCst);
        let mut yielded = false;
        poll_fn(|context| {
            if yielded {
                Poll::Ready(())
            } else {
                yielded = true;
                context.waker().wake_by_ref();
                Poll::Pending
            }
        })
        .await;
        self.now.fetch_sub(1, Ordering::SeqCst);
        Ok(Response::new(202, Headers::new(), ""))
    }
}

/// The most requests `count` sent through a client capped at `cap` had
/// under way at once.
fn under_way(cap: usize, count: usize) -> usize {
    let capped = AtOnce::new(Counting::default(), most(cap));
    let (_, timer) = time();
    let sends = (0..count).map(|_| capped.send(get()));
    let answers = timer.ran(together(sends)).unwrap();
    assert!(
        answers
            .iter()
            .all(|answer| answer.as_ref().is_ok_and(|response| response.status == 202))
    );
    assert_eq!(capped.client().sent.load(Ordering::SeqCst), count);
    assert_eq!(capped.gate.inside(), 0);
    capped.client().most.load(Ordering::SeqCst)
}

#[test]
fn no_more_requests_are_under_way_at_once_than_it_allows() {
    assert_eq!(under_way(1, 3), 1);
    assert_eq!(under_way(2, 3), 2);
    assert_eq!(under_way(3, 3), 3);
    assert_eq!(under_way(4, 3), 3);
    assert_eq!(under_way(2, 9), 2);
}

#[test]
fn a_request_given_up_gives_its_place_up_whether_it_waited_or_was_under_way() {
    let capped = AtOnce::new(Counting::default(), most(1));
    assert!(poll_once(capped.send(get())).is_pending(), "under way");
    assert_eq!((capped.gate.inside(), capped.gate.waiting()), (0, 0));
    let mut under_way = Box::pin(capped.send(get()));
    assert!(poll_once(under_way.as_mut()).is_pending());
    assert_eq!(capped.gate.inside(), 1);
    assert!(poll_once(capped.send(get())).is_pending(), "waiting");
    assert_eq!((capped.gate.inside(), capped.gate.waiting()), (1, 0));
    drop(under_way);
    assert_eq!((capped.gate.inside(), capped.gate.waiting()), (0, 0));
}

#[test]
fn a_capped_client_is_a_client_a_trait_object_and_a_future_another_thread_may_take() {
    let capped = AtOnce::new(Counting::default(), most(1));
    let (_, timer) = time();
    let erased: &dyn DynHttp = &capped;
    assert!(timer.ran(erased.send_boxed(get())).unwrap().is_ok());
    assert!(timer.ran(sendable(capped.send(get()))).unwrap().is_ok());
    let shown = format!("{:?}", AtOnce::new((), most(3)));
    assert!(
        shown.starts_with("AtOnce { client: (), gate: Gate {") && shown.contains("most: 3"),
        "{shown}"
    );
}
