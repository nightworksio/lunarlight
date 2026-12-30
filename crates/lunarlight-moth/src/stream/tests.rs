use lunarlight_testkit::{Counted, StoppedClock, poll_with};

use super::*;
use crate::testing::kind;

#[test]
fn bounds_are_a_size_and_a_time_64_mebibytes_in_five_minutes_unless_said() {
    let bounds = StreamBounds::new(7, Duration::from_secs(3));
    assert_eq!(bounds.most(), 7);
    assert_eq!(bounds.within(), Duration::from_secs(3));
    assert_eq!(StreamBounds::usual().most(), 67_108_864);
    assert_eq!(StreamBounds::usual().within(), Duration::from_secs(300));
}

#[test]
fn a_fault_is_answered_as_the_refusal_of_its_kind() {
    for (fault, status, named, said) in [
        (
            BodyFault::TooLarge { most: 9 },
            413,
            "too_large",
            "the body is longer than its 9 bytes",
        ),
        (
            BodyFault::Late,
            408,
            "late",
            "the body took longer than it may",
        ),
        (
            BodyFault::Broken,
            400,
            "broken",
            "the body broke off before its end",
        ),
        (
            BodyFault::Shorter,
            400,
            "body_shorter",
            "the body is shorter than it said",
        ),
        (
            BodyFault::Longer,
            400,
            "body_longer",
            "the body is longer than it said",
        ),
    ] {
        assert_eq!(fault.kind(), named);
        assert_eq!(fault.to_string(), said);
        let refusal = Refusal::from(fault);
        assert_eq!(refusal.kind(), named);
        assert_eq!(refusal.status().as_u16(), status, "{named}");
        let app = crate::App::new(())
            .get("/", move || async move { Err::<(), _>(fault) })
            .unwrap();
        let request = http::Request::get("/").body(Vec::new()).unwrap();
        let answer = crate::testing::answered(&app, request);
        assert_eq!(answer.status().as_u16(), status, "{named}");
        assert_eq!(kind(&answer), named);
    }
    assert_eq!(BodyFault::Gone.kind(), "gone");
    assert_eq!(
        BodyFault::Gone.to_string(),
        "the client the body is for went"
    );
    assert_eq!(Refusal::from(BodyFault::Gone), Refusal::Broken);
    assert_eq!(BodyFault::from(Unread::Late), BodyFault::Late);
    assert_eq!(BodyFault::from(Unread::Broken), BodyFault::Broken);
}

#[test]
fn a_polled_timer_is_done_once_its_clock_says_so_and_wakes_nobody() {
    let clock = StoppedClock::default();
    let timer = PolledTimer(clock.clone());
    let (counted, waker) = Counted::waker();
    let mut wait = std::pin::pin!(timer.sleep(Duration::from_secs(5)));
    assert_eq!(poll_with(wait.as_mut(), &waker), Poll::Pending);
    clock.advance(Duration::from_secs(4));
    assert_eq!(poll_with(wait.as_mut(), &waker), Poll::Pending);
    clock.advance(Duration::from_secs(1));
    assert_eq!(poll_with(wait.as_mut(), &waker), Poll::Ready(()));
    assert_eq!(counted.woken(), 0);
}

#[test]
fn a_piece_is_counted_by_its_bytes() {
    assert_eq!(counted(b""), 0);
    assert_eq!(counted(b"abc"), 3);
}
