use std::time::Duration;

use lunarlight_http::Method;
use lunarlight_testkit::exchange::header;
use serde_json::{Value as Json, json};

use super::*;
use crate::inbox::Command;

const ROOM: &str = "!room:m.example";

fn target() -> Target {
    crate::testing::matrix()
}

fn inbox() -> Inbox {
    Inbox::matrix("!deploy", "@bot:example.org").unwrap()
}

/// A sync's answer, its room's timeline `events`.
fn synced(events: &Json) -> Vec<u8> {
    json!({
        "next_batch": "s72595_4483_1934",
        "rooms": { "join": { ROOM: { "timeline": { "events": events, "limited": false } } } }
    })
    .to_string()
    .into_bytes()
}

fn message(id: &str, sender: &str, body: &str) -> Json {
    json!({
        "type": "m.room.message", "event_id": id, "sender": sender,
        "origin_server_ts": 1_800_000_000_000_u64,
        "content": { "msgtype": "m.text", "body": body }
    })
}

fn commands(read: &Synced) -> Vec<&Command> {
    read.interactions()
        .iter()
        .map(|read| match read {
            Interaction::Command(command) => command,
            other => panic!("{other:?} is no command"),
        })
        .collect()
}

#[test]
fn a_sync_asks_for_the_room_s_messages_alone_since_the_last() {
    let since = Cursor::new("s72595_4483_1934");
    let request = target()
        .sync(Some(&since), Duration::from_secs(20))
        .unwrap();
    assert_eq!(request.method, Method::Get);
    let url = request.url.expose();
    let url = url.as_str();
    assert!(url.starts_with("https://m.example/_matrix/client/v3/sync?filter=%7B%22presence%22"));
    assert!(
        url.ends_with("&timeout=20000&since=s72595_4483_1934"),
        "{url}"
    );
    assert!(url.contains("%22rooms%22%3A%5B%22%21room%3Am.example%22%5D"));
    assert!(header(&request, "authorization").is_some());
    assert!(!format!("{request:?}").contains("hidden"));
    let long = target()
        .sync(Some(&since), Duration::from_secs(600))
        .unwrap();
    assert!(
        long.url
            .expose()
            .contains(&format!("&timeout={MOST_SYNC_WAIT_MS}&"))
    );
    let first = target().sync(None, Duration::from_secs(20)).unwrap();
    assert!(
        first.url.expose().ends_with("&timeout=0"),
        "the first sync waits for nothing"
    );
    let slack = crate::testing::slack();
    assert_eq!(
        slack.sync(None, Duration::ZERO).unwrap_err().reason(),
        Kind::Unsupported
    );
}

#[test]
fn a_sync_s_commands_are_read_as_a_transaction_s() {
    let since = Cursor::new("s1");
    let body = synced(&json!([
        message("$1", "@ann:example.org", "!deploy staging"),
        message("$2", "@bot:example.org", "!deploy loop"),
        message("$3", "@ann:example.org", "hello"),
        {
            "type": "m.room.message", "event_id": "$4", "sender": "@ann:example.org",
            "content": {
                "msgtype": "m.text", "body": "* !deploy production",
                "m.relates_to": { "rel_type": "m.replace", "event_id": "$1" }
            }
        },
    ]));
    let read = inbox().read_sync(ROOM, Some(&since), &body).unwrap();
    assert_eq!(read.next().as_str(), "s72595_4483_1934");
    let commands = commands(&read);
    assert_eq!(commands.len(), 1);
    assert_eq!(commands[0].text(), "staging");
    assert_eq!(commands[0].place(), ROOM);
    assert!(commands[0].at().is_some());
    // What a first sync carries was given before anything listened.
    let first = inbox().read_sync(ROOM, None, &body).unwrap();
    assert!(first.interactions().is_empty());
    assert_eq!(first.next().as_str(), "s72595_4483_1934");
    let elsewhere = inbox()
        .read_sync("!other:example.org", Some(&since), &body)
        .unwrap();
    assert!(
        elsewhere.interactions().is_empty(),
        "another room's are not read"
    );
}

#[test]
fn a_sync_s_answer_that_is_none_is_unread() {
    let since = Cursor::new("s1");
    for body in [&b"[]"[..], b"{}", br#"{"next_batch":""}"#, b"not json"] {
        let error = inbox().read_sync(ROOM, Some(&since), body).unwrap_err();
        assert_eq!(error.reason(), Kind::Unread, "{body:?}");
    }
    let quiet = inbox()
        .read_sync(ROOM, Some(&since), br#"{"next_batch":"s2"}"#)
        .unwrap();
    assert!(quiet.interactions().is_empty());
    let long = vec![b' '; MOST_SYNC_BYTES + 1];
    assert_eq!(
        inbox()
            .read_sync(ROOM, Some(&since), &long)
            .unwrap_err()
            .reason(),
        Kind::Unread
    );
    assert_eq!(
        inbox()
            .read_sync("room", Some(&since), &synced(&json!([])))
            .unwrap_err()
            .reason(),
        Kind::BadPlace
    );
    assert_eq!(
        Inbox::slack()
            .read_sync(ROOM, None, b"{}")
            .unwrap_err()
            .reason(),
        Kind::Unsupported
    );
}
