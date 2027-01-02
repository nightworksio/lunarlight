use lunarlight_http::Headers;
use lunarlight_secret::SecretText;

use super::*;
use crate::testing::answered;

const SECOND: Duration = Duration::from_secs(1);

fn with_body(status: u16, body: &str) -> Response {
    Response::new(status, Headers::new(), body)
}

fn unanswered(how: UnansweredKind) -> Result<Response, HttpError> {
    Err(HttpError::new(
        how,
        &SecretText::plain("https://api.example/notes"),
        "the test says so",
    ))
}

fn again(retry: Retry, sent: u32, answer: &Result<Response, HttpError>) -> Option<Duration> {
    alike(&retry, sent, answer, &[])
}

/// The wait `retry` answers for `answer`, which it answers alike whether it
/// is handed the answer or what was heard of it.
fn alike(
    retry: &Retry,
    sent: u32,
    answer: &Result<Response, HttpError>,
    hints: &[Hint],
) -> Option<Duration> {
    let heard = match answer {
        Ok(response) => Heard::Answered {
            status: response.status,
            headers: &response.headers,
            body: response.body.as_deref(),
        },
        Err(error) => Heard::Unanswered(error.unanswered()),
    };
    let wait = retry.again(sent, answer, hints);
    assert_eq!(retry.again_heard(sent, heard, hints), wait, "{heard:?}");
    wait
}

#[test]
fn the_standard_is_two_more_tries_a_second_apart_and_doubling_and_never_is_none() {
    assert_eq!(
        Retry::STANDARD,
        Retry {
            attempts: 3,
            wait: SECOND,
            longest: Duration::from_secs(60),
            timed_out: false,
            reset: true,
        }
    );
    assert_eq!(
        Retry::NEVER,
        Retry {
            attempts: 1,
            ..Retry::STANDARD
        }
    );
}

#[test]
fn a_failure_that_may_pass_is_waited_on_doubling_each_time() {
    let retry = Retry {
        attempts: 4,
        ..Retry::STANDARD
    };
    for answer in [
        Ok(answered(500, &[])),
        Ok(answered(502, &[])),
        Ok(answered(599, &[])),
        unanswered(UnansweredKind::Unconnected),
        unanswered(UnansweredKind::Broken),
    ] {
        assert_eq!(again(retry, 0, &answer), Some(SECOND), "{answer:?}");
        assert_eq!(again(retry, 1, &answer), Some(SECOND * 2), "{answer:?}");
        assert_eq!(again(retry, 2, &answer), Some(SECOND * 4), "{answer:?}");
        assert_eq!(again(retry, 3, &answer), None, "{answer:?}");
    }
}

#[test]
fn a_request_that_timed_out_is_backed_off_where_the_caller_asks_and_not_sent_again_where_not() {
    let timed_out = unanswered(UnansweredKind::TimedOut);
    let asked = Retry {
        attempts: 4,
        timed_out: true,
        ..Retry::STANDARD
    };
    assert_eq!(again(asked, 0, &timed_out), Some(SECOND));
    assert_eq!(again(asked, 1, &timed_out), Some(SECOND * 2));
    assert_eq!(again(asked, 2, &timed_out), Some(SECOND * 4));
    assert_eq!(again(asked, 3, &timed_out), None);
    // The wait is the sender's own, and so moved where it is jittered.
    assert_eq!(
        asked.decide(0, &timed_out, &[]),
        Some(Wait::Chosen {
            after: SECOND,
            longest: asked.longest
        })
    );
    assert_eq!(again(Retry::STANDARD, 0, &timed_out), None);
    // It says nothing of any other way to go unanswered.
    let refused = unanswered(UnansweredKind::Refused);
    assert_eq!(again(asked, 0, &refused), None);
    assert_eq!(
        again(Retry::STANDARD, 0, &unanswered(UnansweredKind::Broken)),
        again(asked, 0, &unanswered(UnansweredKind::Broken))
    );
}

