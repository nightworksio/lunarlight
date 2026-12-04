use std::future::{Future, ready};
use std::pin::pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};

use super::*;
use crate::seen::{DynSeen, SeenError};

/// A store that notes what it is told, and is full when it has no room.
#[derive(Default)]
struct Noted {
    kept: Mutex<Vec<(String, Timestamp)>>,
    full: bool,
}

impl Seen for Noted {
    fn insert(
        &self,
        id: &str,
        until: Timestamp,
    ) -> impl Future<Output = Result<bool, SeenError>> + Send {
        let mut kept = self.kept.lock().unwrap();
        let new = kept.iter().all(|(held, _)| held != id);
        if new {
            kept.push((id.to_owned(), until));
        }
        ready(if self.full {
            Err(SeenError::new("it is full"))
        } else {
            Ok(new)
        })
    }
}

fn answered<F: Future + Send>(future: F) -> F::Output {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(output) => output,
        Poll::Pending => panic!("the store answers at once"),
    }
}

fn at(second: i64) -> Timestamp {
    Timestamp::from_second(second).unwrap()
}

fn delivery(id: Option<&str>, until: Option<i64>) -> Verified {
    Verified {
        proof: Proof::Signed,
        id: id.map(str::to_owned),
        until: until.map(at),
    }
}

#[test]
fn a_delivery_is_accepted_once() {
    let seen = Noted::default();
    let one = || delivery(Some("acme:1"), None);
    assert_eq!(answered(one().once(&seen, at(10))), Ok(one()));
    assert_eq!(answered(one().once(&seen, at(10))), Err(Refused::Replayed));
    let other = delivery(Some("acme:2"), None);
    assert_eq!(answered(other.clone().once(&seen, at(10))), Ok(other));
}

#[test]
fn it_is_remembered_for_as_long_as_its_time_is_accepted() {
    let seen = Noted::default();
    answered(delivery(Some("short"), Some(300)).once(&seen, at(10))).unwrap();
    answered(delivery(Some("long"), Some(300)).once(&seen, at(900))).unwrap();
    let kept = seen.kept.lock().unwrap().clone();
    assert_eq!(
        kept,
        [("short".to_owned(), at(300)), ("long".to_owned(), at(900))]
    );
}

#[test]
fn what_may_be_a_replay_is_not_accepted() {
    let full = Noted {
        full: true,
        ..Noted::default()
    };
    assert_eq!(
        answered(delivery(Some("acme:1"), None).once(&full, at(10))),
        Err(Refused::Unkept {
            reason: "it is full".to_owned()
        })
    );
    assert_eq!(
        answered(delivery(None, None).once(&Noted::default(), at(10))),
        Err(Refused::Unidentified)
    );
}

#[test]
fn every_form_of_a_store_remembers_as_the_store_itself() {
    let store = Arc::new(Noted::default());
    let erased: &dyn DynSeen = &*store;
    let boxed: Box<dyn DynSeen + Send + '_> = Box::new(&*store);
    let shared: Arc<dyn DynSeen + Send> = Arc::clone(&store) as _;
    let one = || delivery(Some("acme:1"), None);
    assert_eq!(answered(one().once(&erased, at(10))), Ok(one()));
    assert_eq!(answered(one().once(&boxed, at(10))), Err(Refused::Replayed));
    assert_eq!(
        answered(one().once(&shared, at(10))),
        Err(Refused::Replayed)
    );
    assert_eq!(store.kept.lock().unwrap().len(), 1);
}
