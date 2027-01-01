use std::sync::atomic::Ordering;
use std::task::Poll;

use lunarlight_doctor::{Check, DynCheck, Finding};

use super::FakeCheck;
use crate::sendable;
use lunarlight_port::poll_once;

/// What [`cache`] finds.
fn found() -> Poll<Finding> {
    Poll::Ready(Finding::ok("The cache answers."))
}

fn cache() -> FakeCheck {
    FakeCheck::new("cache", "The cache", Finding::ok("The cache answers."))
}

#[test]
fn a_check_names_itself_says_what_it_found_and_counts_each_ask() {
    let check = cache();
    assert_eq!((check.id(), check.title()), ("cache", "The cache"));
    assert_eq!(check.asked(), 0);
    assert_eq!(poll_once(check.run()), found());
    assert_eq!(check.asked(), 1);
    assert_eq!(poll_once(sendable(check.run())), found());
    assert_eq!(check.asked(), 2);
}

#[test]
fn a_check_handed_over_is_counted_by_its_counter() {
    let check = cache();
    let counter = check.counter();
    let boxed: Box<dyn DynCheck + Send> = Box::new(check);
    assert_eq!((boxed.id(), boxed.title()), ("cache", "The cache"));
    assert_eq!(poll_once(boxed.run()), found());
    assert_eq!(poll_once(boxed.run()), found());
    assert_eq!(counter.load(Ordering::SeqCst), 2);
}

#[test]
fn a_check_that_never_answers_names_itself_and_is_counted() {
    let never = FakeCheck::never();
    assert_eq!(poll_once(never.run()), Poll::Pending);
    let erased: &dyn DynCheck = &never;
    assert_eq!(poll_once(erased.run()), Poll::Pending);
    assert_eq!(
        (erased.id(), erased.title()),
        ("never", "What never answers")
    );
    assert_eq!(never.asked(), 2);
}
