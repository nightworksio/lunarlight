use lunarlight_testkit::FakeRandom;

use super::*;

const TOKEN: &str = "bot.token-1";

/// The connection lost for `cause`, with a wait of `millis`.
fn lost(cause: Lost, millis: u64) -> Effect {
    Effect::Lost {
        cause,
        wait: Duration::from_millis(millis),
    }
}

fn at(millis: i64) -> Timestamp {
    Timestamp::from_millisecond(millis).unwrap()
}

/// A session whose draws are each `draw`, so every wait falls where it says.
fn session_drawing(draw: u16) -> Session<FakeRandom> {
    session_with(
        Settings::new(),
        FakeRandom::of(draw.to_be_bytes().repeat(64)),
    )
}

fn session_with(settings: Settings, random: FakeRandom) -> Session<FakeRandom> {
    Session::new(
        Secret::new(TOKEN),
        Identify::new(513).properties("linux", "bot", "bot"),
        settings,
        random,
    )
}

/// A session that drew nothing, so its first beat falls a whole interval
/// after the greeting and its waits are not moved.
fn fresh() -> Session<FakeRandom> {
    session_with(Settings::new(), FakeRandom::of([]))
}

fn id(session: &Session<FakeRandom>) -> Option<&str> {
    session.session_id().map(|id| id.expose().as_str())
}

fn sent(effect: &Effect) -> serde_json::Value {
    let Effect::Send(text) = effect else {
        panic!("{effect:?} sends nothing");
    };
    serde_json::from_str(&text.expose()).unwrap()
}

fn received(session: &mut Session<FakeRandom>, now: i64, frame: &serde_json::Value) -> Vec<Effect> {
    session.received(at(now), &frame.to_string()).unwrap()
}

fn hello(session: &mut Session<FakeRandom>, now: i64) -> Vec<Effect> {
    received(
        session,
        now,
        &serde_json::json!({ "op": 10, "d": { "heartbeat_interval": 41250 } }),
    )
}

fn ready(session: &mut Session<FakeRandom>, now: i64) {
    let effects = received(
        session,
        now,
        &serde_json::json!({ "op": 0, "s": 1, "t": "READY", "d": {
            "session_id": "session",
            "resume_gateway_url": "wss://resume.discord.gg/",
        }}),
    );
    assert!(matches!(effects.as_slice(), [Effect::Dispatch(ready)] if ready.name() == "READY"));
}

/// A session connected, greeted and taken up.
fn held() -> Session<FakeRandom> {
    let mut session = fresh();
    session.start(at(0));
    hello(&mut session, 0);
    ready(&mut session, 10);
    session
}

#[test]
fn a_session_connects_to_the_gateway_and_identifies_on_hello() {
    let mut session = fresh();
    assert_eq!(session.deadline(), None);
    assert_eq!(session.start(at(0)), [Effect::Connect(GATEWAY.to_owned())]);
    assert_eq!(session.start(at(0)), [], "a session starts once");
    assert_eq!(session.deadline(), Some(at(20_000)), "greeted within 20 s");
    let effects = hello(&mut session, 0);
    assert_eq!(
        sent(&effects[0]),
        serde_json::json!({ "op": 2, "d": {
            "token": TOKEN,
            "intents": 513,
            "properties": { "os": "linux", "browser": "bot", "device": "bot" },
        }})
    );
    let Effect::Send(identify) = &effects[0] else {
        panic!("it identifies");
    };
    assert!(!identify.redacted().contains(TOKEN));
    assert!(!format!("{effects:?}").contains(TOKEN));
    assert!(!format!("{session:?}").contains(TOKEN));
    assert_eq!(session.deadline(), Some(at(41_250)));
}

#[test]
fn a_session_identifies_as_the_caller_says_and_in_its_shard() {
    let identify = Identify::new(513).shard(1, 4).unwrap();
    assert_eq!(identify.os, std::env::consts::OS);
    assert_eq!(identify.intents(), 513);
    assert_eq!(Identify::new(0).shard(4, 4), None);
    let mut session = Session::new(
        Secret::new(TOKEN),
        identify,
        Settings::default(),
        FakeRandom::of([]),
    );
    session.start(at(0));
    let effects = hello(&mut session, 0);
    let identified = sent(&effects[0]);
    assert_eq!(identified["d"]["shard"], serde_json::json!([1, 4]));
    assert_eq!(identified["d"]["intents"], 513);
    assert_eq!(identified["d"]["properties"]["browser"], "lunarlight");
}