#[test]
fn a_request_timeout_is_sent_again_as_a_failure_of_the_server_s_own_is() {
    let given_up = Ok(answered(408, &[]));
    assert_eq!(again(Retry::STANDARD, 0, &given_up), Some(SECOND));
    assert_eq!(again(Retry::STANDARD, 1, &given_up), Some(SECOND * 2));
    let named = Ok(answered(408, &[("Retry-After", "5")]));
    assert_eq!(again(Retry::STANDARD, 0, &named), Some(SECOND * 5));
}

#[test]
fn a_success_or_a_lasting_failure_is_not_sent_again() {
    for answer in [
        Ok(answered(200, &[])),
        Ok(answered(304, &[])),
        Ok(answered(403, &[])),
        Ok(answered(403, &[("X-RateLimit-Remaining", "1")])),
        Ok(answered(429, &[])),
        Ok(answered(429, &[("x-ratelimit-remaining", "0")])),
        Ok(answered(404, &[("Retry-After", "1")])),
        Ok(answered(499, &[])),
        Ok(answered(501, &[])),
        Ok(answered(501, &[("Retry-After", "1")])),
        Ok(answered(600, &[])),
        unanswered(UnansweredKind::Refused),
        unanswered(UnansweredKind::TimedOut),
    ] {
        assert_eq!(again(Retry::STANDARD, 0, &answer), None, "{answer:?}");
    }
    assert_eq!(again(Retry::NEVER, 0, &Ok(answered(503, &[]))), None);
}

#[test]
fn a_wait_an_answer_asks_for_is_waited_out_up_to_the_longest() {
    for limited in [403, 429] {
        assert_eq!(
            again(
                Retry::STANDARD,
                0,
                &Ok(answered(limited, &[("Retry-After", "30")]))
            ),
            Some(SECOND * 30),
            "{limited}"
        );
    }
    let asked = |after| Ok(answered(503, &[("Retry-After", after)]));
    assert_eq!(again(Retry::STANDARD, 0, &asked("7")), Some(SECOND * 7));
    assert_eq!(again(Retry::STANDARD, 1, &asked("60")), Some(SECOND * 60));
    assert_eq!(again(Retry::STANDARD, 0, &asked("61")), None);
    assert_eq!(again(Retry::STANDARD, 0, &asked("0")), Some(Duration::ZERO));
    // A wait it names is taken as it is named, and not doubled.
    let patient = Retry {
        attempts: 4,
        ..Retry::STANDARD
    };
    assert_eq!(again(patient, 2, &asked("3")), Some(SECOND * 3));
}

#[test]
fn a_rate_limit_that_resets_is_waited_for_where_the_answer_refuses_for_it() {
    let reset = ("X-RateLimit-Reset-After", "12");
    assert_eq!(
        again(Retry::STANDARD, 0, &Ok(answered(429, &[reset]))),
        Some(SECOND * 12)
    );
    assert_eq!(
        again(
            Retry::STANDARD,
            0,
            &Ok(answered(403, &[("X-RateLimit-Remaining", "0"), reset]))
        ),
        Some(SECOND * 12)
    );
    // A 403 with requests left refuses the credential.
    assert_eq!(
        again(
            Retry::STANDARD,
            0,
            &Ok(answered(403, &[("X-RateLimit-Remaining", "3"), reset]))
        ),
        None
    );
    assert_eq!(
        again(Retry::STANDARD, 0, &Ok(answered(403, &[reset]))),
        None
    );
    // A reset is no request to wait on a server's own failure.
    assert_eq!(
        again(Retry::STANDARD, 0, &Ok(answered(503, &[reset]))),
        Some(SECOND)
    );
    // A Retry-After goes before the reset.
    assert_eq!(
        again(
            Retry::STANDARD,
            0,
            &Ok(answered(429, &[reset, ("Retry-After", "5")]))
        ),
        Some(SECOND * 5)
    );
    let long = ("X-RateLimit-Reset-After", "61");
    assert_eq!(again(Retry::STANDARD, 0, &Ok(answered(429, &[long]))), None);
}

