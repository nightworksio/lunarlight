use super::*;

const MINUTE: Duration = Duration::from_secs(60);

/// An instant `ms` milliseconds since 1970.
fn at(ms: i64) -> Timestamp {
    Timestamp::from_millisecond(ms).unwrap()
}

fn tally(start: u64, count: u32, refused: bool) -> Tally {
    Tally {
        start,
        count,
        refused,
    }
}

#[test]
fn a_window_holds_one_unless_told_and_none_is_one() {
    let window = Window::of(MINUTE);
    assert_eq!((window.length, window.holds, window.held()), (MINUTE, 1, 1));
    assert_eq!(window.starts, Starts::Aligned);
    assert_eq!(Starts::default(), Starts::Aligned);
    let first = window.holds(3).starting(Starts::AtFirst);
    assert_eq!(
        (first.length, first.holds, first.starts),
        (MINUTE, 3, Starts::AtFirst)
    );
    assert_eq!(window.holds(5).held(), 5);
    assert_eq!(window.holds(0).held(), 1);
}

#[test]
fn a_length_is_whole_milliseconds_rounded_up() {
    assert_eq!(Window::of(Duration::from_nanos(1)).length_ms(), 1);
    assert_eq!(Window::of(Duration::from_micros(1_500)).length_ms(), 2);
    assert_eq!(Window::of(MINUTE).length_ms(), 60_000);
    assert_eq!(Window::of(Duration::ZERO).length_ms(), 0);
    assert_eq!(Window::of(Duration::MAX).length_ms(), u64::MAX);
}

#[test]
fn a_window_starts_at_a_whole_multiple_of_its_length() {
    assert_eq!(Window::start(60_000, 0), 0);
    assert_eq!(Window::start(60_000, 59_999), 0);
    assert_eq!(Window::start(60_000, 60_000), 60_000);
    assert_eq!(Window::start(60_000, 125_000), 120_000);
    assert_eq!(Window::start(0, 125_000), 125_000);
}

#[test]
fn a_window_counts_what_it_holds_and_refuses_the_rest_until_it_ends() {
    let window = Window::of(MINUTE).holds(2);
    let first = judge(None, window, at(125_000), 1);
    assert_eq!(
        first.judged,
        Judged {
            admitted: true,
            remaining: 1,
            wait: Some(Duration::ZERO),
            full_in: Duration::from_secs(55),
        }
    );
    assert_eq!(first.before, tally(120_000, 0, false));
    assert_eq!(first.after, tally(120_000, 1, false));
    let second = judge(Some(first.after), window, at(130_000), 1);
    assert_eq!((second.judged.admitted, second.judged.remaining), (true, 0));
    let refused = judge(Some(second.after), window, at(170_000), 1);
    assert_eq!(
        refused.judged,
        Judged {
            admitted: false,
            remaining: 0,
            wait: Some(Duration::from_secs(10)),
            full_in: Duration::from_secs(10),
        }
    );
    assert_eq!(refused.after, refused.before, "a refusal counts nothing");
    // The next window starts at none.
    let next = judge(Some(second.after), window, at(180_000), 1);
    assert_eq!(next.before, tally(180_000, 0, false));
    assert_eq!((next.judged.admitted, next.judged.remaining), (true, 1));
}

#[test]
fn a_cost_more_than_a_window_holds_never_goes() {
    let window = Window::of(MINUTE).holds(2);
    let never = judge(None, window, at(0), 3);
    assert_eq!(
        never.judged,
        Judged {
            admitted: false,
            remaining: 2,
            wait: None,
            full_in: Duration::ZERO,
        }
    );
    let all = judge(None, window, at(0), 2);
    assert_eq!((all.judged.admitted, all.judged.remaining), (true, 0));
    let overflow = judge(Some(tally(0, 1, false)), window, at(0), u32::MAX);
    assert_eq!(
        (overflow.judged.admitted, overflow.judged.wait),
        (false, None)
    );
}

#[test]
fn a_cost_of_none_goes_and_counts_nothing() {
    let window = Window::of(MINUTE).holds(2);
    let free = judge(None, window, at(1_000), 0);
    assert_eq!(
        free.judged,
        Judged {
            admitted: true,
            remaining: 2,
            wait: Some(Duration::ZERO),
            full_in: Duration::ZERO,
        }
    );
    assert_eq!(free.after, free.before);
}

