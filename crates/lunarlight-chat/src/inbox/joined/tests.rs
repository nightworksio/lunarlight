use std::time::Duration;

use lunarlight_http::{Method, percent};
use lunarlight_testkit::exchange::header;
use serde_json::{Value as Json, json};

use super::*;
use crate::inbox::{Command, MOST_SYNC_BYTES, MOST_SYNC_WAIT_MS};
use crate::testing::{matrix as room, matrix_text as message, slack};

const DEPLOYS: &str = "!deploys:m.example";
const OPS: &str = "!ops:other.example";

fn inbox() -> Inbox {
    Inbox::matrix("!deploy", "@bot:m.example").unwrap()
}

/// A sync's answer, each room joined with its timeline's events.
fn synced(rooms: &Json) -> Vec<u8> {
    let joined: serde_json::Map<String, Json> = rooms
        .as_object()
        .unwrap()
        .iter()
        .map(|(room, events)| (room.clone(), json!({ "timeline": { "events": events } })))
        .collect();
    json!({ "next_batch": "s2", "rooms": { "join": joined } })
        .to_string()
        .into_bytes()
}

fn commands(read: &Synced) -> Vec<(&str, &str, &str)> {
    read.interactions()
        .iter()
        .map(|read| match read {
            Interaction::Command(command) => {
                let command: &Command = command;
                (command.place(), command.user(), command.text())
            }
            other => panic!("{other:?} is no command"),
        })
        .collect()
}

/// The filter a sync's URL carries, and what follows it.
fn asked(request: &Request) -> (Json, String) {
    let url = request.url.expose().to_string();
    let query = url
        .strip_prefix("https://m.example/_matrix/client/v3/sync?filter=")
        .unwrap();
    let (filter, rest) = query.split_once('&').unwrap();
    let filter = percent::decode_text(filter).unwrap();
    (serde_json::from_str(&filter).unwrap(), rest.to_owned())
}

#[test]
fn a_sync_of_every_room_joined_names_no_room() {
    let since = Syncing::new().since(Cursor::new("s72595_4483_1934"));
    let request = room()
        .sync_joined(&since.clone().wait(Duration::from_secs(20)))
        .unwrap();
    assert_eq!(request.method, Method::Get);
    assert_eq!(request.most, Some(MOST_JOINED_BYTES));
    assert!(header(&request, "authorization").is_some());
    assert!(!format!("{request:?}").contains("hidden"));
    let none = json!({ "types": [] });
    let (filter, rest) = asked(&request);
    assert_eq!(
        filter,
        json!({
            "presence": none,
            "account_data": none,
            "room": {
                "timeline": { "types": ["m.room.message"], "limit": 20 },
                "state": none,
                "ephemeral": none,
                "account_data": none,
            },
        })
    );
    assert_eq!(rest, "timeout=20000&since=s72595_4483_1934");
    // The room's own sync asks the same of the one room.
    let one = room()
        .sync(&since.clone().wait(Duration::from_secs(20)))
        .unwrap();
    let (mut of_one, _) = asked(&one);
    assert_eq!(
        of_one["room"].as_object_mut().unwrap().remove("rooms"),
        Some(json!(["!room:m.example"]))
    );
    assert_eq!(of_one, filter);
    let long = room()
        .sync_joined(&since.clone().wait(Duration::from_secs(600)))
        .unwrap();
    assert!(
        asked(&long)
            .1
            .starts_with(&format!("timeout={MOST_SYNC_WAIT_MS}&"))
    );
}

#[test]
fn the_first_sync_of_every_room_asks_for_no_message_and_waits_for_nothing() {
    let first = room()
        .sync_joined(&Syncing::new().wait(Duration::from_secs(20)))
        .unwrap();
    let (filter, rest) = asked(&first);
    assert_eq!(filter["room"]["timeline"], json!({ "types": [] }));
    assert_eq!(filter["room"].get("rooms"), None);
    assert_eq!(rest, "timeout=0");
    assert_eq!(
        slack().sync_joined(&Syncing::new()).unwrap_err().reason(),
        Kind::Unsupported
    );
}

