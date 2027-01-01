use lunarlight_testkit::exchange::response;

use super::*;

fn answered(status: u16, headers: &[(&str, &str)]) -> Answer {
    Answer::read(&response(status, headers, b""))
}

#[test]
fn a_push_taken_is_created() {
    for status in [200, 201, 202, 204, 299] {
        assert_eq!(answered(status, &[]), Answer::Created, "{status}");
    }
}

#[test]
fn a_subscription_that_is_no_more_is_gone() {
    for status in [404, 410] {
        let answer = answered(status, &[]);
        assert_eq!(answer, Answer::Gone);
        assert!(answer.is_gone());
    }
    assert!(!answered(201, &[]).is_gone());
}

#[test]
fn each_status_a_push_service_answers_is_read() {
    assert_eq!(answered(413, &[]), Answer::TooLarge);
    assert_eq!(answered(401, &[]), Answer::Unauthorized);
    assert_eq!(answered(403, &[]), Answer::Unauthorized);
    assert_eq!(
        answered(403, &[("Retry-After", "9")]),
        Answer::RateLimited {
            retry_after: Some(Duration::from_secs(9))
        }
    );
    assert_eq!(
        answered(400, &[]),
        Answer::Other {
            status: 400,
            retry_after: None
        }
    );
    assert_eq!(
        answered(301, &[("Location", "https://elsewhere.example")]),
        Answer::Other {
            status: 301,
            retry_after: None
        }
    );
}

#[test]
fn a_rate_limit_and_a_failure_say_how_long_to_wait() {
    let limited = answered(429, &[("Retry-After", "120")]);
    assert_eq!(
        limited,
        Answer::RateLimited {
            retry_after: Some(Duration::from_secs(120))
        }
    );
    assert_eq!(limited.retry_after(), Some(Duration::from_secs(120)));
    let dated = answered(
        429,
        &[
            ("Date", "Wed, 09 Dec 2026 12:00:00 GMT"),
            ("Retry-After", "Wed, 09 Dec 2026 12:01:30 GMT"),
        ],
    );
    assert_eq!(dated.retry_after(), Some(Duration::from_secs(90)));
    assert_eq!(answered(429, &[]).retry_after(), None);
    let down = answered(503, &[("Retry-After", "30")]);
    assert_eq!(
        down,
        Answer::Other {
            status: 503,
            retry_after: Some(Duration::from_secs(30))
        }
    );
    for answer in [
        Answer::Created,
        Answer::Gone,
        Answer::TooLarge,
        Answer::Unauthorized,
    ] {
        assert_eq!(answer.retry_after(), None);
    }
    assert_eq!(answered(201, &[("Retry-After", "5")]).retry_after(), None);
}

#[test]
fn each_answer_has_its_name() {
    let cases = [
        (Answer::Created, "created"),
        (Answer::Gone, "gone"),
        (Answer::TooLarge, "too_large"),
        (Answer::RateLimited { retry_after: None }, "rate_limited"),
        (Answer::Unauthorized, "unauthorized"),
        (
            Answer::Other {
                status: 500,
                retry_after: None,
            },
            "other",
        ),
    ];
    for (answer, name) in cases {
        assert_eq!(answer.name(), name);
    }
}