#[test]
fn a_token_and_what_discord_names_are_escaped_where_they_are_written() {
    let mut session = Session::new(
        Secret::new("to\"ken"),
        Identify::new(1).properties("a\"b", "c\\d", "e\nf"),
        Settings::new(),
        FakeRandom::of([]),
    );
    session.start(at(0));
    let identified = sent(&hello(&mut session, 0)[0]);
    assert_eq!(identified["d"]["token"], "to\"ken");
    assert_eq!(identified["d"]["properties"]["os"], "a\"b");
    assert_eq!(identified["d"]["properties"]["device"], "e\nf");
}

#[test]
fn the_first_beat_falls_at_a_share_of_the_interval_and_each_after_a_whole_one() {
    let mut session = session_drawing(16_384);
    session.start(at(0));
    hello(&mut session, 1_000);
    assert_eq!(session.deadline(), Some(at(1_000 + 10_312)));
    assert_eq!(session.tick(at(11_311)), [], "not due yet");
    let beat = session.tick(at(11_312));
    assert_eq!(sent(&beat[0]), serde_json::json!({ "op": 1, "d": null }));
    assert_eq!(session.deadline(), Some(at(11_312 + 41_250)));
}

#[test]
fn a_greeting_s_interval_is_read_where_it_is_one_and_never_shorter_than_a_second() {
    for (said, every) in [
        (serde_json::json!({}), 41_250),
        (serde_json::json!({ "heartbeat_interval": 0 }), 41_250),
        (serde_json::json!({ "heartbeat_interval": -1 }), 41_250),
        (serde_json::json!({ "heartbeat_interval": 1.5 }), 41_250),
        (serde_json::json!({ "heartbeat_interval": "45000" }), 41_250),
        (serde_json::json!({ "heartbeat_interval": 1 }), 1_000),
        (serde_json::json!({ "heartbeat_interval": 45_000 }), 45_000),
    ] {
        let mut session = fresh();
        session.start(at(0));
        received(&mut session, 0, &serde_json::json!({ "op": 10, "d": said }));
        assert_eq!(session.deadline(), Some(at(every)), "{said}");
    }
    let mut bare = fresh();
    bare.start(at(0));
    received(&mut bare, 0, &serde_json::json!({ "op": 10 }));
    assert_eq!(bare.deadline(), Some(at(41_250)));
}

#[test]
fn a_beat_carries_the_last_sequence_and_an_unacknowledged_beat_reconnects() {
    let mut session = held();
    let beat = session.tick(at(41_250));
    assert_eq!(sent(&beat[0]), serde_json::json!({ "op": 1, "d": 1 }));
    assert_eq!(
        received(&mut session, 41_300, &serde_json::json!({ "op": 11 })),
        []
    );
    let again = session.tick(at(82_500));
    assert!(matches!(again.as_slice(), [Effect::Send(_)]));
    assert_eq!(
        session.tick(at(123_750)),
        [
            Effect::Close(RESUMING_CLOSE),
            lost(Lost::Unacknowledged, 1_000)
        ],
        "Discord did not acknowledge the last"
    );
    assert_eq!(session.deadline(), Some(at(124_750)));
    assert_eq!(session.tick(at(124_749)), []);
    assert_eq!(
        session.tick(at(124_750)),
        [Effect::Connect(
            "wss://resume.discord.gg/?v=10&encoding=json".to_owned()
        )]
    );
}

#[test]
fn discord_asking_for_a_beat_is_answered_at_once() {
    let mut session = held();
    let asked = received(&mut session, 20, &serde_json::json!({ "op": 1 }));
    assert_eq!(sent(&asked[0]), serde_json::json!({ "op": 1, "d": 1 }));
    assert_eq!(session.deadline(), Some(at(41_250)), "the beats keep time");
}

#[test]
fn a_session_resumes_only_under_its_domains() {
    let mut session = fresh();
    session.start(at(0));
    hello(&mut session, 0);
    received(
        &mut session,
        1,
        &serde_json::json!({ "op": 0, "s": 1, "t": "READY", "d": {
            "session_id": "session",
            "resume_gateway_url": "wss://resume.evil.example/",
        }}),
    );
    received(&mut session, 2, &serde_json::json!({ "op": 7 }));
    assert_eq!(session.url(), GATEWAY);
    let proxy = HostName::new("proxy.example").unwrap();
    let mut proxied = session_with(Settings::new().domains(vec![proxy]), FakeRandom::of([]));
    proxied.start(at(0));
    hello(&mut proxied, 0);
    received(
        &mut proxied,
        1,
        &serde_json::json!({ "op": 0, "s": 1, "t": "READY", "d": {
            "session_id": "session",
            "resume_gateway_url": "wss://resume.proxy.example/?ignored=1",
        }}),
    );
    received(&mut proxied, 2, &serde_json::json!({ "op": 7 }));
    assert_eq!(
        proxied.url(),
        "wss://resume.proxy.example/?v=10&encoding=json"
    );
}

