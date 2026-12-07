use lunarlight_http::Headers;
use lunarlight_secret::withheld::Quoted;
use lunarlight_testkit::FakeRandom;

use super::*;

const TOKEN: &str = "app-level-token";
const ADDRESS: &str = "wss://wss-primary.slack.com/link/?ticket=t-1&app_id=A1";

fn at(millis: i64) -> Timestamp {
    Timestamp::from_millisecond(millis).unwrap()
}

fn session_with(settings: Settings) -> Session<FakeRandom> {
    Session::new(Secret::new(TOKEN), settings, FakeRandom::of([]))
}

fn fresh() -> Session<FakeRandom> {
    session_with(Settings::new())
}

fn answer(status: u16, body: &str) -> Response {
    Response::new(status, Headers::new(), body)
}

fn waiting(status: u16, retry_after: &str, body: &str) -> Response {
    Response::new(
        status,
        Headers::received([("Retry-After", retry_after)]),
        body,
    )
}

fn opened() -> Response {
    answer(200, &format!(r#"{{"ok": true, "url": "{ADDRESS}"}}"#))
}

/// A session connected at [`ADDRESS`].
fn connected() -> Session<FakeRandom> {
    let mut session = fresh();
    session.start();
    session.answered(at(0), &Ok(opened()));
    session
}

fn received(session: &mut Session<FakeRandom>, frame: &str) -> Vec<Effect> {
    session.received(at(10), frame).unwrap()
}

#[test]
fn a_connection_is_asked_for_with_the_app_level_token() {
    let mut session = fresh();
    let effects = session.start();
    let [Effect::Open(request)] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    assert_eq!(request.method, Method::Post);
    assert_eq!(
        request.url.expose().as_str(),
        "https://slack.com/api/apps.connections.open"
    );
    let header = |name| {
        request
            .headers
            .get(name)
            .map(|value| value.expose().to_string())
    };
    assert_eq!(
        header("Authorization").as_deref(),
        Some("Bearer app-level-token")
    );
    assert_eq!(
        header("Content-Type").as_deref(),
        Some("application/x-www-form-urlencoded")
    );
    assert_eq!(request.most, MOST_ANSWER_BYTES);
    assert!(!format!("{effects:?}").contains(TOKEN));
    assert!(!format!("{session:?}").contains(TOKEN));
    assert_eq!(session.start(), [], "a session starts once");
    let elsewhere = session_with(Settings::new().api("https://proxy.example/api"));
    assert_eq!(
        elsewhere.opening().url.expose().as_str(),
        "https://proxy.example/api/apps.connections.open"
    );
    let slashed = session_with(Settings::default().api("https://proxy.example/api/"));
    assert_eq!(
        slashed.opening().url.expose().as_str(),
        "https://proxy.example/api/apps.connections.open"
    );
}

#[test]
fn a_session_connects_at_the_address_slack_answers_with_its_ticket_kept_secret() {
    let mut session = fresh();
    session.start();
    let effects = session.answered(at(0), &Ok(opened()));
    let [Effect::Connect(address)] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    assert_eq!(address.expose().as_str(), ADDRESS);
    assert_eq!(
        address.redacted(),
        "wss://wss-primary.slack.com/link/?[REDACTED]"
    );
    assert_eq!(
        session.answered(at(1), &Ok(opened())),
        [],
        "no request is out"
    );
    assert_eq!(
        ticketed("wss://wss-primary.slack.com/link"),
        SecretText::plain("wss://wss-primary.slack.com/link")
    );
}

#[test]
fn an_address_outside_the_session_s_domains_stops_it() {
    let mut session = fresh();
    session.start();
    let outside = Ok(answer(
        200,
        r#"{"ok": true, "url": "wss://wss.evil.example/link?ticket=1"}"#,
    ));
    assert_eq!(
        session.answered(at(0), &outside),
        [Effect::Stop(Error::new(Reason::Outside))]
    );
    assert_eq!(session.tick(at(100_000)), []);
    let proxy = HostName::new("proxy.example").unwrap();
    let mut proxied = session_with(Settings::new().domains(vec![proxy]));
    proxied.start();
    let effects = proxied.answered(
        at(0),
        &Ok(answer(
            200,
            r#"{"ok": true, "url": "wss://wss.proxy.example/link"}"#,
        )),
    );
    assert!(matches!(effects.as_slice(), [Effect::Connect(_)]));
}

#[test]
fn a_refused_token_stops_the_session() {
    for (refusal, status, said) in [
        (
            Ok(answer(200, r#"{"ok": false, "error": "invalid_auth"}"#)),
            200,
            Some("invalid_auth"),
        ),
        (
            Ok(answer(200, r#"{"ok": false, "error": "token_revoked"}"#)),
            200,
            Some("token_revoked"),
        ),
        (Ok(answer(401, "")), 401, None),
        (Ok(answer(403, "{}")), 403, None),
    ] {
        let mut session = fresh();
        session.start();
        let effects = session.answered(at(0), &refusal);
        let [Effect::Stop(error)] = effects.as_slice() else {
            panic!("{effects:?}");
        };
        assert_eq!(error.kind(), "refused");
        assert_eq!(error.status(), Some(status));
        assert_eq!(error.said().map(Quoted::as_str), said);
    }
    let mut unreachable = fresh();
    unreachable.start();
    let refused = HttpError::new(UnansweredKind::Refused, &SecretText::plain(API), "policy");
    assert_eq!(
        unreachable.answered(at(0), &Err(refused)),
        [Effect::Stop(Error::new(Reason::Unreachable))]
    );
}

#[test]
fn any_other_answer_asks_again_after_a_wait_as_long_as_slack_asked() {
    let unconnected = HttpError::new(UnansweredKind::Unconnected, &SecretText::plain(API), "down");
    for (answered, wait) in [
        (Err(unconnected), 1_000),
        (Ok(answer(500, "")), 1_000),
        (Ok(answer(200, "not json")), 1_000),
        (Ok(answer(200, r#"{"ok": true}"#)), 1_000),
        (
            Ok(answer(
                200,
                r#"{"ok": true, "url": "https://slack.com/link"}"#,
            )),
            1_000,
        ),
        (
            Ok(answer(200, r#"{"ok": false, "error": "internal_error"}"#)),
            1_000,
        ),
        (
            Ok(answer(200, r#"{"ok": false, "error": "Not A Code"}"#)),
            1_000,
        ),
        (Ok(answer(200, r#"{"ok": "true"}"#)), 1_000),
        (Ok(waiting(429, "30", "")), 30_000),
        (Ok(waiting(429, "0", "")), 1_000),
        (Ok(answer(429, "")), 1_000),
        (
            Ok(waiting(
                200,
                "7",
                r#"{"ok": false, "error": "ratelimited"}"#,
            )),
            7_000,
        ),
        (
            Ok(Response::new(200, Headers::new(), "{}").within(1)),
            1_000,
        ),
        (Ok(Response::new(200, Headers::new(), vec![0xff])), 1_000),
    ] {
        let mut session = fresh();
        session.start();
        assert_eq!(session.answered(at(0), &answered), [], "{answered:?}");
        assert_eq!(session.deadline(), Some(at(wait)), "{answered:?}");
        assert_eq!(session.tick(at(wait - 1)), []);
        assert!(matches!(
            session.tick(at(wait)).as_slice(),
            [Effect::Open(_)]
        ));
    }
}

#[test]
fn each_wait_doubles_until_slack_greets_a_connection() {
    let mut session = fresh();
    session.start();
    let mut now = 0;
    for wait in [1_000, 2_000, 4_000] {
        session.answered(at(now), &Ok(answer(500, "")));
        assert_eq!(session.deadline(), Some(at(now + wait)));
        now += wait;
        session.tick(at(now));
    }
    session.answered(at(now), &Ok(opened()));
    assert_eq!(session.deadline(), Some(at(now + 10_000)));
    assert_eq!(
        session.received(at(now), r#"{"type": "hello", "num_connections": 2}"#),
        Ok(vec![Effect::Hello {
            connections: Some(2)
        }])
    );
    assert_eq!(session.closed(at(now)), []);
    assert_eq!(
        session.deadline(),
        Some(at(now + 1_000)),
        "greeted, it starts over"
    );
    assert_eq!(
        session.closed(at(now)),
        [],
        "a connection that is gone ends once"
    );
    let mut spread = Session::new(Secret::new(TOKEN), Settings::new(), FakeRandom::of([0, 0]));
    spread.start();
    spread.answered(at(0), &Ok(answer(500, "")));
    assert_eq!(spread.deadline(), Some(at(500)));
    let steady = Backoff {
        jitter: false,
        ..Backoff::STANDARD
    };
    let mut unspread = Session::new(
        Secret::new(TOKEN),
        Settings::new().backoff(steady),
        FakeRandom::of([0, 0]),
    );
    unspread.start();
    unspread.answered(at(0), &Ok(answer(500, "")));
    assert_eq!(unspread.deadline(), Some(at(1_000)));
}

#[test]
fn an_envelope_is_handed_over_with_its_payload_as_slack_wrote_it() {
    let mut session = connected();
    let frame = r#"{"envelope_id":"e1","type":"slash_commands","payload":{ "response_url": "https://hooks.slack.com/commands/T1/2/secret" },"accepts_response_payload":true,"retry_attempt":2,"retry_reason":"timeout"}"#;
    let effects = received(&mut session, frame);
    let [Effect::Envelope(envelope)] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    assert_eq!(envelope.id(), "e1");
    assert_eq!(envelope.kind(), "slash_commands");
    assert_eq!(
        envelope.payload(),
        r#"{ "response_url": "https://hooks.slack.com/commands/T1/2/secret" }"#
    );
    assert!(envelope.accepts_response_payload());
    assert_eq!(envelope.retry_attempt(), 2);
    assert_eq!(envelope.retry_reason(), Some("timeout"));
    let shown = format!("{envelope:?}");
    assert!(!shown.contains("secret"), "{shown}");
    let bare = received(
        &mut session,
        r#"{"envelope_id":"e2","type":"events_api","retry_reason":""}"#,
    );
    let [Effect::Envelope(bare)] = bare.as_slice() else {
        panic!("{bare:?}");
    };
    assert_eq!(bare.payload(), "null");
    assert!(!bare.accepts_response_payload());
    assert_eq!(bare.retry_attempt(), 0);
    assert_eq!(bare.retry_reason(), None);
    assert_eq!(received(&mut session, r#"{"type":"events_api"}"#), []);
    assert_eq!(received(&mut session, r#"{"envelope_id":"e3"}"#), []);
    assert_eq!(received(&mut session, r#"{"type":"something_new"}"#), []);
}

#[test]
fn an_envelope_is_acknowledged_with_an_answer_where_one_is_given() {
    let session = connected();
    let plain = session.acknowledge("e1", None).unwrap();
    assert_eq!(plain, [Effect::Send(r#"{"envelope_id":"e1"}"#.into())]);
    let answered = session
        .acknowledge("e\"2", Some(" {\"text\": \"Done\"} "))
        .unwrap();
    assert_eq!(
        answered,
        [Effect::Send(
            r#"{"envelope_id":"e\"2","payload":{"text": "Done"}}"#.into()
        )]
    );
    assert_eq!(
        session
            .acknowledge("e1", Some("{"))
            .map_err(|error| error.kind()),
        Err("bad_payload")
    );
    let unconnected = fresh();
    assert_eq!(
        unconnected
            .acknowledge("e1", None)
            .map_err(|error| error.kind()),
        Err("not_ready")
    );
}

#[test]
fn a_disconnect_connects_again_and_one_for_good_stops() {
    for reason in ["refresh_requested", "warning", "something_new"] {
        let mut session = connected();
        let frame = format!(r#"{{"type": "disconnect", "reason": "{reason}"}}"#);
        assert_eq!(received(&mut session, &frame), [Effect::Close(CLOSE)]);
        assert_eq!(session.deadline(), Some(at(1_010)));
        assert_eq!(session.received(at(11), r#"{"type": "hello"}"#), Ok(vec![]));
        assert_eq!(session.closed(at(12)), [], "the session closed it itself");
        assert!(matches!(
            session.tick(at(1_010)).as_slice(),
            [Effect::Open(_)]
        ));
    }
    let mut session = connected();
    assert_eq!(
        received(
            &mut session,
            r#"{"type": "disconnect", "reason": "link_disabled"}"#
        ),
        [
            Effect::Close(CLOSE),
            Effect::Stop(Error::new(Reason::Disabled))
        ]
    );
    assert_eq!(session.deadline(), None);
    let mut silent = connected();
    assert_eq!(
        received(&mut silent, r#"{"type": "disconnect"}"#),
        [Effect::Close(CLOSE)]
    );
}

#[test]
fn a_frame_not_written_as_slack_writes_one_is_refused() {
    let mut session = connected();
    for (frame, kind) in [
        ("not json", "unreadable"),
        ("[]", "malformed"),
        (r#"{"type": 1}"#, "malformed"),
        (r#"{"type": "x", "envelope_id": 1}"#, "malformed"),
        (r#"{"type": "hello", "num_connections": "1"}"#, "malformed"),
        (r#"{"type": "disconnect", "reason": 1}"#, "malformed"),
        (
            r#"{"type": "x", "envelope_id": "e", "retry_attempt": -1}"#,
            "malformed",
        ),
        (
            r#"{"type": "x", "envelope_id": "e", "retry_reason": 1}"#,
            "malformed",
        ),
        (
            r#"{"type": "x", "envelope_id": "e", "accepts_response_payload": 1}"#,
            "malformed",
        ),
        (r#"{"type": "x", "type": "y"}"#, "repeated"),
    ] {
        assert_eq!(
            session
                .received(at(10), frame)
                .map_err(|error| error.kind()),
            Err(kind),
            "{frame}"
        );
    }
    let unconnected = &mut session_with(Settings::new().limits(Limits::new(4, 1)));
    assert_eq!(unconnected.received(at(0), "not json"), Ok(vec![]));
    unconnected.start();
    unconnected.answered(at(0), &Ok(opened()));
    assert_eq!(
        unconnected
            .received(at(0), r#"{"type": "hello"}"#)
            .map_err(|error| error.kind()),
        Err("too_large")
    );
}

#[test]
fn a_session_stopped_closes_its_connection_and_does_nothing_more() {
    let mut session = connected();
    assert_eq!(session.stop(), [Effect::Close(CLOSE)]);
    assert_eq!(session.stop(), []);
    assert_eq!(session.start(), []);
    let mut asking = fresh();
    asking.start();
    assert_eq!(asking.stop(), []);
    assert_eq!(asking.answered(at(0), &Ok(opened())), []);
}

#[test]
fn a_code_is_a_short_word_of_lower_case_letters() {
    assert!(is_code("invalid_auth"));
    assert!(!is_code(""));
    assert!(!is_code("Invalid"));
    assert!(!is_code("invalid-auth"));
    assert!(is_code(&"a".repeat(MOST_CODE)));
    assert!(!is_code(&"a".repeat(MOST_CODE + 1)));
}

#[test]
fn a_connection_not_greeted_in_time_is_closed_and_another_asked_for_after_a_wait() {
    let mut session = connected();
    assert_eq!(session.deadline(), Some(at(10_000)), "greeted within 10 s");
    assert_eq!(session.tick(at(9_999)), []);
    assert_eq!(session.tick(at(10_000)), [Effect::Close(CLOSE)]);
    assert_eq!(session.deadline(), Some(at(11_000)));
    assert_eq!(session.closed(at(10_001)), [], "closed by the session");
    assert!(matches!(
        session.tick(at(11_000)).as_slice(),
        [Effect::Open(_)]
    ));
    session.answered(at(11_100), &Ok(opened()));
    assert_eq!(session.deadline(), Some(at(21_100)));
    assert_eq!(session.tick(at(21_100)), [Effect::Close(CLOSE)]);
    assert_eq!(session.deadline(), Some(at(23_100)), "the wait doubled");

    let mut greeted = connected();
    received(&mut greeted, r#"{"type": "hello"}"#);
    assert_eq!(greeted.deadline(), None, "greeted, it waits on Slack alone");
    assert_eq!(greeted.tick(at(60_000)), []);

    let mut patient = session_with(Settings::new().hello_within(Duration::from_secs(30)));
    patient.start();
    patient.answered(at(5), &Ok(opened()));
    assert_eq!(patient.deadline(), Some(at(30_005)));
}