#[test]
fn where_the_reset_is_not_read_only_retry_after_and_the_hints_name_a_wait() {
    let alone = Retry {
        reset: false,
        ..Retry::STANDARD
    };
    let reset = ("X-RateLimit-Reset-After", "12");
    for fields in [
        [reset],
        [("RateLimit-Reset", "12")],
        [("X-RateLimit-Reset", "12")],
    ] {
        let limited = Ok(answered(429, &fields));
        assert_eq!(again(Retry::STANDARD, 0, &limited), Some(SECOND * 12));
        assert_eq!(again(alone, 0, &limited), None, "{fields:?}");
    }
    // A 403 with none left is a rate limit still, and names no wait.
    let none_left = Ok(answered(403, &[("X-RateLimit-Remaining", "0"), reset]));
    assert_eq!(again(alone, 0, &none_left), None);
    // Retry-After and a hint name a wait all the same.
    let after = Ok(answered(429, &[reset, ("Retry-After", "5")]));
    assert_eq!(again(alone, 0, &after), Some(SECOND * 5));
    let after = Ok(answered(403, &[("Retry-After", "5")]));
    assert_eq!(again(alone, 0, &after), Some(SECOND * 5));
    let hinted = Ok(Response::new(
        429,
        Headers::received([reset]),
        r#"{"retry_after": 2}"#,
    ));
    let hints = [Hint::seconds(["retry_after"])];
    assert_eq!(alike(&alone, 0, &hinted, &hints), Some(SECOND * 2));
    // A refusal in the body that names no other wait is backed off, its
    // reset passed over.
    let limited = Hint::rate_limited(["errors", "type"], "RATE_LIMITED");
    let refused = Ok(Response::new(
        200,
        Headers::received([reset]),
        r#"{"errors": [{"type": "RATE_LIMITED"}]}"#,
    ));
    let hints = [limited];
    assert_eq!(
        alike(&Retry::STANDARD, 0, &refused, &hints),
        Some(SECOND * 12)
    );
    assert_eq!(alike(&alone, 0, &refused, &hints), Some(SECOND));
    assert_eq!(alike(&alone, 1, &refused, &hints), Some(SECOND * 2));
    // A server's own failure is waited for as it always is.
    let failed = Ok(answered(503, &[reset]));
    assert_eq!(again(alone, 0, &failed), Some(SECOND));
}

