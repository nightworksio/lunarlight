use super::*;

const SECOND: Duration = Duration::from_secs(1);

fn again(after: Duration) -> Verdict {
    Verdict::Again { after }
}

fn aside(verdict: &Verdict) -> (AsideKind, &str) {
    match verdict {
        Verdict::Aside(aside) => (aside.kind(), aside.reason()),
        other => panic!("not set aside: {other:?}"),
    }
}

#[test]
fn a_failure_that_may_pass_waits_twice_as_long_each_try() {
    let tries = STANDARD_TRIES;
    let down = WorkError::again("the mail server did not answer");
    assert_eq!(Verdict::decided(&tries, 1, &down, None), again(30 * SECOND));
    assert_eq!(Verdict::decided(&tries, 2, &down, None), again(60 * SECOND));
    assert_eq!(
        Verdict::decided(&tries, 3, &down, None),
        again(120 * SECOND)
    );
    assert_eq!(
        Verdict::decided(&tries, 4, &down, None),
        again(240 * SECOND)
    );
}

#[test]
fn a_wait_the_queue_chose_is_spread_by_the_draw() {
    let tries = STANDARD_TRIES;
    let down = WorkError::again("down");
    assert_eq!(
        Verdict::decided(&tries, 1, &down, Some(0)),
        again(15 * SECOND)
    );
    assert_eq!(
        Verdict::decided(&tries, 1, &down, Some(32_768)),
        again(Duration::from_millis(22_500))
    );
    let steady = Tries {
        backoff: Backoff {
            jitter: false,
            ..STANDARD_TRIES.backoff
        },
        ..STANDARD_TRIES
    };
    assert_eq!(
        Verdict::decided(&steady, 1, &down, Some(0)),
        again(30 * SECOND)
    );
}

#[test]
fn the_wait_is_held_to_the_backoffs_longest() {
    let tries = Tries {
        attempts: 20,
        ..STANDARD_TRIES
    };
    let down = WorkError::again("down");
    assert_eq!(
        Verdict::decided(&tries, 10, &down, None),
        again(Duration::from_mins(15))
    );
}

#[test]
fn the_last_try_that_fails_sets_the_message_aside_with_its_reason() {
    let down = WorkError::again("the mail server did not answer");
    let verdict = Verdict::decided(&STANDARD_TRIES, 5, &down, None);
    assert_eq!(
        aside(&verdict),
        (
            AsideKind::Spent,
            "its last try, 5 of 5, failed: the mail server did not answer"
        )
    );
    let past = Verdict::decided(&STANDARD_TRIES, 6, &down, None);
    assert_eq!(aside(&past).0, AsideKind::Spent);
}

#[test]
fn a_failure_that_never_passes_is_set_aside_on_its_first_try() {
    let gone = WorkError::never("the account is gone");
    assert!(!gone.passes());
    let verdict = Verdict::decided(&STANDARD_TRIES, 1, &gone, None);
    assert_eq!(aside(&verdict), (AsideKind::Refused, "the account is gone"));
}

#[test]
fn a_wait_the_failure_names_is_waited_unmoved() {
    let busy = WorkError::after("busy", Duration::from_hours(2));
    assert!(busy.passes());
    assert_eq!(busy.named(), Some(Duration::from_hours(2)));
    let verdict = Verdict::decided(&STANDARD_TRIES, 1, &busy, Some(0));
    assert_eq!(verdict, again(Duration::from_hours(2)));
    let longest = WorkError::after("busy", Duration::from_hours(12));
    assert_eq!(
        Verdict::decided(&STANDARD_TRIES, 4, &longest, None),
        again(Duration::from_hours(12))
    );
}

#[test]
fn a_wait_longer_than_the_queue_waits_sets_the_message_aside() {
    let busy = WorkError::after("busy", Duration::from_hours(13));
    let verdict = Verdict::decided(&STANDARD_TRIES, 1, &busy, None);
    assert_eq!(
        aside(&verdict),
        (
            AsideKind::TooLong,
            "it asked to wait 46800s, longer than the 43200s it may wait: busy"
        )
    );
}

