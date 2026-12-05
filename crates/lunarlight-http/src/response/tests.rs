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

/// RFC 8594, section 3.
#[test]
fn a_sunset_is_the_http_date_it_names() {
    let sunset = |value| answered(&[("Sunset", value)]).sunset();
    assert_eq!(
        sunset("Sat, 31 Dec 2018 23:59:59 GMT"),
        Some(at("2018-12-31T23:59:59Z"))
    );
    assert_eq!(sunset("@1546300799"), None);
    assert_eq!(sunset("soon"), None);
    assert_eq!(answered(&[]).sunset(), None);
}

/// RFC 9745, section 2.1.
#[test]
fn a_deprecation_is_the_structured_date_it_names_sent_once() {
    let deprecated = |values: &[&str]| {
        let fields: Vec<(&str, &str)> =
            values.iter().map(|value| ("Deprecation", *value)).collect();
        answered(&fields).deprecation()
    };
    assert_eq!(
        deprecated(&["@1688169599"]),
        Some(at("2023-06-30T23:59:59Z"))
    );
    assert_eq!(deprecated(&["@1688169599", "@1688169599"]), None);
    assert_eq!(deprecated(&["true"]), None);
    assert_eq!(deprecated(&["Sun, 11 Nov 2018 23:59:59 GMT"]), None);
    assert_eq!(deprecated(&[]), None);
}

#[test]
fn every_link_of_every_link_field_is_read_in_order() {
    let response = answered(&[
        ("Link", r#"<https://api.example/items?page=2>; rel="next""#),
        ("Deprecation", "@1688169599"),
        (
            "link",
            r#"<https://developer.example.com/deprecation>; rel="deprecation"; type="text/html""#,
        ),
    ]);
    let links = response.links().unwrap();
    let targets: Vec<String> = links
        .iter()
        .map(|link| link.target().expose().to_string())
        .collect();
    assert_eq!(
        targets,
        [
            "https://api.example/items?page=2",
            "https://developer.example.com/deprecation"
        ]
    );
    assert!(links[0].is("next") && links[1].is("deprecation"));
    assert_eq!(answered(&[]).links(), Ok(Vec::new()));
    assert_eq!(
        answered(&[("Link", "</a>"), ("Link", "nowhere")]).links(),
        Err(LinkError::Malformed)
    );
}

/// Each field may stay within the bounds while all of them together do not.
#[test]
fn the_links_of_all_fields_together_are_held_to_the_bounds() {
    let long = format!("</a>{}", " ".repeat(MOST_BYTES / 2 - 4));
    let halves = |extra: &str| {
        answered(&[("Link", long.as_str()), ("Link", &format!("{long}{extra}"))]).links()
    };
    assert_eq!(halves("").map(|links| links.len()), Ok(2));
    assert_eq!(halves(" "), Err(LinkError::TooLong));

    let half = vec!["</a>"; MOST_LINKS / 2].join(",");
    let counted = |extra: &str| {
        answered(&[("Link", half.as_str()), ("Link", &format!("{half}{extra}"))]).links()
    };
    assert_eq!(counted("").map(|links| links.len()), Ok(MOST_LINKS));
    assert_eq!(counted(",</b>"), Err(LinkError::TooMany));
}

#[test]
fn a_deprecation_and_a_sunset_are_shown_and_a_link_is_not() {
    let response = answered(&[
        ("Deprecation", "@1688169599"),
        ("Sunset", "Sat, 31 Dec 2018 23:59:59 GMT"),
        ("Link", "<https://cdn.example/x?sig=abc>; rel=next"),
    ]);
    assert_eq!(
        response.headers.to_string(),
        "Deprecation: @1688169599\nSunset: Sat, 31 Dec 2018 23:59:59 GMT\nLink: [REDACTED]"
    );
}
