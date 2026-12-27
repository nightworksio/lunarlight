use super::*;
use crate::challenge;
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
    assert_eq!(response.clone().within(4).body, response.body);
    let over = response.clone().within(3);
    assert_eq!(over.body, None);
    assert_eq!((over.status, &over.headers), (200, &response.headers));
    assert_eq!(over.clone().within(usize::MAX).body, None);
    assert_eq!(over.within(usize::MAX).most, 3);
}

#[test]
fn a_body_read_whole_is_the_same_whatever_limit_held_and_one_too_long_is_not() {
    let response = Response::new(200, Headers::new(), "four");
    assert_eq!(response.clone().within(4), response);
    assert_eq!(response.clone().within(8), response.clone().within(16));
    assert_ne!(response.clone().within(3), response.clone().within(2));
    assert_eq!(
        response.clone().within(3),
        response.clone().within(8).within(3)
    );
    assert_ne!(response.clone().within(3), response);
    let other = Response::new(201, Headers::new(), "four");
    assert_ne!(other.clone().within(3), response.clone().within(3));
    let told = Response::new(200, Headers::received([("Date", "x")]), "four");
    assert_ne!(told.within(3), response.within(3));
}

#[test]
fn a_response_names_the_least_limit_it_was_read_within() {
    let response = Response::new(200, Headers::new(), "four");
    assert_eq!(response.most, usize::MAX);
    assert_eq!(response.too_long(), None);
    // What sends a request on may read less than the request asked for:
    // the limit that held is the lesser, whichever came first.
    let held = response.clone().within(8).within(3);
    assert_eq!((held.most, held.body.as_deref()), (3, None));
    assert_eq!(held.too_long(), Some(TooLong::new(3)));
    let held = response.clone().within(3).within(8);
    assert_eq!((held.most, held.too_long()), (3, Some(TooLong::new(3))));
    let whole = response.within(4);
    assert_eq!((whole.most, whole.too_long()), (4, None));
}

/// The length `headers` announce on an answer of `status`.
fn announced(status: u16, headers: &[(&str, &str)]) -> Option<u64> {
    let headers = Headers::received(headers.iter().copied());
    Response::new(status, headers, "").announced_length()
}

#[test]
fn a_length_is_announced_by_content_length_in_decimal_digits() {
    let length = |value| announced(200, &[("Content-Length", value)]);
    assert_eq!(length("1048576"), Some(1_048_576));
    assert_eq!(length("0"), Some(0));
    assert_eq!(length(" \t12\t "), Some(12));
    assert_eq!(length("007"), Some(7));
    assert_eq!(length("18446744073709551615"), Some(u64::MAX));
    for unread in [
        "",
        " ",
        "+1",
        "-1",
        "1e3",
        "0x10",
        "1.0",
        "１２",
        "18446744073709551616",
    ] {
        assert_eq!(length(unread), None, "{unread:?}");
    }
    assert_eq!(announced(200, &[]), None);
    assert_eq!(announced(200, &[("Content-Type", "text/plain")]), None);
}

#[test]
fn the_one_length_may_be_repeated_and_two_lengths_announce_none() {
    let lengths = |headers: &[(&str, &str)]| announced(200, headers);
    assert_eq!(lengths(&[("Content-Length", "6, 6")]), Some(6));
    assert_eq!(
        lengths(&[("content-length", "6"), ("CONTENT-LENGTH", "6")]),
        Some(6)
    );
    assert_eq!(
        lengths(&[("Content-Length", "6,6"), ("Content-Length", "6")]),
        Some(6)
    );
    assert_eq!(lengths(&[("Content-Length", "6, 7")]), None);
    assert_eq!(
        lengths(&[("Content-Length", "6"), ("Content-Length", "7")]),
        None
    );
    assert_eq!(lengths(&[("Content-Length", "6,")]), None);
    assert_eq!(
        lengths(&[("Content-Length", "6"), ("Content-Length", "x")]),
        None
    );
}

