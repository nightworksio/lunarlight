//! A check as a doctor holds one: generic over the port, erased as a trait
//! object, owned, and run in a future another thread may take. The checks
//! are testkit's fake, which implements this crate's `Check` as it is built
//! for every caller; a unit test's would be another type.

use std::sync::Arc;
use std::task::Poll;

use lunarlight_doctor::{Check, DynCheck, Finding};
use lunarlight_port::poll_once;
use lunarlight_testkit::{FakeCheck, sendable};

/// A doctor as one is written: generic over the port.
async fn asked(check: &(impl Check + ?Sized)) -> (String, String, Finding) {
    let finding = check.run().await;
    (check.id().to_owned(), check.title().to_owned(), finding)
}

fn cache() -> FakeCheck {
    FakeCheck::new("cache", "The cache", Finding::ok("The cache answers."))
}

fn answered() -> Poll<(String, String, Finding)> {
    Poll::Ready((
        "cache".to_owned(),
        "The cache".to_owned(),
        Finding::ok("The cache answers."),
    ))
}

#[test]
fn a_check_names_itself_and_says_what_it_found() {
    let check = cache();
    assert_eq!(poll_once(asked(&check)), answered());
    assert_eq!(check.asked(), 1);
}

#[test]
fn a_check_handed_over_is_counted_by_its_counter() {
    let check = cache();
    let counter = check.counter();
    let boxed: Box<dyn DynCheck + Send> = Box::new(check);
    assert_eq!(poll_once(asked(&boxed)), answered());
    assert_eq!(poll_once(asked(&boxed)), answered());
    assert_eq!(counter.load(std::sync::atomic::Ordering::SeqCst), 2);
}

#[test]
fn a_check_has_not_answered_until_it_says_so() {
    let never = FakeCheck::never();
    assert_eq!(poll_once(asked(&never)), Poll::Pending);
    let erased: &dyn DynCheck = &never;
    assert_eq!(poll_once(asked(&erased)), Poll::Pending);
    assert_eq!(
        (erased.id(), erased.title()),
        ("never", "What never answers")
    );
}

#[test]
fn an_erased_check_answers_as_the_check_it_erases() {
    let check = cache();
    let erased: &dyn DynCheck = &check;
    assert_eq!(
        (erased.id_erased(), erased.title_erased()),
        ("cache", "The cache")
    );
    assert_eq!(
        poll_once(erased.run_boxed()),
        Poll::Ready(Finding::ok("The cache answers."))
    );
    assert_eq!(poll_once(asked(erased)), answered());
    assert_eq!(poll_once(asked(&erased)), answered());
    assert_eq!(check.asked(), 3);
}

#[test]
fn an_owned_check_answers_as_the_check_it_owns() {
    let check = Arc::new(cache());
    let boxed: Box<dyn DynCheck + '_> = Box::new(&*check);
    assert_eq!(poll_once(asked(&boxed)), answered());
    let sendable: Box<dyn DynCheck + Send + '_> = Box::new(&*check);
    assert_eq!(poll_once(asked(&sendable)), answered());
    let shared: Arc<dyn DynCheck + Send> = Arc::clone(&check) as _;
    assert_eq!(poll_once(asked(&shared)), answered());
    assert_eq!(poll_once(asked(&check)), answered());
    assert_eq!(check.asked(), 4);
}

#[test]
fn a_check_runs_in_a_future_another_thread_may_take() {
    // What `+ Send` on the port's future buys: a host that spawns its
    // work across threads can run a check inside it, through a trait
    // object too.
    let check = cache();
    assert_eq!(poll_once(sendable(asked(&check))), answered());
    let shared: Arc<dyn DynCheck + Send> = Arc::new(cache());
    let owned = sendable(async move { shared.run().await });
    assert_eq!(
        poll_once(owned),
        Poll::Ready(Finding::ok("The cache answers."))
    );
}
