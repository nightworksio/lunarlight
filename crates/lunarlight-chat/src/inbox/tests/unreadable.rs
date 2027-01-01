//! An event of a room that cannot be read by itself, which any member of it
//! may send: passed over where it stands, and the others read.

use super::{bot, matrix_verified};
use crate::history::Cursor;
use crate::inbox::{CommandRules, Inbox, Interaction, Seen, Syncing, Vouched, matrix};
use crate::testing::{UNREADABLE, matrix_text, nested};

const ROOM: &str = "!room:example.org";

/// What stands for `read`: the text of each command, and nothing for an
/// event that cannot be read.
fn said(read: &[Interaction]) -> Vec<Option<&str>> {
    read.iter()
        .map(|read| match read {
            Interaction::Command(command) => Some(command.text()),
            Interaction::Unreadable => None,
            other => panic!("{other:?} is neither"),
        })
        .collect()
}

/// The command `text` as an event of [`ROOM`], as it is written.
fn given(id: &str, text: &str) -> String {
    let mut event = matrix_text(id, "@ann:example.org", &format!("!deploy {text}"));
    event["room_id"] = ROOM.into();
    event.to_string()
}

fn transaction(events: &[&str]) -> String {
    format!(r#"{{"events":[{}]}}"#, events.join(","))
}

/// A sync's answer, [`ROOM`]'s timeline `events` after another room's, and
/// what a stranger sent the bot's device and invited it with beside them.
fn synced(events: &[&str]) -> String {
    let deep = nested(5_000);
    format!(
        r#"{{"next_batch":"s2","to_device":{{"events":[{deep}]}},"rooms":{{"invite":{{"!a:b":{deep}}},"join":{{"!other:example.org":{{"timeline":{{"events":[{deep}]}}}},"{ROOM}":{{"state":{deep},"timeline":{{"events":[{}]}}}}}}}}}}"#,
        events.join(",")
    )
}

/// `unread` first, in the middle and last of two commands, with what each
/// is read as.
fn places(unread: &str) -> [(Vec<String>, Vec<Option<&'static str>>); 3] {
    let (one, two) = (given("$1", "one"), given("$2", "two"));
    let unread = unread.to_owned();
    [
        (
            vec![unread.clone(), one.clone(), two.clone()],
            vec![None, Some("one"), Some("two")],
        ),
        (
            vec![one.clone(), unread.clone(), two.clone()],
            vec![Some("one"), None, Some("two")],
        ),
        (vec![one, two, unread], vec![Some("one"), Some("two"), None]),
    ]
}

/// Every event that cannot be read, one that nests 5,000 deep among them.
fn unreadable() -> Vec<String> {
    let deep = nested(5_000);
    UNREADABLE
        .into_iter()
        .map(ToOwned::to_owned)
        .chain([deep])
        .collect()
}

#[test]
fn an_event_that_cannot_be_read_costs_no_other_of_a_transaction() {
    let inbox = Inbox::matrix("!deploy", "@bot:example.org").unwrap();
    for unread in unreadable() {
        for (events, expected) in places(&unread) {
            let events: Vec<&str> = events.iter().map(String::as_str).collect();
            let body = transaction(&events);
            let verified = matrix_verified(&body);
            let read = inbox
                .read(Vouched::Delivery(&verified), body.as_bytes())
                .unwrap();
            assert_eq!(said(&read), expected);
            // It is answered as taken, so the homeserver sends the next.
            let answer = inbox.acknowledgement(&read, Seen::Asker, "");
            assert_eq!(answer.as_deref(), Some("{}"));
        }
    }
    let shown = format!("{:?}", Interaction::Unreadable);
    assert_eq!(shown, "Unreadable");
}

#[test]
fn an_event_that_cannot_be_read_stops_no_sync() {
    let inbox = Inbox::matrix("!deploy", "@bot:example.org").unwrap();
    let since = Syncing::new().since(Cursor::new("s1"));
    for unread in unreadable() {
        for (events, expected) in places(&unread) {
            let events: Vec<&str> = events.iter().map(String::as_str).collect();
            let body = synced(&events);
            let read = inbox.read_sync(ROOM, &since, body.as_bytes()).unwrap();
            assert_eq!(said(read.interactions()), expected);
            assert_eq!(read.next().as_str(), "s2");
            // The other room's own stands before them.
            let read = inbox.read_joined(&since, body.as_bytes()).unwrap();
            assert_eq!(said(read.interactions()).split_first().unwrap().0, &None);
            assert_eq!(said(read.interactions())[1..], expected);
            assert_eq!(read.next().as_str(), "s2");
            // The first sync reads no event, and so none it cannot.
            let first = inbox.read_sync(ROOM, &Syncing::new(), body.as_bytes());
            assert!(first.unwrap().interactions().is_empty());
            let first = inbox.read_joined(&Syncing::new(), body.as_bytes());
            assert!(first.unwrap().interactions().is_empty());
        }
    }
}

#[test]
fn an_event_is_read_as_deep_as_a_delivery_is() {
    let command = |deep: usize| {
        let mut event = given("$1", "one");
        event.truncate(event.len() - 1);
        let nested = format!("{}{}", "[".repeat(deep), "]".repeat(deep));
        transaction(&[&format!(r#"{event},"unsigned":{nested}}}"#)])
    };
    let read = |body: String| {
        matrix::read("!deploy", &bot(), CommandRules::new(), body.as_bytes()).unwrap()
    };
    // The transaction, its list and the event are three of the sixty-four.
    assert_eq!(said(&read(command(61))), [Some("one")]);
    assert_eq!(said(&read(command(62))), [None]);
}

#[test]
fn what_is_around_the_events_is_read_as_strictly_as_any_delivery() {
    let command = given("$1", "one");
    let since = Syncing::new().since(Cursor::new("s1"));
    let inbox = Inbox::matrix("!deploy", "@bot:example.org").unwrap();
    for body in [
        format!(r#"{{"events":[{command}],"events":[]}}"#),
        format!(r#"{{"events":[{command}],"a":1,"a":2}}"#),
        format!(r#"{{"events":[{command}]"#),
        format!(r#"{{"events":[{command},]}}"#),
        format!(r#"[{{"events":[{command}]}}]"#),
    ] {
        assert!(
            matrix::read("!deploy", &bot(), CommandRules::new(), body.as_bytes()).is_none(),
            "{body}"
        );
    }
    let twice = synced(&[&command]).replace("!other:example.org", ROOM);
    assert!(inbox.read_sync(ROOM, &since, twice.as_bytes()).is_err());
    assert!(inbox.read_joined(&since, twice.as_bytes()).is_err());
}

#[test]
fn a_transaction_is_bounded_whole_whatever_is_passed_over_in_it() {
    let read = |bytes: usize| {
        let mut body = transaction(&[&given("$1", "one")]).into_bytes();
        body.resize(bytes, b' ');
        matrix::read("!deploy", &bot(), CommandRules::new(), &body)
    };
    assert!(read(crate::MOST_TRANSACTION_BYTES).is_some());
    assert!(read(crate::MOST_TRANSACTION_BYTES + 1).is_none());
}

#[test]
fn a_hundred_events_at_their_longest_are_one_transaction_and_one_sync() {
    let inbox = Inbox::matrix("!deploy", "@bot:example.org").unwrap();
    // As dense as an event may be written, and after them a command.
    let long = |bytes: usize| {
        let (open, close) = (r#"{"type":"m.room.message","content":{"x":["#, "0]}}");
        let held = bytes - open.len() - close.len();
        format!("{open}{}{close}", "0,".repeat(held / 2))
    };
    let (long, given) = (long(65_536), given("$1", "one"));
    assert!(long.len() > 65_000);
    let events: Vec<&str> = std::iter::repeat_n(long.as_str(), 99)
        .chain([given.as_str()])
        .collect();
    let body = transaction(&events);
    assert!(body.len() > crate::MOST_DELIVERY_BYTES);
    let verified = matrix_verified(&body);
    let read = inbox
        .read(Vouched::Delivery(&verified), body.as_bytes())
        .unwrap();
    assert_eq!(said(&read), [Some("one")]);
    // A hundred messages a stranger sent the bot's device, beside the one
    // command of a room.
    let sent = events.join(",");
    let body = format!(
        r#"{{"next_batch":"s2","to_device":{{"events":[{sent}]}},"rooms":{{"join":{{"{ROOM}":{{"timeline":{{"events":[{given}]}}}}}}}}}}"#
    );
    let since = Syncing::new().since(Cursor::new("s1"));
    for read in [
        inbox.read_sync(ROOM, &since, body.as_bytes()),
        inbox.read_joined(&since, body.as_bytes()),
    ] {
        assert_eq!(said(read.unwrap().interactions()), [Some("one")]);
    }
}

#[test]
fn a_homeserver_s_delivery_is_read_further_than_any_other() {
    let matrix = Inbox::matrix("!deploy", "@bot:example.org").unwrap();
    assert_eq!(matrix.most_bytes(), 16 * 1024 * 1024);
    let teams = Inbox::teams("app", crate::Cloud::Public).unwrap();
    let discord = Inbox::discord("1566184281406177531").unwrap();
    for other in [Inbox::slack(), discord, teams] {
        assert_eq!(other.most_bytes(), 1024 * 1024);
    }
}
