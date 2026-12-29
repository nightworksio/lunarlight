use std::time::Duration;

use lunarlight_testkit::exchange::response as answer;

use super::*;

fn limited(seconds: Option<u64>, in_body: bool) -> Said {
    Said::Limited {
        wait: seconds.map(Duration::from_secs),
        in_body,
    }
}

#[test]
fn a_failure_that_may_pass_is_any_500_but_501_and_a_408() {
    for status in [408, 500, 502, 503, 504, 599] {
        assert_eq!(
            heard(&answer(status, &[], ""), &[], true),
            Said::Failing(None),
            "{status}"
        );
    }
    for status in [200, 400, 404, 409, 410, 501, 600] {
        assert_eq!(
            heard(&answer(status, &[], ""), &[], true),
            Said::Answered,
            "{status}"
        );
    }
    let named = answer(408, &[("Retry-After", "7")], "");
    assert_eq!(
        heard(&named, &[], true),
        Said::Failing(Some(Duration::from_secs(7)))
    );
}

#[test]
fn a_rate_limit_reads_its_reset_only_where_asked() {
    let reset = answer(429, &[("RateLimit-Reset", "45")], "");
    assert_eq!(heard(&reset, &[], true), limited(Some(45), false));
    assert_eq!(heard(&reset, &[], false), limited(None, false));
    let after = answer(429, &[("Retry-After", "3"), ("RateLimit-Reset", "45")], "");
    assert_eq!(heard(&after, &[], false), limited(Some(3), false));
    // A failure names no reset, whatever its fields say.
    let failing = answer(503, &[("RateLimit-Reset", "45")], "");
    assert_eq!(heard(&failing, &[], true), Said::Failing(None));
}

#[test]
fn a_forbidden_is_a_rate_limit_where_it_says_so_and_else_the_credential() {
    assert_eq!(heard(&answer(403, &[], ""), &[], true), Said::Forbidden);
    let none_left = answer(403, &[("X-RateLimit-Remaining", "0")], "");
    assert_eq!(heard(&none_left, &[], true), limited(None, false));
    let wait = Hint::seconds(["wait"]);
    let hinted = answer(403, &[], r#"{"wait": 9}"#);
    assert_eq!(heard(&hinted, &[wait], true), limited(Some(9), false));
}

#[test]
fn a_hint_reads_a_refusal_in_the_body_of_any_status() {
    let limits = Hint::rate_limited(["error"], "slow down");
    let body = answer(200, &[], r#"{"error": "slow down"}"#);
    assert_eq!(
        heard(&body, std::slice::from_ref(&limits), true),
        limited(None, true)
    );
    let named = answer(200, &[("Retry-After", "2")], r#"{"error": "slow down"}"#);
    assert_eq!(heard(&named, &[limits], true), limited(Some(2), true));
}