#[test]
fn a_wait_its_body_names_goes_before_the_fields_and_the_first_hint_that_reads_one_is_taken() {
    let hints = [
        Hint::millis(["retry_after_ms"]),
        Hint::seconds(["retry_after"]),
    ];
    let again = |answer: &Result<Response, HttpError>| alike(&Retry::STANDARD, 0, answer, &hints);
    assert_eq!(
        again(&Ok(with_body(429, r#"{"retry_after": 2}"#))),
        Some(SECOND * 2)
    );
    assert_eq!(
        again(&Ok(with_body(
            429,
            r#"{"retry_after": 2, "retry_after_ms": 500}"#
        ))),
        Some(Duration::from_millis(500))
    );
    let both = Ok(Response::new(
        429,
        Headers::received([("Retry-After", "9")]),
        r#"{"retry_after": 2}"#,
    ));
    assert_eq!(again(&both), Some(SECOND * 2));
    // A 403 that names a wait in its body refuses for the rate limit.
    assert_eq!(
        again(&Ok(with_body(403, r#"{"retry_after": 3}"#))),
        Some(SECOND * 3)
    );
    assert_eq!(
        again(&Ok(with_body(503, r#"{"retry_after": 4}"#))),
        Some(SECOND * 4)
    );
    assert_eq!(again(&Ok(with_body(429, r#"{"retry_after": 61}"#))), None);
    assert_eq!(again(&Ok(with_body(403, r#"{"message": "no"}"#))), None);
    // Without the hints, the body is not read.
    assert_eq!(
        alike(
            &Retry::STANDARD,
            0,
            &Ok(with_body(429, r#"{"retry_after": 2}"#)),
            &[]
        ),
        None
    );
}

#[test]
fn a_doubled_wait_is_never_longer_than_the_longest() {
    let retry = Retry {
        attempts: 9,
        wait: SECOND * 4,
        longest: SECOND * 10,
        ..Retry::STANDARD
    };
    let failed = Ok(answered(500, &[]));
    assert_eq!(again(retry, 0, &failed), Some(SECOND * 4));
    assert_eq!(again(retry, 1, &failed), Some(SECOND * 8));
    assert_eq!(again(retry, 2, &failed), Some(SECOND * 10));
    assert_eq!(again(retry, 7, &failed), Some(SECOND * 10));
    assert_eq!(retry.backed_off(31), SECOND * 10);
    assert_eq!(retry.backed_off(32), SECOND * 10);
    assert_eq!(retry.backed_off(u32::MAX), SECOND * 10);
    let huge = Retry {
        wait: Duration::MAX,
        longest: Duration::MAX,
        ..retry
    };
    // A wait is whole milliseconds, and the longest is the most there are.
    let most = Duration::from_millis(u64::MAX);
    assert_eq!(huge.backed_off(0), most);
    assert_eq!(huge.backed_off(1), most);
}

#[test]
fn an_answer_a_hint_reads_as_refused_for_the_rate_limit_waits_for_its_reset_whatever_its_status() {
    let limited = Hint::rate_limited(["errors", "type"], "RATE_LIMITED");
    let body = r#"{"errors": [{"type": "RATE_LIMITED", "message": "API rate limit exceeded"}]}"#;
    let refused = |headers: &[(&str, &str)]| {
        Ok(Response::new(
            200,
            Headers::received(headers.iter().copied()),
            body,
        ))
    };
    let reset = ("X-RateLimit-Reset-After", "12");
    let hints = [limited.clone()];
    assert_eq!(
        alike(
            &Retry::STANDARD,
            0,
            &refused(&[("X-RateLimit-Remaining", "0"), reset]),
            &hints
        ),
        Some(SECOND * 12)
    );
    // Without the hint, a 200 is a success.
    assert_eq!(
        again(
            Retry::STANDARD,
            0,
            &refused(&[("X-RateLimit-Remaining", "0"), reset])
        ),
        None
    );
    // Naming no wait, it is backed off as a server's own failure is, held
    // to the longest wait.
    assert_eq!(
        alike(&Retry::STANDARD, 0, &refused(&[]), &hints),
        Some(SECOND)
    );
    assert_eq!(
        Retry::STANDARD.decide(1, &refused(&[]), &hints),
        Some(Wait::Chosen {
            after: SECOND * 2,
            longest: Retry::STANDARD.longest
        })
    );
    let short = Retry {
        attempts: 10,
        longest: SECOND * 3,
        ..Retry::STANDARD
    };
    assert_eq!(alike(&short, 4, &refused(&[]), &hints), Some(SECOND * 3));
    // A 429 naming no wait is still not asked again.
    let plain = Ok(Response::new(429, Headers::new(), r#"{"data": {}}"#));
    assert_eq!(alike(&Retry::STANDARD, 0, &plain, &hints), None);
    // A Retry-After, or a wait another hint reads, goes before the reset.
    assert_eq!(
        alike(
            &Retry::STANDARD,
            0,
            &refused(&[reset, ("Retry-After", "5")]),
            &hints
        ),
        Some(SECOND * 5)
    );
    let with_wait = r#"{"errors": [{"type": "RATE_LIMITED"}], "retry_after": 2}"#;
    assert_eq!(
        alike(
            &Retry::STANDARD,
            0,
            &Ok(Response::new(200, Headers::received([reset]), with_wait)),
            &[Hint::seconds(["retry_after"]), limited.clone()]
        ),
        Some(SECOND * 2)
    );
    // A reset later than the longest wait is not waited for.
    let long = ("X-RateLimit-Reset-After", "61");
    assert_eq!(alike(&Retry::STANDARD, 0, &refused(&[long]), &hints), None);
    // Its tries run out as any other's do.
    assert_eq!(alike(&Retry::STANDARD, 2, &refused(&[reset]), &hints), None);
    // A server's own failure the hint reads as a rate limit naming no wait
    // is backed off.
    let failed = Ok(Response::new(503, Headers::new(), body));
    assert_eq!(alike(&Retry::STANDARD, 0, &failed, &hints), Some(SECOND));
    // Where the body says nothing of the rate limit, the status decides.
    let fine = Ok(Response::new(
        200,
        Headers::received([reset]),
        r#"{"data": {}}"#,
    ));
    assert_eq!(alike(&Retry::STANDARD, 0, &fine, &hints), None);
    let busy = Ok(Response::new(503, Headers::new(), r#"{"data": {}}"#));
    assert_eq!(alike(&Retry::STANDARD, 0, &busy, &hints), Some(SECOND));
}

#[test]
fn what_was_heard_is_decided_over_as_the_answer_is() {
    let headers = Headers::received([("Retry-After", "3"), ("Set-Cookie", "session=hunter2")]);
    let limited = |body| Heard::Answered {
        status: 429,
        headers: &headers,
        body,
    };
    let retry = Retry::STANDARD;
    assert_eq!(retry.again_heard(0, limited(None), &[]), Some(SECOND * 3));
    let hints = [Hint::seconds(["wait"])];
    let body = Some(&br#"{"wait": 5}"#[..]);
    assert_eq!(
        retry.again_heard(0, limited(body), &hints),
        Some(SECOND * 5)
    );
    // Without its body a hint reads nothing, and the header names the wait.
    assert_eq!(
        retry.again_heard(0, limited(None), &hints),
        Some(SECOND * 3)
    );
    let broken = Heard::Unanswered(UnansweredKind::Broken);
    assert_eq!(retry.again_heard(0, broken, &[]), Some(SECOND));
    assert_eq!(retry.again_heard(2, broken, &[]), None);
    let timed_out = Heard::Unanswered(UnansweredKind::TimedOut);
    assert_eq!(retry.again_heard(0, timed_out, &[]), None);

    let shown = format!("{:?} {broken:?}", limited(Some(b"token=hunter2")));
    assert!(!shown.contains("hunter2"), "{shown}");
    assert!(shown.contains("429"), "{shown}");
    assert!(shown.contains("Some(13)"), "{shown}");
    assert!(shown.contains("Unanswered(Broken)"), "{shown}");
}

#[test]
fn a_wait_the_answer_named_is_told_from_one_the_sender_chose() {
    let named = Ok(Response::new(
        503,
        Headers::received([("Retry-After", "5")]),
        "",
    ));
    assert_eq!(
        Retry::STANDARD.decide(0, &named, &[]),
        Some(Wait::Named(SECOND * 5))
    );
    assert_eq!(Wait::Named(SECOND * 5).after(), SECOND * 5);
    let chosen = Wait::Chosen {
        after: SECOND,
        longest: SECOND * 2,
    };
    assert_eq!(chosen.after(), SECOND);
}

#[test]
fn an_answer_too_long_to_read_is_sent_again_as_any_other_of_its_status() {
    // The body says nothing either way, so only the status and the headers
    // decide; a caller that will not ask again says so in its own decision.
    let unread = Ok(with_body(503, "a long page").within(4));
    assert_eq!(again(Retry::STANDARD, 0, &unread), Some(SECOND));
    let unread_ok = Ok(with_body(200, "a long page").within(4));
    assert_eq!(again(Retry::STANDARD, 0, &unread_ok), None);
}
