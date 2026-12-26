use super::*;

fn at(millis: i64) -> Timestamp {
    Timestamp::from_millisecond(millis).unwrap()
}

fn shots() -> Shots {
    let plan = Plan::new(["https://a.example/x?token=t-1"]).unwrap();
    Shots::new(plan, Protocol::Bidi)
}

#[test]
fn a_run_does_nothing_before_it_starts_and_waits_once_it_has() {
    let mut run = shots();
    assert_eq!(run.deadline(), None);
    assert_eq!(run.most_bytes(), 64 * 1024 * 1024);
    assert_eq!(run.plan().urls().len(), 1);
    assert_eq!(run.tick(at(5)), Vec::<Effect>::new());
    assert_eq!(run.received(at(5), "{}"), Vec::<Effect>::new());
    let started = run.start(at(100));
    assert_eq!(started.len(), 2);
    assert_eq!(started.last(), Some(&Effect::Wait(at(30_100))));
    assert_eq!(run.deadline(), Some(at(30_100)));
    assert_eq!(run.start(at(200)), [Effect::Wait(at(30_100))]);
    assert_eq!(run.tick(at(30_099)), [Effect::Wait(at(30_100))]);
}

#[test]
fn a_run_shows_no_query_and_a_failure_says_which_page() {
    let mut run = shots();
    let effects = run.start(at(0));
    let debug = format!("{run:?} {effects:?}");
    assert!(!debug.contains("t-1"), "{debug}");
    let ended = run.closed();
    let [Effect::Failed(failed), Effect::Done] = ended.as_slice() else {
        unreachable!("{ended:?}")
    };
    assert_eq!(failed.index(), 0);
    assert_eq!(failed.url().as_str(), "https://a.example/x?token=t-1");
    assert_eq!(failed.reason(), Reason::Closed);
    assert_eq!(run.deadline(), None);
    assert_eq!(run.closed(), Vec::<Effect>::new());
    assert!(!format!("{ended:?}").contains("t-1"));
}
