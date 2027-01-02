use std::time::Duration;

use lunarlight_http::Method;
use lunarlight_testkit::exchange::header;
use serde_json::{Value as Json, json};

use super::*;
use crate::inbox::Command;
use crate::testing::matrix_text as message;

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
    let since = Syncing::new().since(Cursor::new("s72595_4483_1934"));
    let request = target()
        .sync(&since.clone().wait(Duration::from_secs(20)))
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
        .sync(&since.clone().wait(Duration::from_secs(600)))
        .unwrap();
    assert!(
        long.url
            .expose()
            .contains(&format!("&timeout={MOST_SYNC_WAIT_MS}&"))
    );
    let first = target()
        .sync(&Syncing::new().wait(Duration::from_secs(20)))
        .unwrap();
    assert!(
        first.url.expose().ends_with("&timeout=0"),
        "the first sync waits for nothing"
    );
    let slack = crate::testing::slack();
    assert_eq!(
        slack.sync(&Syncing::new()).unwrap_err().reason(),
        Kind::Unsupported
    );
}

#[test]
fn a_sync_s_commands_are_read_as_a_transaction_s() {
    let since = Syncing::new().since(Cursor::new("s1"));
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
    let read = inbox().read_sync(ROOM, &since, &body).unwrap();
    assert_eq!(read.next().as_str(), "s72595_4483_1934");
    let commands = commands(&read);
    assert_eq!(commands.len(), 1);
    assert_eq!(commands[0].text(), "staging");
    assert_eq!(commands[0].place(), ROOM);
    assert!(commands[0].at().is_some());
    // What a first sync carries was given before anything listened.
    let first = inbox().read_sync(ROOM, &Syncing::new(), &body).unwrap();
    assert!(first.interactions().is_empty());
    assert_eq!(first.next().as_str(), "s72595_4483_1934");
    let elsewhere = inbox()
        .read_sync("!other:example.org", &since, &body)
        .unwrap();
    assert!(
        elsewhere.interactions().is_empty(),
        "another room's are not read"
    );
}

