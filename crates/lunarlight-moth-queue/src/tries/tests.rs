use lunarlight_http::{Headers, UnansweredKind};
use lunarlight_secret::SecretText;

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
    let tries = Tries::STANDARD;
    let down = Failure::again("the mail server did not answer");
    assert_eq!(tries.decide(1, &down, None), again(30 * SECOND));
    assert_eq!(tries.decide(2, &down, None), again(60 * SECOND));
    assert_eq!(tries.decide(3, &down, None), again(120 * SECOND));
    assert_eq!(tries.decide(4, &down, None), again(240 * SECOND));
}

#[test]
fn a_wait_the_queue_chose_is_spread_by_the_draw() {
    let tries = Tries::STANDARD;
    let down = Failure::again("down");
    assert_eq!(tries.decide(1, &down, Some(0)), again(15 * SECOND));
    assert_eq!(
        tries.decide(1, &down, Some(32_768)),
        again(Duration::from_millis(22_500))
    );
    let steady = Tries {
        backoff: Backoff {
            jitter: false,
            ..Tries::STANDARD.backoff
        },
        ..Tries::STANDARD
    };
    assert_eq!(steady.decide(1, &down, Some(0)), again(30 * SECOND));
}

#[test]
fn the_wait_is_held_to_the_backoffs_longest() {
    let tries = Tries {
        attempts: 20,
        ..Tries::STANDARD
    };
    let down = Failure::again("down");
    assert_eq!(
        tries.decide(10, &down, None),
        again(Duration::from_mins(15))
    );
}

#[test]
fn the_last_try_that_fails_sets_the_message_aside_with_its_reason() {
    let down = Failure::again("the mail server did not answer");
    let verdict = Tries::STANDARD.decide(5, &down, None);
    assert_eq!(
        aside(&verdict),
        (
            AsideKind::Spent,
            "its last try, 5 of 5, failed: the mail server did not answer"
        )
    );
    let past = Tries::STANDARD.decide(6, &down, None);
    assert_eq!(aside(&past).0, AsideKind::Spent);
}

#[test]
fn a_failure_that_never_passes_is_set_aside_on_its_first_try() {
    let gone = Failure::never("the account is gone");
    assert!(!gone.passes());
    let verdict = Tries::STANDARD.decide(1, &gone, None);
    assert_eq!(aside(&verdict), (AsideKind::Refused, "the account is gone"));
}

#[test]
fn a_wait_the_failure_names_is_waited_unmoved() {
    let busy = Failure::after("busy", Duration::from_hours(2));
    assert!(busy.passes());
    assert_eq!(busy.named(), Some(Duration::from_hours(2)));
    let verdict = Tries::STANDARD.decide(1, &busy, Some(0));
    assert_eq!(verdict, again(Duration::from_hours(2)));
    let longest = Failure::after("busy", Duration::from_hours(12));
    assert_eq!(
        Tries::STANDARD.decide(4, &longest, None),
        again(Duration::from_hours(12))
    );
}

#[test]
fn a_wait_longer_than_the_queue_waits_sets_the_message_aside() {
    let busy = Failure::after("busy", Duration::from_hours(13));
    let verdict = Tries::STANDARD.decide(1, &busy, None);
    assert_eq!(
        aside(&verdict),
        (
            AsideKind::TooLong,
            "it asked to wait 46800s, longer than the 43200s its queue waits: busy"
        )
    );
}

#[test]
fn a_named_wait_on_the_last_try_is_not_waited() {
    let busy = Failure::after("busy", SECOND);
    let verdict = Tries::STANDARD.decide(5, &busy, None);
    assert_eq!(aside(&verdict).0, AsideKind::Spent);
}

#[test]
fn no_attempts_and_once_each_try_a_message_once() {
    let none = Tries {
        attempts: 0,
        ..Tries::STANDARD
    };
    assert_eq!(none.most(), 1);
    assert_eq!(Tries::ONCE.most(), 1);
    assert_eq!(Tries::STANDARD.most(), 5);
    let down = Failure::again("down");
    assert_eq!(aside(&none.decide(1, &down, None)).0, AsideKind::Spent);
    assert_eq!(
        aside(&Tries::ONCE.decide(1, &down, None)),
        (AsideKind::Spent, "its last try, 1 of 1, failed: down")
    );
    assert_eq!(Tries::default(), Tries::STANDARD);
}