#[test]
fn a_window_of_no_length_limits_nothing() {
    let open = Window::of(Duration::ZERO).holds(3);
    let held = tally(0, 3, true);
    let free = judge(Some(held), open, at(500), 100);
    assert_eq!(
        free.judged,
        Judged {
            admitted: true,
            remaining: 3,
            wait: Some(Duration::ZERO),
            full_in: Duration::ZERO,
        }
    );
    assert_eq!(free.after, free.before);
}

#[test]
fn a_window_written_ahead_is_judged_as_it_is() {
    let window = Window::of(MINUTE).holds(2);
    // An isolate whose clock is a minute ahead filled the next window.
    let ahead = tally(60_000, 2, false);
    let behind = judge(Some(ahead), window, at(30_000), 1);
    assert_eq!(behind.before, ahead);
    assert_eq!(
        (behind.judged.admitted, behind.judged.wait),
        (false, Some(Duration::from_secs(90)))
    );
}

#[test]
fn a_window_lowered_under_its_count_holds_none_left() {
    let window = Window::of(MINUTE).holds(2);
    let refused = judge(Some(tally(0, 5, false)), window, at(1_000), 1);
    assert_eq!(
        (refused.judged.admitted, refused.judged.remaining),
        (false, 0)
    );
}

#[test]
fn an_instant_before_1970_is_judged_at_1970() {
    let window = Window::of(MINUTE);
    let early = judge(None, window, at(-5_000), 1);
    assert_eq!(early.before, tally(0, 0, false));
    assert_eq!(early.judged.full_in, MINUTE);
}

#[test]
fn a_give_back_is_to_the_window_it_was_taken_from_alone() {
    assert_eq!(
        give_back(tally(60_000, 2, true), 60_000, 1),
        Some(tally(60_000, 1, true))
    );
    assert_eq!(
        give_back(tally(60_000, 1, false), 60_000, 5),
        Some(tally(60_000, 0, false))
    );
    assert_eq!(give_back(tally(120_000, 2, false), 60_000, 1), None);
}

#[test]
fn a_window_has_ended_at_the_instant_the_next_starts() {
    let window = Window::of(MINUTE);
    assert!(!tally(60_000, 1, false).ended(window, at(119_999)));
    assert!(tally(60_000, 1, false).ended(window, at(120_000)));
    assert!(!tally(u64::MAX, 1, false).ended(window, at(120_000)));
    assert!(Tally::NONE.ended(window, at(60_000)));
    assert!(!Tally::NONE.ended(window, at(59_999)));
}