#[test]
fn a_session_told_to_reconnect_resumes_where_discord_said() {
    let mut session = held();
    assert_eq!(
        received(&mut session, 20, &serde_json::json!({ "op": 7 })),
        [Effect::Close(RESUMING_CLOSE), lost(Lost::Asked, 1_000)]
    );
    assert_eq!(
        session.received(at(21), r#"{"op": 0, "t": "LATE", "s": 9}"#),
        Ok(vec![]),
        "a frame of the connection that is gone is not read"
    );
    assert_eq!(session.closed(at(22), Some(1006)), [], "its end neither");
    assert_eq!(session.sequence(), Some(1));
    session.tick(at(1_020));
    let effects = hello(&mut session, 1_100);
    assert_eq!(
        sent(&effects[0]),
        serde_json::json!({ "op": 6, "d": { "token": TOKEN, "session_id": "session", "seq": 1 } })
    );
    assert!(!format!("{effects:?}").contains(TOKEN));
    let Effect::Send(resume) = &effects[0] else {
        panic!("it resumes");
    };
    assert!(
        resume.to_string().contains(r#""session_id":[REDACTED]"#),
        "{resume}"
    );
    assert_eq!(session.url(), GATEWAY, "resuming is done once it is sent");
    let resumed = received(
        &mut session,
        1_200,
        &serde_json::json!({ "op": 0, "s": 2, "t": "RESUMED", "d": {} }),
    );
    assert!(
        matches!(resumed.as_slice(), [Effect::Dispatch(resumed)] if resumed.name() == "RESUMED")
    );
    assert_eq!(id(&session), Some("session"));
}

#[test]
fn an_invalid_session_identifies_afresh_after_a_wait_unless_discord_says_it_resumes() {
    let mut session = session_drawing(0);
    session.start(at(0));
    hello(&mut session, 0);
    ready(&mut session, 10);
    assert_eq!(
        received(
            &mut session,
            20,
            &serde_json::json!({ "op": 9, "d": false })
        ),
        [Effect::Close(ENDING_CLOSE), lost(Lost::Invalid, 1_000)]
    );
    assert_eq!(id(&session), None);
    assert_eq!(session.sequence(), None);
    // One to five seconds, as Discord asks, and at least the backoff's wait.
    assert_eq!(session.deadline(), Some(at(1_020)));
    assert_eq!(
        session.tick(at(1_020)),
        [Effect::Connect(GATEWAY.to_owned())]
    );
    assert_eq!(sent(&hello(&mut session, 1_100)[0])["op"], 2);
    ready(&mut session, 1_200);
    assert_eq!(
        received(
            &mut session,
            1_300,
            &serde_json::json!({ "op": 9, "d": true })
        ),
        [Effect::Close(RESUMING_CLOSE), lost(Lost::Invalid, 500)]
    );
    assert_eq!(id(&session), Some("session"));

    let mut undrawn = held();
    received(&mut undrawn, 20, &serde_json::json!({ "op": 9 }));
    assert_eq!(
        undrawn.deadline(),
        Some(at(5_020)),
        "the longest, with no draw"
    );
    let mut unopened = fresh();
    unopened.start(at(0));
    assert_eq!(
        unopened.closed(at(0), None),
        [lost(Lost::Closed(None), 1_000)]
    );
    assert_eq!(unopened.url(), GATEWAY);
    unopened.tick(at(1_000));
    assert_eq!(sent(&hello(&mut unopened, 1_010)[0])["op"], 2);
    let mut unready = fresh();
    unready.start(at(0));
    hello(&mut unready, 0);
    received(&mut unready, 1, &serde_json::json!({ "op": 9, "d": true }));
    assert_eq!(unready.url(), GATEWAY, "nothing to resume");
}

#[test]
fn a_close_reconnecting_cannot_help_stops_and_any_other_resumes() {
    for code in FATAL {
        let mut session = held();
        let stopped = session.closed(at(20), Some(code));
        assert_eq!(stopped, [Effect::Stop(Error::closed(code))]);
        assert_eq!(session.deadline(), None);
        assert_eq!(session.tick(at(100_000)), []);
        assert_eq!(session.closed(at(20), None), []);
    }
    for code in [Some(4000), Some(1006), None] {
        let mut session = held();
        assert_eq!(
            session.closed(at(20), code),
            [lost(Lost::Closed(code), 1_000)]
        );
        assert_eq!(session.url(), "wss://resume.discord.gg/?v=10&encoding=json");
    }
}

#[test]
fn a_session_that_cannot_be_taken_up_again_starts_afresh() {
    for code in UNRESUMABLE {
        let mut session = held();
        assert_eq!(
            session.closed(at(20), Some(code)),
            [lost(Lost::Closed(Some(code)), 1_000)],
            "{code}"
        );
        assert_eq!(session.url(), GATEWAY);
        session.tick(at(10_000));
        assert_eq!(sent(&hello(&mut session, 10_100)[0])["op"], 2);
    }
}

#[test]
fn each_wait_doubles_until_discord_takes_the_session_up() {
    let mut session = fresh();
    session.start(at(0));
    let mut now = 0;
    for wait in [1_000, 2_000, 4_000] {
        session.closed(at(now), None);
        assert_eq!(session.deadline(), Some(at(now + wait)));
        now += wait;
        session.tick(at(now));
    }
    hello(&mut session, now);
    ready(&mut session, now);
    session.closed(at(now), None);
    assert_eq!(
        session.deadline(),
        Some(at(now + 1_000)),
        "taken up, it starts over"
    );
    let jittered = Settings::new().backoff(Backoff::STANDARD);
    let mut spread = session_with(jittered, FakeRandom::of([0, 0, 0, 0]));
    spread.start(at(0));
    spread.closed(at(0), None);
    assert_eq!(spread.deadline(), Some(at(500)));
}

#[test]
fn every_event_is_handed_over_with_its_data_as_discord_wrote_it() {
    let mut session = held();
    let frame = r#"{"op":0,"s":5,"t":"INTERACTION_CREATE","d":{ "id": "900", "token": "interaction-token" }}"#;
    let effects = session.received(at(20), frame).unwrap();
    let [Effect::Dispatch(dispatch)] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    assert_eq!(dispatch.name(), "INTERACTION_CREATE");
    assert_eq!(dispatch.sequence(), Some(5));
    assert_eq!(
        dispatch.data(),
        r#"{ "id": "900", "token": "interaction-token" }"#
    );
    let shown = format!("{dispatch:?}");
    assert!(!shown.contains("interaction-token"), "{shown}");
    assert!(shown.contains("45 bytes"), "{shown}");
    let one = Dispatch {
        name: "X".to_owned(),
        sequence: None,
        data: "0".to_owned(),
    };
    assert_eq!(
        format!("{one:?}"),
        r#"Dispatch { name: "X", sequence: None, data: 1 byte }"#
    );
    assert_eq!(session.sequence(), Some(5));
    let bare = session.received(at(21), r#"{"op":0,"t":"X"}"#).unwrap();
    assert!(
        matches!(bare.as_slice(), [Effect::Dispatch(x)] if x.data() == "null" && x.sequence().is_none())
    );
    assert_eq!(session.sequence(), Some(5), "no sequence keeps the last");
    assert_eq!(session.received(at(22), r#"{"op":3}"#), Ok(vec![]));
    // A number too large for a float is JSON, and is handed over as written.
    let large = "-99999999999999999999.5E899999999999";
    let frame = format!(r#"{{"op":0,"s":6,"t":"","d":{large}}}"#);
    let effects = session.received(at(23), &frame).unwrap();
    assert!(
        matches!(effects.as_slice(), [Effect::Dispatch(x)] if x.data() == large),
        "{effects:?}"
    );
}

#[test]
fn a_frame_not_written_as_discord_writes_one_is_refused_and_changes_nothing() {
    let mut session = held();
    for (frame, kind) in [
        ("not json", "unreadable"),
        ("[1]", "malformed"),
        (r#"{"d": 1}"#, "malformed"),
        (r#"{"op": "1"}"#, "malformed"),
        (r#"{"op": -1}"#, "malformed"),
        (r#"{"op": 1.0}"#, "malformed"),
        (r#"{"op": 1e1}"#, "malformed"),
        (r#"{"op": 11, "s": 1E+1}"#, "malformed"),
        (r#"{"op": 0, "s": 2}"#, "malformed"),
        (r#"{"op": 0, "t": 1}"#, "malformed"),
        (r#"{"op": 11, "s": "2"}"#, "malformed"),
        (r#"{"op": 11, "op": 1}"#, "repeated"),
    ] {
        assert_eq!(
            session
                .received(at(20), frame)
                .map_err(|error| error.kind()),
            Err(kind),
            "{frame}"
        );
    }
    assert_eq!(session.sequence(), Some(1));
    let mut small = session_with(
        Settings::new().limits(Limits::default().bytes(16).depth(2)),
        FakeRandom::of([]),
    );
    small.start(at(0));
    assert_eq!(
        small
            .received(at(0), r#"{"op": 10, "d": {"heartbeat_interval": 1}}"#)
            .map_err(|error| error.kind()),
        Err("too_large")
    );
}

#[test]
fn what_the_caller_sends_waits_for_the_session_and_keeps_to_the_rate_limit() {
    let mut session = fresh();
    assert_eq!(
        session.send(at(0), 3, "{}").map_err(|error| error.kind()),
        Err("not_ready")
    );
    session.start(at(0));
    hello(&mut session, 0);
    assert_eq!(
        session.send(at(0), 3, "{}").map_err(|error| error.kind()),
        Err("not_ready"),
        "not before Discord takes the session up"
    );
    received(
        &mut session,
        0,
        &serde_json::json!({ "op": 0, "s": 1, "t": "GUILD_CREATE", "d": {} }),
    );
    assert_eq!(
        session.send(at(0), 3, "{}").map_err(|error| error.kind()),
        Err("not_ready"),
        "an event that is not READY or RESUMED takes nothing up"
    );
    ready(&mut session, 0);
    let presence = r#" {"status": "idle", "afk": false} "#;
    let sent_now = session.send(at(1), 3, presence).unwrap();
    assert_eq!(
        sent(&sent_now[0]),
        serde_json::json!({ "op": 3, "d": { "status": "idle", "afk": false } })
    );
    for op in [1, 2, 6] {
        assert_eq!(
            session.send(at(1), op, "{}").map_err(|error| error.kind()),
            Err("reserved")
        );
    }
    assert_eq!(
        session.send(at(1), 3, "{").map_err(|error| error.kind()),
        Err("bad_payload")
    );
    let long = format!("\"{}\"", "a".repeat(MOST_PAYLOAD_BYTES - 2));
    assert_eq!(
        session.send(at(1), 3, &long).map_err(|error| error.kind()),
        Err("oversized")
    );
    let nearly = format!("\"{}\"", "a".repeat(MOST_PAYLOAD_BYTES - 12));
    assert_eq!(
        session
            .send(at(1), 3, &nearly)
            .map_err(|error| error.kind()),
        Err("oversized"),
        "the frame around it counts"
    );
    // The identification and one send are in the window; one beat a
    // window and one asked for are held back with the identification.
    let held_back = held_for_beats(Duration::from_millis(41_250));
    assert_eq!(held_back, 3);
    for _ in 2..(MOST_SENT - held_back) {
        assert!(session.send(at(2), 3, "{}").is_ok());
    }
    let limited = session.send(at(30_000), 3, "{}").unwrap_err();
    assert_eq!(limited.kind(), "limited");
    assert_eq!(limited.retry_after(), Some(Duration::from_secs(30)));
    assert!(
        session.send(at(60_001), 3, "{}").is_ok(),
        "the oldest left the window"
    );
    let beat = session.tick(at(41_250));
    assert!(
        matches!(beat.as_slice(), [Effect::Send(_)]),
        "a beat always goes"
    );
}

#[test]
fn a_frame_of_the_most_bytes_is_sent() {
    let mut session = held();
    // Discord takes a frame of 4096 bytes at most: `{"op":3,"d":` before
    // the payload and `}` after it, and the payload a text of the rest.
    let payload = "a".repeat(4_096 - 15);
    let effects = session.send(at(11), 3, &format!("\"{payload}\"")).unwrap();
    let [Effect::Send(text)] = effects.as_slice() else {
        panic!("{effects:?} sends no frame");
    };
    assert_eq!(text.expose().len(), 4_096);
    assert_eq!(*text.expose(), format!("{{\"op\":3,\"d\":\"{payload}\"}}"));
}

#[test]
fn beats_hold_back_what_a_window_holds_of_them() {
    assert_eq!(held_for_beats(Duration::from_secs(1)), 62);
    assert_eq!(held_for_beats(Duration::from_mins(2)), 2);
    assert_eq!(held_for_beats(Duration::ZERO), 2);
    assert_eq!(held_for_beats(Duration::from_millis(1)), MOST_SENT);
}

#[test]
fn the_session_s_own_frames_never_overflow_the_window() {
    let mut session = held();
    for now in 0..(i64::try_from(MOST_SENT).unwrap() + 5) {
        received(&mut session, 20 + now, &serde_json::json!({ "op": 1 }));
    }
    assert_eq!(session.sent.len(), MOST_SENT);
}

#[test]
fn a_session_stopped_closes_its_connection_and_does_nothing_more() {
    let mut session = held();
    assert_eq!(session.stop(), [Effect::Close(ENDING_CLOSE)]);
    assert_eq!(session.stop(), []);
    assert_eq!(session.start(at(0)), []);
    assert_eq!(session.received(at(0), r#"{"op": 7}"#), Ok(vec![]));
    let mut idle = fresh();
    assert_eq!(idle.stop(), []);
}

#[test]
fn a_gateway_is_a_wss_address_given_the_gateway_s_query_where_it_names_none() {
    let settings = Settings::new()
        .gateway("wss://gateway-us-east1-b.discord.gg")
        .unwrap();
    let mut session = session_with(settings, FakeRandom::of([]));
    assert_eq!(
        session.start(at(0)),
        [Effect::Connect(
            "wss://gateway-us-east1-b.discord.gg/?v=10&encoding=json".to_owned()
        )]
    );
    let asked = Settings::new().gateway("wss://g.example/?v=9").unwrap();
    assert_eq!(asked.gateway, "wss://g.example/?v=9");
    assert_eq!(asked.query.as_deref(), Some("v=9"));
    assert_eq!(
        Settings::new()
            .gateway("https://gateway.discord.gg/")
            .map_err(|error| error.kind()),
        Err("bad_url")
    );
}

#[test]
fn a_connection_not_greeted_in_time_is_closed_and_taken_up_again_after_a_wait() {
    let mut session = held();
    assert_eq!(
        session.closed(at(20), Some(1006)),
        [lost(Lost::Closed(Some(1006)), 1_000)],
        "a connection lost resumes"
    );
    assert_eq!(session.deadline(), Some(at(1_020)));
    assert_eq!(
        session.tick(at(1_020)),
        [Effect::Connect(
            "wss://resume.discord.gg/?v=10&encoding=json".to_owned()
        )]
    );
    assert_eq!(session.deadline(), Some(at(21_020)));
    assert_eq!(session.tick(at(21_019)), []);
    assert_eq!(
        session.tick(at(21_020)),
        [Effect::Close(RESUMING_CLOSE), lost(Lost::Ungreeted, 2_000)],
        "the session is kept on Discord's side"
    );
    assert_eq!(session.deadline(), Some(at(23_020)), "the wait doubled");
    assert_eq!(
        session.closed(at(21_030), Some(1006)),
        [],
        "closed by the session"
    );
    assert_eq!(
        session.tick(at(23_020)),
        [Effect::Connect(
            "wss://resume.discord.gg/?v=10&encoding=json".to_owned()
        )]
    );
    let effects = hello(&mut session, 23_100);
    assert_eq!(sent(&effects[0])["op"], 6, "it resumes");

    let mut patient = session_with(
        Settings::new().hello_within(Duration::from_secs(90)),
        FakeRandom::of([]),
    );
    patient.start(at(5));
    assert_eq!(patient.deadline(), Some(at(90_005)));
    assert_eq!(
        patient.send(at(6), 3, "{}").map_err(|error| error.kind()),
        Err("not_ready")
    );
    assert_eq!(
        patient.received(at(6), r#"{"op": 11}"#),
        Ok(vec![]),
        "an acknowledgement before the greeting changes nothing"
    );
    assert_eq!(patient.deadline(), Some(at(90_005)));
    assert_eq!(patient.stop(), [Effect::Close(ENDING_CLOSE)]);
}

#[test]
fn a_session_taken_up_hands_over_what_resumes_it() {
    let mut session = fresh();
    assert_eq!(session.resumable(), None);
    session.start(at(0));
    hello(&mut session, 0);
    assert_eq!(session.resumable(), None, "not yet taken up");
    ready(&mut session, 10);
    let resumable = session.resumable().unwrap();
    assert_eq!(resumable.session_id().expose(), "session");
    assert_eq!(resumable.sequence(), 1);
    assert_eq!(resumable.url(), Some("wss://resume.discord.gg/"));
    assert_eq!(
        format!("{resumable:?}"),
        "Resumable { id: [REDACTED], sequence: 1, url: Some(\"wss://resume.discord.gg/\") }"
    );
    let shown = format!("{resumable:?} {session:?}");
    assert_eq!(
        format!("{session:?}"),
        "Session { token: [REDACTED], identify: Identify { intents: 513, os: \"linux\", \
         browser: \"bot\", device: \"bot\", shard: None }, state: Open(Beat { every: 41.25s, \
         next: 1970-01-01T00:00:41.25Z, acknowledged: true, ready: true }), sequence: Some(1), \
         id: Some([REDACTED]), resuming: false, failures: 0, .. }"
    );
    assert!(!shown.contains("\"session\""), "{shown}");
    assert!(shown.contains("[REDACTED]"));
    assert_eq!(session.suspend(), [Effect::Close(RESUMING_CLOSE)]);
    assert_eq!(session.suspend(), [], "suspended once");
    assert_eq!(session.tick(at(100_000)), []);
    assert_eq!(
        session.resumable(),
        Some(resumable.clone()),
        "kept for another"
    );

    let mut next = Session::resume_from(
        Secret::new(TOKEN),
        Identify::new(513),
        Settings::new(),
        FakeRandom::of([]),
        resumable,
    );
    assert_eq!(
        next.start(at(0)),
        [Effect::Connect(
            "wss://resume.discord.gg/?v=10&encoding=json".to_owned()
        )]
    );
    let effects = hello(&mut next, 10);
    assert_eq!(
        sent(&effects[0]),
        serde_json::json!({ "op": 6, "d": { "token": TOKEN, "session_id": "session", "seq": 1 } })
    );
    assert_eq!(next.stop(), [Effect::Close(ENDING_CLOSE)]);
    assert_eq!(next.resumable(), None, "a session ended cannot be taken up");
}

#[test]
fn a_resumption_outside_the_domains_is_taken_up_at_the_gateway() {
    let outside = Resumable::new(Secret::new("s"), 7, Some("wss://evil.example/")).unwrap();
    let mut session = Session::resume_from(
        Secret::new(TOKEN),
        Identify::new(1),
        Settings::new(),
        FakeRandom::of([]),
        outside,
    );
    assert_eq!(session.start(at(0)), [Effect::Connect(GATEWAY.to_owned())]);
    let effects = hello(&mut session, 10);
    assert_eq!(sent(&effects[0])["d"]["seq"], 7);
    assert_eq!(
        session
            .resumable()
            .map(|resumable| resumable.url().map(ToOwned::to_owned)),
        Some(None)
    );
    let nowhere = Resumable::new(Secret::new("s"), 7, None).unwrap();
    assert_eq!(nowhere.url(), None);
    for refused in [
        "https://resume.discord.gg/",
        "wss://user@resume.discord.gg/",
    ] {
        assert_eq!(
            Resumable::new(Secret::new("s"), 7, Some(refused)).map_err(|error| error.kind()),
            Err("bad_url")
        );
    }
    // Discord refusing the resumption: the session identifies afresh.
    let mut refused = Session::resume_from(
        Secret::new(TOKEN),
        Identify::new(1),
        Settings::new(),
        FakeRandom::of([]),
        Resumable::new(Secret::new("s"), 7, None).unwrap(),
    );
    refused.start(at(0));
    hello(&mut refused, 10);
    assert_eq!(
        received(
            &mut refused,
            20,
            &serde_json::json!({ "op": 9, "d": false })
        ),
        [Effect::Close(ENDING_CLOSE), lost(Lost::Invalid, 5_000)]
    );
    assert_eq!(refused.resumable(), None);
    let mut idle = fresh();
    assert_eq!(idle.suspend(), [], "nothing open to close");
}

#[test]
fn a_session_says_how_often_it_beats_and_whether_discord_took_it_up() {
    let mut session = fresh();
    assert_eq!((session.beat_every(), session.taken_up()), (None, false));
    session.start(at(0));
    assert_eq!((session.beat_every(), session.taken_up()), (None, false));
    hello(&mut session, 0);
    let every = Some(Duration::from_millis(41_250));
    assert_eq!((session.beat_every(), session.taken_up()), (every, false));
    ready(&mut session, 10);
    assert_eq!((session.beat_every(), session.taken_up()), (every, true));
    // A beat sent changes neither.
    session.tick(at(41_250));
    assert_eq!((session.beat_every(), session.taken_up()), (every, true));
    session.closed(at(41_260), None);
    assert_eq!((session.beat_every(), session.taken_up()), (None, false));
    // The next connection is greeted with its own interval, and is taken
    // up only once Discord says so there.
    session.tick(at(42_260));
    received(
        &mut session,
        42_270,
        &serde_json::json!({ "op": 10, "d": { "heartbeat_interval": 30_000 } }),
    );
    assert_eq!(
        (session.beat_every(), session.taken_up()),
        (Some(Duration::from_secs(30)), false)
    );
    received(
        &mut session,
        42_280,
        &serde_json::json!({ "op": 0, "s": 2, "t": "RESUMED", "d": {} }),
    );
    assert!(session.taken_up());
    session.stop();
    assert_eq!((session.beat_every(), session.taken_up()), (None, false));
}

#[test]
fn a_caller_that_waits_itself_is_told_of_each_loss_with_no_wait() {
    // One draw alone: the first beat's, where no loss takes it.
    let mut session = session_with(Settings::new().caller_waits(), FakeRandom::of([128, 0]));
    session.start(at(0));
    for now in [10, 20, 30] {
        assert_eq!(session.closed(at(now), None), [lost(Lost::Closed(None), 0)]);
        assert_eq!(session.deadline(), Some(at(now)), "it connects when asked");
        assert_eq!(session.tick(at(now)), [Effect::Connect(GATEWAY.to_owned())]);
    }
    hello(&mut session, 40);
    assert_eq!(
        session.deadline(),
        Some(at(40 + 20_625)),
        "the draw was kept"
    );
    ready(&mut session, 50);
    // Every way a connection is lost leaves the wait to the caller.
    assert_eq!(
        received(&mut session, 60, &serde_json::json!({ "op": 7 })),
        [Effect::Close(RESUMING_CLOSE), lost(Lost::Asked, 0)]
    );
    assert_eq!(session.tick(at(60)).len(), 1);
    assert_eq!(
        session.tick(at(60 + 20_000)),
        [Effect::Close(RESUMING_CLOSE), lost(Lost::Ungreeted, 0)]
    );
    // The wait Discord asks for before a session starts afresh is kept.
    let mut invalid = session_with(Settings::new().caller_waits(), FakeRandom::of([]));
    invalid.start(at(0));
    hello(&mut invalid, 0);
    ready(&mut invalid, 10);
    assert_eq!(
        received(
            &mut invalid,
            20,
            &serde_json::json!({ "op": 9, "d": false })
        ),
        [Effect::Close(ENDING_CLOSE), lost(Lost::Invalid, 5_000)]
    );
    assert_eq!(invalid.deadline(), Some(at(5_020)));
}

#[test]
fn a_session_that_waits_itself_counts_each_loss_and_one_that_does_not_counts_none() {
    let mut own = fresh();
    own.start(at(0));
    own.closed(at(0), None);
    own.tick(at(1_000));
    assert_eq!(
        own.closed(at(1_000), None),
        [lost(Lost::Closed(None), 2_000)]
    );
    // Left to the caller and handed back, nothing was counted meanwhile.
    let mut caller = session_with(Settings::new().caller_waits(), FakeRandom::of([]));
    caller.start(at(0));
    caller.closed(at(0), None);
    caller.tick(at(0));
    caller.closed(at(1), None);
    assert!(format!("{caller:?}").contains("failures: 0"), "{caller:?}");
    assert!(format!("{own:?}").contains("failures: 2"), "{own:?}");
}

#[test]
fn each_effect_names_its_act_in_the_order_acts_lists_them() {
    let dispatch = Dispatch {
        name: "READY".to_owned(),
        sequence: Some(1),
        data: "{}".to_owned(),
    };
    let effects = [
        Effect::Connect(GATEWAY.to_owned()),
        Effect::Send(SecretText::plain("{}")),
        Effect::Close(ENDING_CLOSE),
        Effect::Dispatch(dispatch),
        lost(Lost::Asked, 1_000),
        Effect::Stop(Error::closed(4004)),
    ];
    assert_eq!(effects.map(|effect| effect.act()), Effect::ACTS);
}

mod cut;