#[test]
fn a_sync_s_answer_that_is_none_is_unread() {
    let since = Syncing::new().since(Cursor::new("s1"));
    for body in [&b"[]"[..], b"{}", br#"{"next_batch":""}"#, b"not json"] {
        let error = inbox().read_sync(ROOM, &since, body).unwrap_err();
        assert_eq!(error.reason(), Kind::Unread, "{body:?}");
    }
    let quiet = inbox()
        .read_sync(ROOM, &since, br#"{"next_batch":"s2"}"#)
        .unwrap();
    assert!(quiet.interactions().is_empty());
    let long = vec![b' '; MOST_SYNC_BYTES + 1];
    assert_eq!(
        inbox().read_sync(ROOM, &since, &long).unwrap_err().reason(),
        Kind::Unread
    );
    assert_eq!(
        inbox()
            .read_sync("room", &since, &synced(&json!([])))
            .unwrap_err()
            .reason(),
        Kind::BadPlace
    );
    assert_eq!(
        Inbox::slack()
            .read_sync(ROOM, &Syncing::new(), b"{}")
            .unwrap_err()
            .reason(),
        Kind::Unsupported
    );
}

/// The filter a sync's URL carries.
fn filter(request: &Request) -> Json {
    let url = request.url.expose().to_string();
    let (_, query) = url.split_once("?filter=").unwrap();
    let (filter, _) = query.split_once('&').unwrap();
    let filter = lunarlight_http::percent::decode_text(filter).unwrap();
    serde_json::from_str(&filter).unwrap()
}

#[test]
fn a_sync_asks_for_as_many_messages_as_the_caller_sets_within_its_bounds() {
    assert_eq!(Syncing::default(), Syncing::new());
    assert_eq!(Syncing::new().most_messages(), SYNC_MESSAGES);
    for (set, asked) in [
        (0, 1),
        (1, 1),
        (50, 50),
        (MOST_SYNC_MESSAGES, MOST_SYNC_MESSAGES),
        (MOST_SYNC_MESSAGES + 1, MOST_SYNC_MESSAGES),
        (usize::MAX, MOST_SYNC_MESSAGES),
    ] {
        let syncing = Syncing::new().messages(set);
        assert_eq!(syncing.most_messages(), asked, "{set}");
        let request = target().sync(&syncing).unwrap();
        assert_eq!(filter(&request)["room"]["timeline"]["limit"], asked);
    }
}

#[test]
fn an_answer_is_read_to_the_bytes_the_messages_asked_for_may_take() {
    let read = |messages: usize| {
        let request = target().sync(&Syncing::new().messages(messages)).unwrap();
        request.most.unwrap()
    };
    // Fewer messages make what the filter cannot leave out no shorter.
    assert_eq!(read(1), MOST_SYNC_BYTES);
    assert_eq!(read(SYNC_MESSAGES), MOST_SYNC_BYTES);
    // Each message more may be as long as an event may be, four times over.
    assert_eq!(read(SYNC_MESSAGES + 1), MOST_SYNC_BYTES + 4 * 65_536);
    assert_eq!(read(MOST_SYNC_MESSAGES), MOST_SYNC_BYTES + 80 * 4 * 65_536);
    // The reader holds to the same.
    let padded = |bytes: usize| {
        let mut body = br#"{"next_batch":"s2"}"#.to_vec();
        body.resize(bytes, b' ');
        body
    };
    let more = Syncing::new().messages(2 * SYNC_MESSAGES);
    let over = padded(MOST_SYNC_BYTES + 1);
    assert!(inbox().read_sync(ROOM, &more, &over).is_ok());
    let error = inbox().read_sync(ROOM, &Syncing::new(), &over).unwrap_err();
    assert_eq!(error.reason(), Kind::Unread);
    let error = inbox()
        .read_sync(ROOM, &more, &padded(read(2 * SYNC_MESSAGES) + 1))
        .unwrap_err();
    assert_eq!(error.reason(), Kind::Unread);
}

#[test]
fn a_sync_says_where_it_begins_and_how_long_it_waits() {
    let first = Syncing::new().wait(Duration::from_secs(600));
    assert_eq!((first.begins(), first.waits()), (None, Duration::ZERO));
    let later = first.since(Cursor::new("s1"));
    assert_eq!(later.begins(), Some(&Cursor::new("s1")));
    assert_eq!(later.waits(), Duration::from_millis(MOST_SYNC_WAIT_MS));
    assert_eq!(
        later.clone().wait(Duration::from_secs(5)).waits(),
        Duration::from_secs(5)
    );
    // A caller who knows its connection is not cut has its own word taken.
    let long = Duration::from_secs(600);
    assert_eq!(later.wait_as_asked(long).waits(), long);
    assert_eq!(
        Syncing::new().wait_as_asked(long).waits(),
        Duration::ZERO,
        "the first sync waits for nothing"
    );
}

#[test]
fn a_sync_whose_events_are_no_list_is_unread() {
    let since = Syncing::new().since(Cursor::new("s1"));
    let event = message("$1", "@ann:example.org", "!deploy staging");
    let read = inbox()
        .read_sync(ROOM, &since, &synced(&json!([event])))
        .unwrap();
    assert_eq!(commands(&read).len(), 1);
    // A timeline Matrix writes with no events holds none.
    let quiet = json!({
        "next_batch": "s2", "rooms": { "join": { ROOM: { "timeline": { "limited": false } } } }
    });
    let read = inbox()
        .read_sync(ROOM, &since, quiet.to_string().as_bytes())
        .unwrap();
    assert!(read.interactions().is_empty());
    for garbled in crate::testing::no_lists(&event) {
        let error = inbox()
            .read_sync(ROOM, &since, &synced(&garbled))
            .unwrap_err();
        assert_eq!(error.reason(), Kind::Unread, "{garbled}");
    }
}