#[test]
fn a_tally_is_kept_as_its_json_and_bytes_that_are_none_are_refused_unquoted() {
    let kept = tally(60_000, 2, true);
    assert_eq!(
        kept.to_bytes().unwrap(),
        br#"{"start_ms":60000,"count":2,"refused":true}"#
    );
    assert_eq!(
        Tally::from_bytes(br#"{"start_ms":60000,"count":2,"refused":true}"#),
        Ok(kept)
    );
    for unread in [
        &b"hunter2"[..],
        b"",
        b"[60000,2,true]",
        br#"{"full_at_ms":42}"#,
        br#"{"start_ms":60000,"count":2}"#,
        br#"{"start_ms":60000,"count":2,"refused":true,"hunter2":1}"#,
        br#"{"start_ms":"hunter2","count":2,"refused":true}"#,
        br#"{"start_ms":-1,"count":2,"refused":true}"#,
        br#"{"start_ms":60000,"count":4294967296,"refused":true}"#,
        br#"{"start_ms":60000,"count":"2","refused":true}"#,
        br#"{"start_ms":60000,"count":2,"refused":1}"#,
        br#"{"start_ms":60000,"count":2,"hunter2":true}"#,
        // Of two values under one name another reader may keep the first.
        br#"{"start_ms":60000,"count":2,"count":3}"#,
        br#"{"start_ms":60000,"count":2,"refused":true,"count":3}"#,
        b"{\"start_ms\":60000,\"count\":2,\"refused\":true,\"x\":\"\xff\"}",
    ] {
        let refused = Tally::from_bytes(unread).unwrap_err();
        assert_eq!(refused.reason(), UNTALLIED);
    }
}

#[test]
fn a_window_that_starts_at_its_first_request_runs_its_whole_length_from_it() {
    let window = Window::of(MINUTE).holds(2).starting(Starts::AtFirst);
    let first = judge(None, window, at(125_000), 1);
    assert_eq!(first.before, tally(125_000, 0, false));
    assert_eq!(first.after, tally(125_000, 1, false));
    assert_eq!(first.judged.full_in, MINUTE);
    let last = judge(Some(first.after), window, at(184_999), 1);
    assert_eq!(last.after, tally(125_000, 2, false));
    assert_eq!(last.judged.full_in, Duration::from_millis(1));
    let refused = judge(Some(last.after), window, at(184_999), 1);
    assert_eq!(
        (refused.judged.admitted, refused.judged.wait),
        (false, Some(Duration::from_millis(1)))
    );
    // A quiet subject's next window starts at its next request.
    let next = judge(Some(last.after), window, at(300_000), 1);
    assert_eq!(next.before, tally(300_000, 0, false));
    assert_eq!(next.after, tally(300_000, 1, false));
}

#[test]
fn a_tally_a_caller_keeps_is_made_and_read_by_its_parts() {
    let start = at(1_800_000_000_123);
    let kept = Tally::new(start, 4, true);
    assert_eq!(kept, tally(1_800_000_000_123, 4, true));
    assert_eq!(
        (kept.start(), kept.start_ms(), kept.count(), kept.refused()),
        (start, 1_800_000_000_123, 4, true)
    );
    assert_eq!(Tally::new(at(-5), 0, false), Tally::NONE);
    assert_eq!(Tally::NONE, Tally::default());
    assert_eq!(Tally::NONE.start(), at(0));
    let latest = Timestamp::MAX.as_millisecond();
    let last = u64::try_from(latest).unwrap();
    assert_eq!(tally(u64::MAX, 0, false).start().as_millisecond(), latest);
    assert_eq!(tally(last + 1, 0, false).start().as_millisecond(), latest);
    assert_eq!(tally(last, 0, false).start().as_millisecond(), latest);
}

#[test]
fn a_take_counts_what_goes_marks_the_first_refusal_and_else_leaves_the_tally() {
    let window = Window::of(MINUTE).holds(1);
    let mut kept = Tally::NONE;
    let went = kept.take(window, at(125_000), 1);
    assert_eq!(
        (
            went.admitted(),
            went.remaining(),
            went.wait(),
            went.full_in(),
            went.first()
        ),
        (
            true,
            0,
            Some(Duration::ZERO),
            Duration::from_secs(55),
            false
        )
    );
    assert_eq!(kept, tally(120_000, 1, false));
    let peeked = kept.peek(window, at(130_000), 1);
    assert_eq!(kept, tally(120_000, 1, false), "a peek changes nothing");
    let refused = kept.take(window, at(130_000), 1);
    assert_eq!(peeked, refused);
    assert_eq!(
        (
            refused.admitted(),
            refused.remaining(),
            refused.wait(),
            refused.full_in(),
            refused.first()
        ),
        (
            false,
            0,
            Some(Duration::from_secs(50)),
            Duration::from_secs(50),
            true
        )
    );
    assert_eq!(kept, tally(120_000, 1, true));
    let again = kept.take(window, at(131_000), 1);
    assert_eq!((again.admitted(), again.first()), (false, false));
    assert_eq!(
        kept,
        tally(120_000, 1, true),
        "a later refusal changes nothing"
    );
    // A request that costs nothing goes and leaves the window it found.
    let mut ended = tally(0, 1, true);
    assert!(ended.take(window, at(125_000), 0).admitted());
    assert_eq!(ended, tally(0, 1, true));
    // A cost no window holds opens the next window to mark its refusal.
    let never = ended.take(window, at(125_000), 2);
    assert_eq!(
        (never.admitted(), never.wait(), never.first()),
        (false, None, true)
    );
    assert_eq!(ended, tally(120_000, 0, true));
    // A window of no length lets everything through and counts nothing.
    let mut open = tally(0, 3, true);
    assert!(
        open.take(Window::of(Duration::ZERO), at(500), 100)
            .admitted()
    );
    assert_eq!(open, tally(0, 3, true));
}

#[test]
fn a_take_says_what_the_window_holds_after_it_and_a_tally_that_refused_nothing_says_so() {
    let window = Window::of(MINUTE).holds(3);
    let mut kept = Tally::NONE;
    let went = kept.take(window, at(125_000), 1);
    assert_eq!((went.admitted(), went.remaining()), (true, 2));
    assert_eq!((kept.count(), kept.refused()), (1, false));
}