#[test]
fn a_status_with_no_content_announces_no_length() {
    let length = |status| announced(status, &[("Content-Length", "12")]);
    for none in [100, 101, 103, 199, 204, 304] {
        assert_eq!(length(none), None, "{none}");
    }
    for some in [200, 201, 203, 205, 206, 299, 300, 302, 303, 305, 404, 500] {
        assert_eq!(length(some), Some(12), "{some}");
    }
}

#[test]
fn a_coded_body_announces_no_length() {
    for coding in ["Content-Encoding", "Transfer-Encoding"] {
        for value in ["gzip", "chunked", "identity", ""] {
            let headers = [("Content-Length", "12"), (coding, value)];
            assert_eq!(announced(200, &headers), None, "{coding}: {value}");
        }
    }
    let other = [("Content-Length", "12"), ("Content-Language", "en")];
    assert_eq!(announced(200, &other), Some(12));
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
        "+5",
        "1e3",
        ".5",
        "5.",
        "0x10",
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
fn a_rate_limit_resets_after_the_seconds_its_fields_name() {
    let reset = |headers: &[(&str, &str)]| answered(headers).rate_limit_reset();
    assert_eq!(
        reset(&[("RateLimit-Reset", "30")]),
        Some(Duration::from_secs(30))
    );
    assert_eq!(
        reset(&[("X-RateLimit-Reset-After", "1.5")]),
        Some(Duration::from_millis(1_500))
    );
    assert_eq!(
        reset(&[("x-ratelimit-reset", "432")]),
        Some(Duration::from_secs(432))
    );
    // A wait needs no date to be measured from, and no field is no reset.
    assert_eq!(answered(&[]).rate_limit_reset(), None);
}

#[test]
fn a_rate_limit_resets_at_the_moment_its_field_names_by_the_answer_s_date() {
    let reset = |value| answered(&[SENT, ("X-RateLimit-Reset", value)]).rate_limit_reset();
    let five = Some(Duration::from_mins(5));
    assert_eq!(reset("1794175500"), five);
    assert_eq!(reset("1794175500.5"), Some(Duration::from_millis(300_500)));
    assert_eq!(reset("2026-11-08T22:05:00.000Z"), five);
    // GitLab writes the moment under the IETF draft's name for a wait.
    let gitlab = answered(&[SENT, ("RateLimit-Reset", "1794175500")]);
    assert_eq!(gitlab.rate_limit_reset(), five);
    assert_eq!(reset("Sun, 08 Nov 2026 22:05:00 GMT"), five);
    // A moment already passed, or one with no date to measure it from.
    assert_eq!(reset("1794175199"), None);
    let undated = answered(&[("X-RateLimit-Reset", "1794175500")]);
    assert_eq!(undated.rate_limit_reset(), None);
    assert_eq!(reset("soon"), None);
}

#[test]
fn the_first_rate_limit_field_that_can_be_read_is_the_one_taken() {
    let reset = |headers: &[(&str, &str)]| answered(headers).rate_limit_reset();
    let all = [
        ("X-RateLimit-Reset", "3"),
        ("X-RateLimit-Reset-After", "2"),
        ("RateLimit-Reset", "1"),
    ];
    assert_eq!(reset(&all), Some(Duration::from_secs(1)));
    assert_eq!(reset(&all[..2]), Some(Duration::from_secs(2)));
    let unread = [
        ("RateLimit-Reset", "soon"),
        ("X-RateLimit-Reset-After", "later"),
        ("X-RateLimit-Reset", "3"),
    ];
    assert_eq!(reset(&unread), Some(Duration::from_secs(3)));
    assert_eq!(reset(&unread[..2]), None);
}

#[test]
fn the_requests_a_rate_limit_has_left_are_the_count_its_field_names() {
    let left = |headers: &[(&str, &str)]| answered(headers).rate_limit_remaining();
    assert_eq!(left(&[("X-RateLimit-Remaining", "0")]), Some(0));
    assert_eq!(left(&[("ratelimit-remaining", "4999")]), Some(4_999));
    assert_eq!(
        left(&[("X-RateLimit-Remaining", "7"), ("RateLimit-Remaining", "6")]),
        Some(6)
    );
    assert_eq!(
        left(&[
            ("RateLimit-Remaining", "none"),
            ("X-RateLimit-Remaining", "7")
        ]),
        Some(7)
    );
    assert_eq!(left(&[("X-RateLimit-Remaining", "-1")]), None);
    assert_eq!(left(&[]), None);
}

#[test]
fn a_rate_limit_is_told_from_a_refused_credential() {
    let refused = |status, headers: &[(&str, &str)]| {
        Response::new(status, Headers::received(headers.iter().copied()), "").rate_limited()
    };
    assert!(refused(429, &[]));
    assert!(refused(403, &[("Retry-After", "60")]));
    assert!(refused(403, &[("X-RateLimit-Remaining", "0")]));
    assert!(refused(
        403,
        &[("RateLimit-Remaining", "0"), ("RateLimit-Reset", "9")]
    ));
    assert!(!refused(403, &[]));
    assert!(!refused(403, &[("X-RateLimit-Remaining", "4")]));
    assert!(!refused(403, &[("Retry-After", "soon")]));
    assert!(!refused(401, &[("Retry-After", "60")]));
    assert!(!refused(503, &[("Retry-After", "60")]));
    assert!(!refused(200, &[("X-RateLimit-Remaining", "0")]));
}

#[test]
fn a_rate_limit_is_waited_for_as_retry_after_or_else_the_reset_says() {
    let wait = |headers: &[(&str, &str)]| answered(headers).rate_limit_wait();
    assert_eq!(
        wait(&[("Retry-After", "60"), ("X-RateLimit-Reset-After", "900")]),
        Some(Duration::from_mins(1))
    );
    assert_eq!(
        wait(&[("Retry-After", "soon"), ("X-RateLimit-Reset-After", "900")]),
        Some(Duration::from_mins(15))
    );
    assert_eq!(
        wait(&[SENT, ("x-ratelimit-reset", "1794178800")]),
        Some(Duration::from_hours(1))
    );
    assert_eq!(wait(&[("X-RateLimit-Remaining", "0")]), None);
}

#[test]
fn every_challenge_of_every_www_authenticate_field_is_read_in_order() {
    let response = Response::new(
        401,
        Headers::received([
            (
                "WWW-Authenticate",
                r#"Bearer realm="https://auth.example/token""#,
            ),
            ("Content-Type", "application/json"),
            ("www-authenticate", "Basic realm=simple, Negotiate"),
        ]),
        "",
    );
    let challenges = response.challenges().unwrap();
    let schemes: Vec<&str> = challenges.iter().map(Challenge::scheme).collect();
    assert_eq!(schemes, ["Bearer", "Basic", "Negotiate"]);
    let realm = challenges[0].parameter("realm").unwrap().expose();
    assert_eq!(*realm, "https://auth.example/token");
    assert_eq!(answered(&[]).challenges(), Ok(Vec::new()));
}

#[test]
fn challenges_are_refused_whole_where_one_field_cannot_be_read() {
    let fields = |values: &[String]| {
        let headers: Vec<(&str, &str)> = values
            .iter()
            .map(|value| ("WWW-Authenticate", value.as_str()))
            .collect();
        answered(&headers).challenges()
    };
    let basic = "Basic".to_owned();
    assert_eq!(
        fields(&[basic.clone(), "Basic realm=".to_owned() + "\"x"]),
        Err(ChallengeError::Malformed)
    );
    // Long and many are counted over every field together.
    let half = format!("Basic realm={}", "a".repeat(challenge::MOST_BYTES / 2 - 12));
    assert_eq!(
        fields(&[half.clone(), half.clone()]).map(|all| all.len()),
        Ok(2)
    );
    assert_eq!(
        fields(&[half.clone(), half, basic.clone()]),
        Err(ChallengeError::TooLong)
    );
    let schemes = vec![basic; challenge::MOST_CHALLENGES];
    assert_eq!(
        fields(&schemes).map(|all| all.len()),
        Ok(challenge::MOST_CHALLENGES)
    );
    let more = [schemes, vec!["Bearer".to_owned()]].concat();
    assert_eq!(fields(&more), Err(ChallengeError::TooMany));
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
        format!("{:?}", response.clone().within(0)),
        format!("{head} longer than 0 bytes }}")
    );
    assert_eq!(
        format!("{:?}", response.within(1)),
        format!("{head} longer than 1 byte }}")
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

#[test]
fn leniently_each_link_field_is_read_with_what_cannot_be_passed_over() {
    let response = answered(&[
        ("Link", "</a b>; rel=prev, </c>; rel=next"),
        ("Link", "nowhere"),
        ("Link", "</d>; rel=last"),
    ]);
    let links = response.links_lenient().unwrap();
    let targets: Vec<String> = links
        .iter()
        .map(|link| link.target().expose().to_string())
        .collect();
    assert_eq!(targets, ["/c", "/d"]);
    assert_eq!(response.links(), Err(LinkError::Malformed));
    assert_eq!(answered(&[]).links_lenient(), Ok(Vec::new()));

    let long = format!("</a>{}", " ".repeat(MOST_BYTES / 2 - 4));
    let halves = answered(&[("Link", long.as_str()), ("Link", &format!("{long} "))]);
    assert_eq!(halves.links_lenient(), Err(LinkError::TooLong));
    let half = vec!["</a>"; MOST_LINKS / 2].join(",");
    let counted = |extra: &str| {
        answered(&[("Link", half.as_str()), ("Link", &format!("{half}{extra}"))]).links_lenient()
    };
    assert_eq!(counted(",x").map(|links| links.len()), Ok(MOST_LINKS));
    assert_eq!(counted(",</b>"), Err(LinkError::TooMany));
}

#[test]
fn as_written_each_link_field_is_read_in_order_its_targets_unchecked() {
    let response = answered(&[
        ("Link", "</a b>; rel=prev, nowhere, </c>; rel=next"),
        ("Link", "</d>; rel=last"),
    ]);
    let links = response.links_as_written().unwrap();
    let targets: Vec<String> = links
        .iter()
        .map(|link| link.target_unchecked().expose().to_string())
        .collect();
    assert_eq!(targets, ["/a b", "/c", "/d"]);
    assert!(links[0].is("prev") && links[2].is("last"));
    assert_eq!(answered(&[]).links_as_written(), Ok(Vec::new()));

    let long = format!("</a>{}", " ".repeat(MOST_BYTES / 2 - 4));
    let halves = answered(&[("Link", long.as_str()), ("Link", &format!("{long} "))]);
    assert_eq!(halves.links_as_written(), Err(LinkError::TooLong));
    let half = vec!["< >"; MOST_LINKS / 2].join(",");
    let counted = |extra: &str| {
        answered(&[("Link", half.as_str()), ("Link", &format!("{half}{extra}"))]).links_as_written()
    };
    assert_eq!(counted(",x").map(|links| links.len()), Ok(MOST_LINKS));
    assert_eq!(counted(",< >"), Err(LinkError::TooMany));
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

const PAGE: &str = "https://r.example/v2/a/tags/list?n=2";

fn next(link: &str) -> Result<Option<String>, NextPageError> {
    answered(&[("Link", link)])
        .next_page(PAGE)
        .map(|next| next.map(|url| url.expose().to_string()))
}

#[test]
fn the_next_page_is_resolved_against_the_page_as_rfc_3986_resolves_it() {
    for (link, url) in [
        (
            r#"</v2/a/tags/list?n=2&last=b>; rel="next""#,
            "https://r.example/v2/a/tags/list?n=2&last=b",
        ),
        (
            "<?n=2&last=b>; rel=next",
            "https://r.example/v2/a/tags/list?n=2&last=b",
        ),
        ("<../b/x>; rel=NEXT", "https://r.example/v2/a/b/x"),
        // Nothing is normalised: a client's reading of the path is the
        // caller's to hold.
        (
            "</v2/a/%2e%2e/b/tags/list>; rel=next",
            "https://r.example/v2/a/%2e%2e/b/tags/list",
        ),
        (
            "<https://r.example:443/x>; rel=\"prev next\"",
            "https://r.example:443/x",
        ),
        ("<//R.Example/x>; rel=next", "https://R.Example/x"),
        ("</a>; rel=prev, </b>; rel=next", "https://r.example/b"),
    ] {
        assert_eq!(next(link), Ok(Some(url.to_owned())), "{link}");
    }
    for none in ["</a>; rel=prev", "</a>"] {
        assert_eq!(next(none), Ok(None), "{none}");
    }
    assert_eq!(answered(&[]).next_page(PAGE), Ok(None));
    let signed = answered(&[("Link", "</x?sig=abc>; rel=next")])
        .next_page(PAGE)
        .unwrap()
        .unwrap();
    assert_eq!(
        signed.redacted(),
        "https://r.example[REDACTED:a URL the service led to]"
    );
}

#[test]
fn a_next_page_elsewhere_or_unread_is_refused_with_why() {
    for (link, origin) in [
        (
            "<https://elsewhere.example/x>; rel=next",
            Some("https://elsewhere.example"),
        ),
        ("<http://r.example/x>; rel=next", Some("http://r.example")),
        (
            "<https://r.example:8443/x>; rel=next",
            Some("https://r.example:8443"),
        ),
        (
            "<//elsewhere.example/x>; rel=next",
            Some("https://elsewhere.example"),
        ),
        ("<ftp://r.example/x>; rel=next", None),
        ("<https://evil.example\\@r.example/>; rel=next", None),
        // A login is sent on as a credential of its own.
        ("<https://x:y@r.example/v2/a/tags/list?n=2>; rel=next", None),
        ("<//x@r.example/x>; rel=next", None),
    ] {
        assert_eq!(
            next(link),
            Err(NextPageError::Elsewhere(origin.map(str::to_owned))),
            "{link}"
        );
    }
    let at = |page: &str| answered(&[("Link", "</x>; rel=next")]).next_page(page);
    assert_eq!(at("/relative"), Err(NextPageError::Elsewhere(None)));
    assert_eq!(at("ftp://r.example/"), Err(NextPageError::Elsewhere(None)));
    assert_eq!(
        next("</a b>; rel=next"),
        Err(NextPageError::Links(LinkError::Malformed))
    );
}

#[test]
fn why_a_next_page_is_refused_reads_as_a_sentence_without_its_path() {
    let elsewhere = NextPageError::Elsewhere(Some("https://elsewhere.example".to_owned()));
    assert_eq!(
        elsewhere.to_string(),
        "the next page is at https://elsewhere.example, not at the page's origin"
    );
    assert_eq!(elsewhere.kind(), "elsewhere");
    assert!(std::error::Error::source(&elsewhere).is_none());
    let nowhere = NextPageError::Elsewhere(None);
    assert_eq!(
        nowhere.to_string(),
        "the next page is at no origin that is the page's"
    );
    let unread = NextPageError::Links(LinkError::TooMany);
    assert_eq!(unread.kind(), "too_many");
    assert_eq!(unread.to_string(), LinkError::TooMany.to_string());
    assert!(std::error::Error::source(&unread).is_some());
}

fn as_written(field: &str) -> Result<Option<NextPage>, LinkError> {
    answered(&[("Link", field)]).next_page_as_written(PAGE)
}

/// A next page read as written: its URL, or why it is untaken and the
/// target it was written with.
type Taken = Result<String, (Untaken, String)>;

/// What a next page read as written came to.
fn taken(field: &str) -> Result<Option<Taken>, LinkError> {
    as_written(field).map(|next| {
        next.map(|next| match next {
            NextPage::At(url) => Ok(url.expose().to_string()),
            NextPage::Untaken { link, why } => {
                Err((why, link.target_unchecked().expose().to_string()))
            }
        })
    })
}

#[test]
fn the_next_page_as_written_is_followed_as_the_strict_one_is() {
    for (link, url) in [
        (
            "<?n=2&last=b>; rel=next",
            "https://r.example/v2/a/tags/list?n=2&last=b",
        ),
        ("<../b/x>; rel=NEXT", "https://r.example/v2/a/b/x"),
        (
            "</v2/a/%2e%2e/b>; rel=next",
            "https://r.example/v2/a/%2e%2e/b",
        ),
        ("</a>; rel=prev, </b>; rel=next", "https://r.example/b"),
        // A part that is no link is passed over, where the strict reading
        // refuses the field.
        ("</a>; =x, nowhere, </b>; rel=next", "https://r.example/b"),
        ("</a b>; rel=prev, </b>; rel=next", "https://r.example/b"),
    ] {
        assert_eq!(taken(link), Ok(Some(Ok(url.to_owned()))), "{link}");
    }
    for none in [
        "</a>; rel=prev",
        "</a>",
        "nowhere; rel=next",
        "</a>; rel=next; =x",
    ] {
        assert_eq!(as_written(none), Ok(None), "{none}");
    }
    assert_eq!(answered(&[]).next_page_as_written(PAGE), Ok(None));
    let Ok(Some(NextPage::At(signed))) = as_written("</x?sig=abc>; rel=next") else {
        panic!("a next page");
    };
    assert_eq!(
        signed.redacted(),
        "https://r.example[REDACTED:a URL the service led to]"
    );
    let at = NextPage::At(SecretText::plain("https://r.example/x?sig=abc"));
    assert_eq!(format!("{at:?}"), r#"At("https://r.example/x?[REDACTED]")"#);
}

#[test]
fn a_next_page_as_written_it_cannot_take_is_handed_back_with_why() {
    for (link, target) in [
        ("</a b>; rel=next", "/a b"),
        ("</a\tb>; rel=next", "/a\tb"),
        ("</a\u{7f}b>; rel=next", "/a\u{7f}b"),
        ("</a<b>; rel=next", "/a<b"),
        // The first `next` is the one followed, whatever follows it.
        ("</a b>; rel=next, </b>; rel=next", "/a b"),
    ] {
        assert_eq!(
            taken(link),
            Ok(Some(Err((Untaken::Unreadable, target.to_owned())))),
            "{link}"
        );
    }
    for (link, origin) in [
        (
            "<https://elsewhere.example/x>; rel=next",
            Some("https://elsewhere.example"),
        ),
        ("<http://r.example/x>; rel=next", Some("http://r.example")),
        ("<ftp://r.example/x>; rel=next", None),
        ("<https://x:y@r.example/x>; rel=next", None),
    ] {
        let Ok(Some(Err((why, _)))) = taken(link) else {
            panic!("{link} is untaken");
        };
        assert_eq!(why, Untaken::Elsewhere(origin.map(str::to_owned)), "{link}");
    }
    let Ok(Some(NextPage::Untaken { link, why })) =
        answered(&[("Link", "</x>; rel=next")]).next_page_as_written("/relative")
    else {
        panic!("a page that is no URL leads nowhere");
    };
    assert_eq!(why, Untaken::Elsewhere(None));
    assert!(link.is("next"));
    // The link keeps its target a secret.
    assert!(!format!("{link:?}").contains("/x"));
    let shown = format!("Untaken {{ link: {link:?}, why: Elsewhere(None) }}");
    assert_eq!(format!("{:?}", NextPage::Untaken { link, why }), shown);
}

#[test]
fn why_a_next_page_as_written_is_untaken_is_named_alike_everywhere() {
    assert_eq!(Untaken::Unreadable.kind(), "unreadable");
    assert_eq!(Untaken::Elsewhere(None).kind(), "elsewhere");
}

#[test]
fn a_next_page_as_written_is_refused_only_past_the_bounds() {
    let many = vec!["</a>"; MOST_LINKS + 1].join(",");
    assert_eq!(as_written(&many), Err(LinkError::TooMany));
    let long = format!("<{}>; rel=next", "a".repeat(MOST_BYTES));
    assert_eq!(as_written(&long), Err(LinkError::TooLong));
}
