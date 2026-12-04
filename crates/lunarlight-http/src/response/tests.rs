use super::*;
use crate::testing::a_credential;

fn answered(headers: &[(&str, &str)]) -> Response {
    Response::new(429, Headers::received(headers.iter().copied()), "")
}

const SENT: (&str, &str) = ("Date", "Sun, 08 Nov 2026 22:00:00 GMT");

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

#[test]
fn only_a_2xx_status_succeeded() {
    let succeeded = |status| Response::new(status, Headers::new(), "").succeeded();
    assert!(succeeded(200));
    assert!(succeeded(204));
    for status in [199, 300, 401, 500] {
        assert!(!succeeded(status), "{status}");
    }
}

#[test]
fn a_body_is_held_whole_or_not_at_all() {
    let response = Response::new(200, answered(&[SENT]).headers, "four");
    assert_eq!(response.body.as_deref(), Some(&b"four"[..]));
    assert_eq!(response.clone().within(4), response);
    let over = response.clone().within(3);
    assert_eq!(over.body, None);
    assert_eq!((over.status, &over.headers), (200, &response.headers));
    assert_eq!(over.within(usize::MAX).body, None);
}

#[test]
fn retry_after_names_seconds_or_a_date_measured_from_the_answer_s_own() {
    let after = |value| answered(&[SENT, ("Retry-After", value)]).retry_after();
    assert_eq!(after("120"), Some(Duration::from_secs(120)));
    assert_eq!(after(" 1.5 "), Some(Duration::from_millis(1_500)));
    assert_eq!(after("0"), Some(Duration::ZERO));
    assert_eq!(
        after("Sun, 08 Nov 2026 22:05:00 GMT"),
        Some(Duration::from_mins(5))
    );
    for unread in [
        "-1",
        "NaN",
        "inf",
        "1e300",
        "soon",
        "Sun, 08 Nov 2026 21:59:59 GMT",
    ] {
        assert_eq!(after(unread), None, "{unread}");
    }
    assert_eq!(answered(&[]).retry_after(), None);
    let undated = answered(&[("retry-after", "Sun, 08 Nov 2026 22:05:00 GMT")]);
    assert_eq!(undated.retry_after(), None);
    assert_eq!(
        answered(&[("retry-after", "7")]).retry_after(),
        Some(Duration::from_secs(7))
    );
}

#[test]
fn a_wait_until_a_time_is_measured_from_the_answer_s_date() {
    let sent = answered(&[SENT]);
    assert_eq!(sent.date(), Some(at("2026-11-08T22:00:00Z")));
    assert_eq!(
        sent.until(at("2026-11-08T22:00:30Z")),
        Some(Duration::from_secs(30))
    );
    assert_eq!(sent.until(at("2026-11-08T22:00:00Z")), Some(Duration::ZERO));
    assert_eq!(sent.until(at("2026-11-08T21:00:00Z")), None);
    assert_eq!(answered(&[]).until(at("2026-11-08T22:00:30Z")), None);
    assert_eq!(answered(&[("Date", "yesterday")]).date(), None);
}

#[test]
fn a_debugged_response_shows_no_body_and_no_credential() {
    let response = Response::new(
        200,
        Headers::received([
            ("Content-Type", "application/json".to_owned()),
            ("Set-Cookie", a_credential()),
        ]),
        a_credential(),
    );
    let head = "Response { status: 200, headers: {\"Content-Type\": \"application/json\", \
                \"Set-Cookie\": \"[REDACTED]\"}, body:";
    assert_eq!(format!("{response:?}"), format!("{head} 7 bytes }}"));
    assert_eq!(
        format!("{:?}", response.within(0)),
        format!("{head} longer than was read }}")
    );
}