#[test]
fn a_named_wait_on_the_last_try_is_not_waited() {
    let busy = WorkError::after("busy", SECOND);
    let verdict = Verdict::decided(&STANDARD_TRIES, 5, &busy, None);
    assert_eq!(aside(&verdict).0, AsideKind::Spent);
}

#[test]
fn no_attempts_and_once_each_try_a_message_once() {
    let none = Tries {
        attempts: 0,
        ..STANDARD_TRIES
    };
    assert_eq!(none.most(), 1);
    assert_eq!(STANDARD_TRIES.once().most(), 1);
    assert_eq!(STANDARD_TRIES.most(), 5);
    let down = WorkError::again("down");
    assert_eq!(
        aside(&Verdict::decided(&none, 1, &down, None)).0,
        AsideKind::Spent
    );
    assert_eq!(
        aside(&Verdict::decided(&STANDARD_TRIES.once(), 1, &down, None)),
        (AsideKind::Spent, "its last try, 1 of 1, failed: down")
    );
}

#[test]
fn a_reason_is_kept_with_its_credentials_withheld() {
    let said = "connect failed: postgres://app:hunter2@db/app password=hunter2";
    let failure = WorkError::again(said);
    let verdict = Verdict::decided(&STANDARD_TRIES.once(), 1, &failure, None);
    assert!(!aside(&verdict).1.contains("hunter2"));
    let kept = Aside::new(AsideKind::Refused, said);
    assert!(!kept.to_string().contains("hunter2"));
}

#[test]
fn a_reason_is_kept_to_a_bound_with_what_it_begins_with() {
    let whole = "é".repeat(MOST_REASON_CHARS);
    let kept = Aside::new(AsideKind::Refused, &whole);
    assert_eq!(kept.reason(), whole);
    let longer = Aside::new(AsideKind::Refused, format!("{whole}b"));
    assert_eq!(longer.reason(), whole);
    let failure = WorkError::again(format!("{whole}b"));
    let verdict = Verdict::decided(&STANDARD_TRIES.once(), 1, &failure, None);
    let (_, reason) = aside(&verdict);
    assert!(reason.starts_with("its last try, 1 of 1, failed: é"));
    assert_eq!(reason.chars().count(), MOST_REASON_CHARS);
}

#[test]
fn each_verdict_and_kind_has_its_name() {
    assert_eq!(Verdict::Done.name(), "done");
    assert_eq!(again(SECOND).name(), "again");
    let set_aside = Verdict::Aside(Aside::new(AsideKind::Spent, "spent"));
    assert_eq!(set_aside.name(), "aside");
    let names: Vec<_> = AsideKind::ALL.iter().map(|kind| kind.name()).collect();
    assert_eq!(
        names,
        [
            "lapsed",
            "refused",
            "spent",
            "too_long",
            "unknown",
            "unreadable"
        ]
    );
    for kind in AsideKind::ALL {
        assert_eq!(AsideKind::named(kind.name()), Some(kind));
    }
    assert_eq!(AsideKind::named("dead"), None);
    assert_eq!(AsideKind::nearest("too-long"), Some(AsideKind::TooLong));
    assert_eq!(AsideKind::nearest("dead"), None);
}

#[test]
fn an_aside_says_its_kind_and_its_reason() {
    let set_aside = Aside::new(AsideKind::Unreadable, "it has no text");
    assert_eq!(set_aside.kind(), AsideKind::Unreadable);
    assert_eq!(set_aside.reason(), "it has no text");
    assert_eq!(set_aside.to_string(), "unreadable: it has no text");
}

#[test]
fn a_try_past_the_last_is_set_aside_as_lapsed_and_the_last_is_not() {
    assert_eq!(Aside::lapsed(&STANDARD_TRIES, 5), None);
    let lapsed = Aside::lapsed(&STANDARD_TRIES, 6).unwrap();
    assert_eq!(lapsed.kind(), AsideKind::Lapsed);
    assert_eq!(
        lapsed.reason(),
        "its last try, 5 of 5, stopped without an answer"
    );
    let once = STANDARD_TRIES.once();
    assert_eq!(Aside::lapsed(&once, 1), None);
    assert_eq!(Aside::lapsed(&once, 2).unwrap().kind(), AsideKind::Lapsed);
}