#[test]
fn a_sync_of_every_room_gives_each_command_with_its_room() {
    let since = Syncing::new().since(Cursor::new("s1"));
    let body = synced(&json!({
        DEPLOYS: [
            message("$1", "@ann:m.example", "!deploy staging"),
            message("$2", "@bot:m.example", "!deploy loop"),
            message("$3", "@ann:m.example", "hello"),
        ],
        "#alias:m.example": [message("$4", "@ann:m.example", "!deploy nowhere")],
        OPS: [
            message("$5", "@bob:other.example", "!deploy production"),
            message("$6", "@bot:other.example", "!deploy canary"),
        ],
    }));
    let read = inbox().read_joined(&since, &body).unwrap();
    assert_eq!(read.next().as_str(), "s2");
    assert_eq!(
        commands(&read),
        [
            (DEPLOYS, "@ann:m.example", "staging"),
            (OPS, "@bob:other.example", "production"),
            (OPS, "@bot:other.example", "canary"),
        ]
    );
    // What a first sync carries was given before anything listened.
    let first = inbox().read_joined(&Syncing::new(), &body).unwrap();
    assert!(first.interactions().is_empty());
    assert_eq!(first.next().as_str(), "s2");
    // An inbox told its user by localpart passes over each user of it.
    let local = Inbox::matrix_local("!deploy", "bot").unwrap();
    assert_eq!(
        commands(&local.read_joined(&since, &body).unwrap()),
        [
            (DEPLOYS, "@ann:m.example", "staging"),
            (OPS, "@bob:other.example", "production"),
        ]
    );
}

