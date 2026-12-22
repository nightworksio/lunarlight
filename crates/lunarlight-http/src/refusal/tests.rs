use super::*;
use crate::Headers;

fn refusal(status: u16, headers: &[(&str, &str)]) -> Option<Refusal> {
    Response::new(status, Headers::received(headers.iter().copied()), "").refusal()
}

#[test]
fn a_success_is_no_refusal() {
    for status in [200, 201, 204, 299] {
        assert_eq!(refusal(status, &[]), None, "{status}");
    }
}

#[test]
fn each_status_is_the_refusal_it_names() {
    let cases = [
        (401, Refusal::Unauthorized),
        (403, Refusal::Unauthorized),
        (402, Refusal::Quota),
        (429, Refusal::RateLimited),
        (503, Refusal::Overloaded),
        (413, Refusal::TooLarge),
        (404, Refusal::Gone),
        (410, Refusal::Gone),
        (408, Refusal::ServerError),
        (500, Refusal::ServerError),
        (502, Refusal::ServerError),
        (504, Refusal::ServerError),
        (599, Refusal::ServerError),
        (501, Refusal::Rejected),
        (400, Refusal::Rejected),
        (409, Refusal::Rejected),
        (422, Refusal::Rejected),
        (499, Refusal::Rejected),
        (100, Refusal::Rejected),
        (302, Refusal::Rejected),
        (304, Refusal::Rejected),
    ];
    for (status, kind) in cases {
        assert_eq!(refusal(status, &[]), Some(kind), "{status}");
    }
}

#[test]
fn a_403_that_asks_for_a_wait_or_has_none_left_is_a_rate_limit() {
    let waits = [("Retry-After", "30")];
    let spent = [("X-RateLimit-Remaining", "0")];
    let left = [("X-RateLimit-Remaining", "1")];
    assert_eq!(refusal(403, &waits), Some(Refusal::RateLimited));
    assert_eq!(refusal(403, &spent), Some(Refusal::RateLimited));
    assert_eq!(refusal(403, &left), Some(Refusal::Unauthorized));
    // A wait on another status leaves it what its status says.
    assert_eq!(refusal(401, &waits), Some(Refusal::Unauthorized));
    assert_eq!(refusal(503, &waits), Some(Refusal::Overloaded));
}

#[test]
fn a_wait_may_cure_a_limit_an_overload_and_a_failure_alone() {
    let passing = [
        Refusal::RateLimited,
        Refusal::Overloaded,
        Refusal::ServerError,
    ];
    let staying = [
        Refusal::Unauthorized,
        Refusal::Quota,
        Refusal::TooLarge,
        Refusal::Gone,
        Refusal::Rejected,
    ];
    assert!(passing.iter().all(|kind| kind.passes()));
    assert!(staying.iter().all(|kind| !kind.passes()));
}

#[test]
fn each_kind_has_a_name_and_says_what_it_is() {
    let kinds = [
        (
            Refusal::Unauthorized,
            "unauthorized",
            "the service refused the credential",
        ),
        (Refusal::Quota, "quota", "the account has spent what it may"),
        (
            Refusal::RateLimited,
            "rate_limited",
            "the service's rate limit was reached",
        ),
        (
            Refusal::Overloaded,
            "overloaded",
            "the service cannot answer now",
        ),
        (
            Refusal::TooLarge,
            "too_large",
            "the request is larger than the service takes",
        ),
        (Refusal::Gone, "gone", "what the request names is not there"),
        (
            Refusal::ServerError,
            "server_error",
            "the service failed on its side",
        ),
        (
            Refusal::Rejected,
            "rejected",
            "the service refused the request as it is written",
        ),
    ];
    for (kind, name, said) in kinds {
        assert_eq!(kind.name(), name);
        assert_eq!(kind.to_string(), said);
    }
}
