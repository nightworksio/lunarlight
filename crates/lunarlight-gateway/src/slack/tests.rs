use lunarlight_http::{Headers, UnansweredKind};
use lunarlight_testkit::FakeRandom;
use lunarlight_withheld::Quoted;

use super::*;

const TOKEN: &str = "app-level-token";
const ADDRESS: &str = "wss://wss-primary.slack.com/link/?ticket=t-1&app_id=A1";

fn at(millis: i64) -> Timestamp {
    Timestamp::from_millisecond(millis).unwrap()
}

fn session_with(settings: Settings) -> Session<FakeRandom> {
    Session::new(Secret::new(TOKEN), settings, FakeRandom::of([])).unwrap()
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

const FIRST: Link = Link::new(1);
const SECOND: Link = Link::new(2);

fn received(session: &mut Session<FakeRandom>, frame: &str) -> Vec<Effect> {
    session.received(at(10), FIRST, frame).unwrap()
}

/// The connection `link` lost for `cause`, with a wait of `millis`.
fn lost(link: Option<Link>, cause: Lost, millis: u64) -> Effect {
    Effect::Lost {
        link,
        cause,
        wait: Duration::from_millis(millis),
    }
}

fn close(link: Link) -> Effect {
    Effect::Close { link, code: CLOSE }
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
    assert_eq!(request.most, Some(MOST_ANSWER_BYTES));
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
fn a_connection_is_asked_for_naming_the_agent_the_settings_name() {
    let unnamed = fresh().opening();
    assert_eq!(unnamed.headers.get("User-Agent"), None);
    let named = session_with(Settings::new().agent("acme-bot/1.2").unwrap()).opening();
    let order: Vec<&str> = named
        .headers
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(order, ["Content-Type", "User-Agent", "Authorization"]);
    assert_eq!(
        named
            .headers
            .get("User-Agent")
            .map(|value| value.expose().to_string()),
        Some("acme-bot/1.2".to_owned())
    );
    assert!(named.unsendable().is_none());
    for refused in [
        "",
        "a\r\nX-Injected: yes",
        "b\u{f6}t",
        "bot ",
        " bot",
        "\u{0}",
    ] {
        let error = Settings::new().agent(refused).unwrap_err();
        assert_eq!(error.reason(), Reason::BadAgent, "{refused:?}");
        assert!(!error.to_string().contains("Injected"));
    }
    assert!(
        Settings::new().agent("a\tb").is_ok(),
        "a tab inside is written"
    );
}

#[test]
fn a_session_connects_at_the_address_slack_answers_with_its_ticket_kept_secret() {
    let mut session = fresh();
    session.start();
    let effects = session.answered(at(0), &Ok(opened()));
    let [Effect::Connect { link, address }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    assert_eq!(*link, FIRST);
    assert_eq!(link.get(), 1);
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
    assert!(matches!(effects.as_slice(), [Effect::Connect { .. }]));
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
        (
            Ok(answer(200, r#"{"ok": false, "error": "access_denied"}"#)),
            200,
            Some("access_denied"),
        ),
        (
            Ok(answer(200, r#"{"ok": false, "error": "invalid_token"}"#)),
            200,
            Some("invalid_token"),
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
        // An address in an answer that failed is not taken.
        (
            Ok(answer(
                503,
                &format!(r#"{{"ok": true, "url": "{ADDRESS}"}}"#),
            )),
            1_000,
        ),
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
        let effects = session.answered(at(0), &answered);
        assert!(
            matches!(effects.as_slice(), [Effect::Lost { link: None, .. }]),
            "{answered:?}"
        );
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
        session.received(at(now), FIRST, r#"{"type": "hello", "num_connections": 2}"#),
        Ok(vec![Effect::Hello {
            connections: Some(2)
        }])
    );
    assert_eq!(
        session.closed(at(now), FIRST, None),
        [lost(Some(FIRST), Lost::Closed(None), 1_000)]
    );
    assert_eq!(
        session.deadline(),
        Some(at(now + 1_000)),
        "greeted, it starts over"
    );
    assert_eq!(
        session.closed(at(now), FIRST, None),
        [],
        "a connection that is gone ends once"
    );
    let mut spread =
        Session::new(Secret::new(TOKEN), Settings::new(), FakeRandom::of([0, 0])).unwrap();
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
    )
    .unwrap();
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
    assert!(shown.contains("payload: 66 bytes,"), "{shown}");
    let one = Envelope {
        id: "e".to_owned(),
        kind: "k".to_owned(),
        payload: "0".to_owned(),
        accepts_response_payload: false,
        retry_attempt: 0,
        retry_reason: None,
    };
    assert!(format!("{one:?}").contains("payload: 1 byte,"), "{one:?}");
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
    assert_eq!(
        plain,
        [Effect::Send {
            link: FIRST,
            frame: r#"{"envelope_id":"e1"}"#.into()
        }]
    );
    let answered = session
        .acknowledge("e\"2", Some(" {\"text\": \"Done\"} "))
        .unwrap();
    assert_eq!(
        answered,
        [Effect::Send {
            link: FIRST,
            frame: r#"{"envelope_id":"e\"2","payload":{"text": "Done"}}"#.into()
        }]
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
fn a_disconnect_before_the_greeting_connects_again_and_one_for_good_stops() {
    for reason in ["refresh_requested", "warning", "something_new"] {
        let mut session = connected();
        let frame = format!(r#"{{"type": "disconnect", "reason": "{reason}"}}"#);
        assert_eq!(
            received(&mut session, &frame),
            [close(FIRST), lost(Some(FIRST), Lost::Asked, 1_000)]
        );
        assert_eq!(session.deadline(), Some(at(1_010)));
        assert_eq!(
            session.received(at(11), FIRST, r#"{"type": "hello"}"#),
            Ok(vec![])
        );
        assert_eq!(
            session.closed(at(12), FIRST, None),
            [],
            "the session closed it itself"
        );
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
        [close(FIRST), Effect::Stop(Error::new(Reason::Disabled))]
    );
    assert_eq!(session.deadline(), None);
    let mut silent = connected();
    assert_eq!(
        received(&mut silent, r#"{"type": "disconnect"}"#),
        [close(FIRST), lost(Some(FIRST), Lost::Asked, 1_000)]
    );
}

#[test]
fn a_connection_slack_is_about_to_end_serves_on_until_the_next_is_greeted() {
    let asked = r#"{"type": "disconnect", "reason": "warning"}"#;
    let hello = r#"{"type": "hello"}"#;
    let over = |session: &Session<FakeRandom>| match session.acknowledge("e", None).as_deref() {
        Ok([Effect::Send { link, .. }]) => Some(*link),
        _ => None,
    };
    let told = || {
        let mut session = connected();
        session.received(at(5), FIRST, hello).unwrap();
        let first = received(&mut session, asked);
        assert_eq!(first, [lost(Some(FIRST), Lost::Asked, 1_000)]);
        // Told again, it waits on as it did.
        assert_eq!(received(&mut session, asked), []);
        assert_eq!(session.deadline(), Some(at(1_010)));
        assert_eq!(over(&session), Some(FIRST));
        session
    };
    let mut session = told();
    session.tick(at(1_010));
    session.answered(at(1_020), &Ok(opened()));
    assert_eq!(received(&mut session, asked), [], "another is opening");
    assert_eq!(over(&session), Some(FIRST));
    let greeted = session.received(at(1_030), SECOND, hello).unwrap();
    assert_eq!(greeted, [close(FIRST), Effect::Hello { connections: None }]);
    assert_eq!(over(&session), Some(SECOND));
    // Ended by Slack before the next is had, it is not waited for anew.
    let mut session = told();
    assert_eq!(session.closed(at(20), FIRST, Some(1000)), []);
    assert_eq!(session.deadline(), Some(at(1_010)));
    assert_eq!(over(&session), None);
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
                .received(at(10), FIRST, frame)
                .map_err(|error| error.kind()),
            Err(kind),
            "{frame}"
        );
    }
    let unconnected =
        &mut session_with(Settings::new().limits(Limits::default().bytes(4).depth(1)));
    assert_eq!(unconnected.received(at(0), FIRST, "not json"), Ok(vec![]));
    unconnected.start();
    unconnected.answered(at(0), &Ok(opened()));
    assert_eq!(
        unconnected
            .received(at(0), FIRST, r#"{"type": "hello"}"#)
            .map_err(|error| error.kind()),
        Err("too_large")
    );
}

#[test]
fn a_session_stopped_closes_its_connection_and_does_nothing_more() {
    let mut session = connected();
    assert_eq!(session.stop(), [close(FIRST)]);
    assert_eq!(session.stop(), []);
    assert_eq!(session.start(), []);
    let mut asking = fresh();
    asking.start();
    assert_eq!(asking.stop(), []);
    assert_eq!(asking.answered(at(0), &Ok(opened())), []);
}

#[test]
fn a_connection_not_greeted_in_time_is_closed_and_another_asked_for_after_a_wait() {
    let mut session = connected();
    assert_eq!(session.deadline(), Some(at(10_000)), "greeted within 10 s");
    assert_eq!(session.tick(at(9_999)), []);
    assert_eq!(
        session.tick(at(10_000)),
        [close(FIRST), lost(Some(FIRST), Lost::Ungreeted, 1_000)]
    );
    assert_eq!(session.deadline(), Some(at(11_000)));
    assert_eq!(
        session.closed(at(10_001), FIRST, None),
        [],
        "closed by the session"
    );
    assert!(matches!(
        session.tick(at(11_000)).as_slice(),
        [Effect::Open(_)]
    ));
    session.answered(at(11_100), &Ok(opened()));
    assert_eq!(session.deadline(), Some(at(21_100)));
    assert_eq!(
        session.tick(at(21_100)),
        [close(SECOND), lost(Some(SECOND), Lost::Ungreeted, 2_000)]
    );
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

/// A greeting that says the connection lasts `seconds`.
fn lasting(seconds: u64) -> String {
    format!(
        r#"{{"type": "hello", "num_connections": 1, "debug_info": {{"host": "applink-1", "approximate_connection_time": {seconds}}}}}"#
    )
}

#[test]
fn the_next_connection_is_asked_for_before_slack_ends_the_one_held() {
    let mut session = connected();
    session.received(at(1_000), FIRST, &lasting(3_600)).unwrap();
    // An hour from the greeting, less five minutes.
    let renew = 1_000 + 3_300_000;
    assert_eq!(session.deadline(), Some(at(renew)));
    assert_eq!(session.tick(at(renew - 1)), []);
    assert!(matches!(
        session.tick(at(renew)).as_slice(),
        [Effect::Open(_)]
    ));
    assert_eq!(session.deadline(), None, "asking, it waits on the answer");
    assert_eq!(session.tick(at(renew + 1)), [], "it asks once");
    let effects = session.answered(at(renew + 100), &Ok(opened()));
    assert!(matches!(
        effects.as_slice(),
        [Effect::Connect { link, .. }] if *link == SECOND
    ));
    assert_eq!(session.deadline(), Some(at(renew + 10_100)));
    // Both connections deliver while the second opens, and the first
    // acknowledges.
    let envelope = r#"{"envelope_id": "e1", "type": "events_api"}"#;
    for link in [FIRST, SECOND] {
        let effects = session.received(at(renew + 200), link, envelope).unwrap();
        assert!(matches!(effects.as_slice(), [Effect::Envelope(_)]));
    }
    assert_eq!(
        session.received(at(renew + 200), Link::new(9), envelope),
        Ok(vec![]),
        "a frame over a connection the session never held, while the next opens"
    );
    assert!(matches!(
        session.acknowledge("e1", None).unwrap().as_slice(),
        [Effect::Send { link, .. }] if *link == FIRST
    ));
    assert_eq!(
        session.received(at(renew + 300), SECOND, &lasting(3_600)),
        Ok(vec![
            close(FIRST),
            Effect::Hello {
                connections: Some(1)
            }
        ])
    );
    assert!(matches!(
        session.acknowledge("e1", None).unwrap().as_slice(),
        [Effect::Send { link, .. }] if *link == SECOND
    ));
    assert_eq!(
        session.received(at(renew + 400), FIRST, envelope),
        Ok(vec![]),
        "the old connection's last frames are not read"
    );
    assert_eq!(session.closed(at(renew + 400), FIRST, None), []);
    assert_eq!(session.deadline(), Some(at(renew + 300 + 3_300_000)));
}

#[test]
fn a_greeting_while_the_next_is_asked_for_asks_for_no_more() {
    let mut session = connected();
    session.received(at(0), FIRST, &lasting(3_600)).unwrap();
    let renew = 3_300_000;
    session.tick(at(renew));
    // Slack greets the one held again, saying how long it lasts, while the
    // session waits on the answer.
    session
        .received(at(renew + 10), FIRST, &lasting(3_600))
        .unwrap();
    assert_eq!(session.deadline(), None, "asking, it waits on the answer");
    assert_eq!(session.tick(at(renew + 10 + 3_300_000)), []);
}

#[test]
fn a_short_or_unsaid_lifetime_is_left_for_slack_to_end() {
    for (greeting, deadline) in [
        (lasting(599), None),
        (lasting(600), Some(300)),
        (lasting(1_000), Some(700)),
        (r#"{"type": "hello"}"#.to_owned(), None),
        (r#"{"type": "hello", "debug_info": 1}"#.to_owned(), None),
        (
            r#"{"type": "hello", "debug_info": {"approximate_connection_time": "1"}}"#.to_owned(),
            None,
        ),
    ] {
        let mut session = connected();
        assert!(session.received(at(10), FIRST, &greeting).is_ok());
        assert_eq!(
            session.deadline(),
            deadline.map(|seconds| at(seconds * 1_000 + 10)),
            "{greeting}"
        );
    }
    let mut close_to_the_end = session_with(Settings::new().renew_before(Duration::ZERO));
    close_to_the_end.start();
    close_to_the_end.answered(at(0), &Ok(opened()));
    close_to_the_end
        .received(at(10), FIRST, &lasting(3_600))
        .unwrap();
    assert_eq!(close_to_the_end.deadline(), Some(at(3_600_010)));
}

#[test]
fn where_the_next_connection_cannot_be_had_the_one_held_serves_on() {
    let mut session = connected();
    session.received(at(0), FIRST, &lasting(3_600)).unwrap();
    let renew = 3_300_000;
    session.tick(at(renew));
    assert_eq!(
        session.answered(at(renew), &Ok(answer(500, ""))),
        [lost(
            None,
            Lost::Unaddressed {
                status: 500,
                said: None
            },
            1_000
        )]
    );
    assert_eq!(session.deadline(), Some(at(renew + 1_000)));
    assert!(
        session.acknowledge("e1", None).is_ok(),
        "the first serves on"
    );
    session.tick(at(renew + 1_000));
    session.answered(at(renew + 1_000), &Ok(opened()));
    // The second is lost before Slack greets it, and then one is not
    // greeted in time.
    assert_eq!(
        session.closed(at(renew + 1_100), SECOND, None),
        [lost(Some(SECOND), Lost::Closed(None), 2_000)]
    );
    assert_eq!(
        session.deadline(),
        Some(at(renew + 3_100)),
        "the wait doubled"
    );
    assert_eq!(
        session.received(at(renew + 1_200), SECOND, r#"{"type": "hello"}"#),
        Ok(vec![]),
        "a frame over a connection the session no longer holds"
    );
    session.tick(at(renew + 3_100));
    let effects = session.answered(at(renew + 3_100), &Ok(opened()));
    assert!(matches!(
        effects.as_slice(),
        [Effect::Connect { link, .. }] if link.get() == 3
    ));
    let third = Link::new(3);
    assert_eq!(
        session.tick(at(renew + 13_100)),
        [close(third), lost(Some(third), Lost::Ungreeted, 4_000)],
        "the first serves on while the session waits"
    );
    assert_eq!(session.deadline(), Some(at(renew + 17_100)));
    // A disconnect over the next one closes it alone.
    session.tick(at(renew + 17_100));
    session.answered(at(renew + 17_100), &Ok(opened()));
    let fourth = Link::new(4);
    assert_eq!(
        session.received(at(renew + 17_200), fourth, r#"{"type": "disconnect"}"#),
        Ok(vec![close(fourth), lost(Some(fourth), Lost::Asked, 8_000)])
    );
    assert!(
        session.acknowledge("e1", None).is_ok(),
        "the first serves on"
    );
    assert_eq!(session.stop(), [close(FIRST)]);
}

#[test]
fn the_one_held_ending_hands_over_to_the_next_or_asks_again() {
    let mut session = connected();
    session.received(at(0), FIRST, &lasting(3_600)).unwrap();
    let renew = 3_300_000;
    session.tick(at(renew));
    // Slack ends the first while the next is asked for: the ask goes on.
    assert_eq!(session.closed(at(renew + 10), FIRST, None), []);
    assert_eq!(
        session
            .acknowledge("e1", None)
            .map_err(|error| error.kind()),
        Err("not_ready")
    );
    assert_eq!(session.deadline(), None);
    session.answered(at(renew + 20), &Ok(opened()));
    assert_eq!(session.deadline(), Some(at(renew + 10_020)));
    assert!(matches!(
        session.acknowledge("e1", None).unwrap().as_slice(),
        [Effect::Send { link, .. }] if *link == SECOND
    ));

    // The first is lost while the next opens: the next takes over at once.
    let mut session = connected();
    session.received(at(0), FIRST, &lasting(3_600)).unwrap();
    session.tick(at(renew));
    session.answered(at(renew), &Ok(opened()));
    assert_eq!(session.closed(at(renew + 10), FIRST, None), []);
    assert!(matches!(
        session.acknowledge("e1", None).unwrap().as_slice(),
        [Effect::Send { link, .. }] if *link == SECOND
    ));
    assert_eq!(
        session.received(at(renew + 20), SECOND, &lasting(3_600)),
        Ok(vec![Effect::Hello {
            connections: Some(1)
        }]),
        "nothing is left to close"
    );

    // Both are open when the session stops, or Socket Mode is turned off.
    for stopping in [false, true] {
        let mut session = connected();
        session.received(at(0), FIRST, &lasting(3_600)).unwrap();
        session.tick(at(renew));
        session.answered(at(renew), &Ok(opened()));
        let effects = if stopping {
            session.stop()
        } else {
            session
                .received(
                    at(renew + 10),
                    SECOND,
                    r#"{"type": "disconnect", "reason": "link_disabled"}"#,
                )
                .unwrap()
        };
        let mut expected = vec![close(FIRST), close(SECOND)];
        if !stopping {
            expected.push(Effect::Stop(Error::new(Reason::Disabled)));
        }
        assert_eq!(effects, expected);
        assert_eq!(session.deadline(), None);
    }

    // A refusal while the one held serves stops the session and closes it.
    let mut session = connected();
    session.received(at(0), FIRST, &lasting(3_600)).unwrap();
    session.tick(at(renew));
    assert_eq!(
        session.answered(at(renew), &Ok(answer(401, ""))),
        [close(FIRST), Effect::Stop(Error::refused(401, None))]
    );
}

#[test]
fn a_link_is_the_number_the_session_gave_it() {
    assert_eq!(Link::new(7).get(), 7);
    assert!(Link::new(1) < Link::new(2));
    let shown = format!("{:?}", connected());
    assert!(shown.contains("live: Some"), "{shown}");
    assert!(!shown.contains(TOKEN));
}

#[test]
fn an_app_level_token_a_header_cannot_carry_as_it_is_is_refused_when_it_is_given() {
    for given in [
        "",
        "xapp\n",
        "xapp\r\nX-Other: 1",
        " xapp",
        "xapp ",
        "x\u{f6}pp",
    ] {
        let refused = Session::new(Secret::new(given), Settings::new(), FakeRandom::of([]));
        let refused = refused.map(|_| ()).unwrap_err();
        assert_eq!(refused.reason(), Reason::BadToken, "{given:?}");
    }
}

#[test]
fn a_connection_to_open_is_shown_without_its_ticket() {
    let effect = Effect::Connect {
        link: Link::new(1),
        address: SecretText::plain(ADDRESS),
    };
    assert_eq!(
        format!("{effect:?}"),
        "Connect { link: Link(1), address: \"wss://wss-primary.slack.com/link/?[REDACTED]\" }"
    );
}

#[test]
fn each_effect_is_shown_with_what_it_holds() {
    let envelope = Envelope {
        id: "e-1".to_owned(),
        kind: "events_api".to_owned(),
        payload: "{}".to_owned(),
        accepts_response_payload: false,
        retry_attempt: 0,
        retry_reason: None,
    };
    let error = Error::new(Reason::Outside);
    let frame = SecretText::plain("{}");
    for (effect, shown) in [
        (
            Effect::Send {
                link: FIRST,
                frame: frame.clone(),
            },
            format!("Send {{ link: Link(1), frame: {frame:?} }}"),
        ),
        (
            Effect::Close {
                link: FIRST,
                code: 1000,
            },
            "Close { link: Link(1), code: 1000 }".to_owned(),
        ),
        (
            Effect::Hello {
                connections: Some(2),
            },
            "Hello { connections: Some(2) }".to_owned(),
        ),
        (
            Effect::Envelope(envelope.clone()),
            format!("Envelope({envelope:?})"),
        ),
        (
            lost(None, Lost::Silent, 1000),
            "Lost { link: None, cause: Silent, wait: 1s }".to_owned(),
        ),
        (Effect::Stop(error.clone()), format!("Stop({error:?})")),
    ] {
        assert_eq!(format!("{effect:?}"), shown);
    }
}

#[test]
fn each_effect_names_its_act_in_the_order_acts_lists_them() {
    let envelope = Envelope {
        id: "e-1".to_owned(),
        kind: "events_api".to_owned(),
        payload: "{}".to_owned(),
        accepts_response_payload: false,
        retry_attempt: 0,
        retry_reason: None,
    };
    let effects = [
        Effect::Open(fresh().opening()),
        Effect::Connect {
            link: FIRST,
            address: SecretText::plain(ADDRESS),
        },
        Effect::Send {
            link: FIRST,
            frame: SecretText::plain("{}"),
        },
        Effect::Close {
            link: FIRST,
            code: CLOSE,
        },
        Effect::Hello { connections: None },
        Effect::Envelope(envelope),
        lost(None, Lost::Silent, 1000),
        Effect::Stop(Error::new(Reason::Disabled)),
    ];
    assert_eq!(effects.map(|effect| effect.act()), Effect::ACTS);
}