#[test]
fn an_answer_that_is_no_sync_s_is_unread_and_one_that_names_no_room_is_quiet() {
    let since = Syncing::new().since(Cursor::new("s1"));
    for body in [&b"[]"[..], b"{}", br#"{"next_batch":""}"#, b"not json"] {
        let error = inbox().read_joined(&since, body).unwrap_err();
        assert_eq!(
            (error.reason(), error.vendor()),
            (Kind::Unread, Some(Vendor::Matrix)),
            "{body:?}"
        );
    }
    for quiet in [
        json!({ "next_batch": "s2" }),
        json!({ "next_batch": "s2", "rooms": {} }),
        json!({ "next_batch": "s2", "rooms": { "join": [] } }),
        json!({ "next_batch": "s2", "rooms": { "join": { DEPLOYS: {} } } }),
        json!({ "next_batch": "s2", "rooms": { "join": { DEPLOYS: { "timeline": {} } } } }),
    ] {
        let read = inbox()
            .read_joined(&since, quiet.to_string().as_bytes())
            .unwrap();
        assert!(read.interactions().is_empty(), "{quiet}");
        assert_eq!(read.next().as_str(), "s2");
    }
    // An answer is read to its bound, which is past one room's.
    let mut whole = br#"{"next_batch":"s2"}"#.to_vec();
    whole.resize(MOST_JOINED_BYTES, b' ');
    assert!(whole.len() > MOST_SYNC_BYTES);
    assert!(inbox().read_joined(&since, &whole).is_ok());
    whole.push(b' ');
    assert_eq!(
        inbox().read_joined(&since, &whole).unwrap_err().reason(),
        Kind::Unread
    );
    assert_eq!(
        Inbox::slack()
            .read_joined(&Syncing::new(), br#"{"next_batch":"s2"}"#)
            .unwrap_err()
            .reason(),
        Kind::Unsupported
    );
}

#[test]
fn an_inbox_is_told_its_user_by_localpart_and_learns_the_whole_id() {
    let refused = |made: Result<Inbox, Error>| {
        let error = made.unwrap_err();
        (error.reason(), error.vendor())
    };
    let matrix = Some(Vendor::Matrix);
    let local = Inbox::matrix_local("!deploy", "bot").unwrap();
    assert_eq!(local.vendor(), Vendor::Matrix);
    let whole = "x".repeat(MOST_ID_BYTES);
    assert!(Inbox::matrix_local("!deploy", &whole).is_ok());
    for name in ["", "bot:m.example", "b t", "b\u{f6}t", &format!("{whole}x")] {
        assert_eq!(
            refused(Inbox::matrix_local("!deploy", name)),
            (Kind::BadId, matrix),
            "{name}"
        );
    }
    // A prefix that is none is said before a localpart that is none.
    assert_eq!(
        refused(Inbox::matrix_local("", "")),
        (Kind::BadCommand, matrix)
    );
    assert_eq!(
        refused(Inbox::matrix("", "bot")),
        (Kind::BadCommand, matrix)
    );
    assert_eq!(
        refused(Inbox::matrix("!deploy", "bot")),
        (Kind::BadId, matrix)
    );

    let account = |id: &str| Account::kept(Vendor::Matrix, id).unwrap();
    let own = |inbox: Inbox| match inbox.taking {
        Taking::Matrix { own, .. } => own,
        other => panic!("{other:?} is no Matrix inbox"),
    };
    assert_eq!(own(local.clone()), Own::Local("bot".to_owned()));
    let learned = local.clone().owned_by(&account("@bot:m.example")).unwrap();
    assert_eq!(own(learned.clone()), Own::Id("@bot:m.example".to_owned()));
    // The key it is held to is kept as it learns its user.
    let keyed = local.clone().keyed("homeserver").unwrap();
    let keyed = keyed.owned_by(&account("@bot:m.example")).unwrap();
    assert_eq!(keyed.key.as_deref(), Some("homeserver"));
    // Once it knows its id, the user of its localpart on another server
    // is someone else.
    let since = Syncing::new().since(Cursor::new("s1"));
    let body = synced(&json!({
        OPS: [
            message("$5", "@bot:m.example", "!deploy loop"),
            message("$6", "@bot:other.example", "!deploy canary"),
        ],
    }));
    assert_eq!(
        commands(&learned.read_joined(&since, &body).unwrap()),
        [(OPS, "@bot:other.example", "canary")]
    );
    for (other, why) in [
        ("@ann:m.example", "another user"),
        ("@bots:m.example", "a longer localpart"),
        ("bot", "no user's id"),
        ("@bot", "no server"),
    ] {
        assert_eq!(
            refused(local.clone().owned_by(&account(other))),
            (Kind::BadId, matrix),
            "{why}"
        );
    }
    let discord = Account::kept(Vendor::Discord, "@bot:m.example").unwrap();
    assert_eq!(
        refused(local.clone().owned_by(&discord)),
        (Kind::BadId, matrix)
    );
    // An inbox made with its id learns that id alone.
    assert!(inbox().owned_by(&account("@bot:m.example")).is_ok());
    assert_eq!(
        refused(inbox().owned_by(&account("@bot:other.example"))),
        (Kind::BadId, matrix)
    );
    assert_eq!(
        refused(Inbox::slack().owned_by(&account("@bot:m.example"))),
        (Kind::Unsupported, Some(Vendor::Slack))
    );
}

#[test]
fn a_sync_of_every_room_asks_for_more_messages_and_reads_more_bytes() {
    let since = Syncing::new().since(Cursor::new("s1")).messages(100);
    let request = room().sync_joined(&since).unwrap();
    assert_eq!(asked(&request).0["room"]["timeline"]["limit"], 100);
    // What lies beside the messages grows no longer with them.
    let most = (11 + 5 * 20) * 1024 * 1024;
    assert_eq!(MOST_JOINED_BYTES, (11 + 20) * 1024 * 1024);
    assert_eq!(request.most, Some(most));
    let mut whole = br#"{"next_batch":"s2"}"#.to_vec();
    whole.resize(MOST_JOINED_BYTES + 1, b' ');
    assert!(inbox().read_joined(&since, &whole).is_ok());
    whole.resize(most + 1, b' ');
    let error = inbox().read_joined(&since, &whole).unwrap_err();
    assert_eq!(error.reason(), Kind::Unread);
}

#[test]
fn a_room_whose_events_are_no_list_is_unread() {
    let since = Syncing::new().since(Cursor::new("s1"));
    let event = message("$1", "@ann:m.example", "!deploy staging");
    for garbled in crate::testing::no_lists(&event) {
        let body = json!({
            "next_batch": "s2",
            "rooms": { "join": { DEPLOYS: { "timeline": { "events": garbled } } } }
        });
        let error = inbox()
            .read_joined(&since, body.to_string().as_bytes())
            .unwrap_err();
        assert_eq!(error.reason(), Kind::Unread, "{body}");
    }
}