#[test]
fn a_reason_is_kept_with_its_credentials_withheld() {
    let said = "connect failed: postgres://app:hunter2@db/app password=hunter2";
    let failure = Failure::again(said);
    assert!(!failure.reason().contains("hunter2"));
    assert!(!failure.to_string().contains("hunter2"));
    assert!(!format!("{failure:?}").contains("hunter2"));
    let verdict = Tries::ONCE.decide(1, &failure, None);
    assert!(!aside(&verdict).1.contains("hunter2"));
    let kept = Aside::new(AsideKind::Refused, said);
    assert!(!kept.to_string().contains("hunter2"));
}

fn answer(status: u16, headers: &[(&str, &str)]) -> Response {
    let headers = Headers::received(headers.iter().copied());
    Response::new(status, headers, "")
}

fn unanswered(kind: UnansweredKind) -> Result<Response, HttpError> {
    let url = SecretText::from("https://api.example/mail");
    Err(HttpError::new(kind, &url, "no answer"))
}

#[test]
fn a_request_that_failed_is_decided_as_pace_decides_it() {
    let retry = Retry::STANDARD;
    let failure = |answer| Failure::answered("the request failed", &answer, &retry, &[]);
    let down = failure(Ok(answer(503, &[])));
    assert!(down.passes());
    assert_eq!(down.named(), None);
    assert_eq!(down.reason(), "the request failed");
    let limited = failure(Ok(answer(429, &[("Retry-After", "120")])));
    assert_eq!(limited.named(), Some(120 * SECOND));
    // A wait longer than the request would wait is the queue's to judge.
    let later = failure(Ok(answer(503, &[("Retry-After", "7200")])));
    assert_eq!(later.named(), Some(Duration::from_hours(2)));
    assert!(!failure(Ok(answer(429, &[]))).passes());
    assert!(!failure(Ok(answer(400, &[]))).passes());
    assert!(!failure(Ok(answer(501, &[]))).passes());
    assert!(failure(unanswered(UnansweredKind::Unconnected)).passes());
    assert!(failure(unanswered(UnansweredKind::Broken)).passes());
    assert!(!failure(unanswered(UnansweredKind::TimedOut)).passes());
    assert!(!failure(unanswered(UnansweredKind::Refused)).passes());
}

#[test]
fn a_request_whose_own_tries_are_none_is_still_judged_by_its_answer() {
    let retry = Retry {
        timed_out: true,
        ..Retry::NEVER
    };
    let timed_out = unanswered(UnansweredKind::TimedOut);
    let failure = Failure::answered("slow", &timed_out, &retry, &[]);
    assert!(failure.passes());
    assert_eq!(failure.named(), None);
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
        ["lapsed", "refused", "spent", "too_long", "unreadable"]
    );
    for kind in AsideKind::ALL {
        assert_eq!(AsideKind::named(kind.name()), Some(kind));
    }
    assert_eq!(AsideKind::named("dead"), None);
    assert_eq!(AsideKind::nearest("too-long"), Some(AsideKind::TooLong));
    assert_eq!(AsideKind::nearest("dead"), None);
    let kinds = [
        Failure::again("down").kind(),
        Failure::after("limited", SECOND).kind(),
        Failure::never("gone").kind(),
    ];
    assert_eq!(kinds, ["again", "after", "never"]);
}

#[test]
fn an_aside_says_its_kind_and_its_reason() {
    let set_aside = Aside::new(AsideKind::Unreadable, "it has no text");
    assert_eq!(set_aside.kind(), AsideKind::Unreadable);
    assert_eq!(set_aside.reason(), "it has no text");
    assert_eq!(set_aside.to_string(), "unreadable: it has no text");
}
