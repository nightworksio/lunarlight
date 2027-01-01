use serde_json::json;

use super::super::tests::matrix_verified;
use super::*;
use crate::history::Cursor;
use crate::inbox::{Interaction, Syncing, Vouched};
use crate::testing::matrix_text;

const BOT: &str = "@bot:m.example";
const ROOM: &str = "!room:m.example";

/// A transaction of the messages `said`.
fn transaction(said: &[&str]) -> String {
    let events: Vec<_> = said
        .iter()
        .map(|body| {
            let mut event = matrix_text("$1:m.example", "@ann:m.example", body);
            event["room_id"] = json!(ROOM);
            event
        })
        .collect();
    json!({ "events": events }).to_string()
}

/// The text of each command `read` holds.
fn texts(read: &[Interaction]) -> Vec<&str> {
    read.iter()
        .map(|one| match one {
            Interaction::Command(command) => {
                assert_eq!(command.name(), Some("!go"));
                command.text()
            }
            other => panic!("{other:?} is no command"),
        })
        .collect()
}

#[test]
fn a_command_has_a_blank_before_its_prefix_where_its_rules_say_so() {
    let body = transaction(&[
        "!go a",
        " !go b",
        "\n\t!go c",
        "\u{a0}!go",
        "  ! go d",
        "x !go e",
        " !goes f",
        "!go\u{a0}g",
        "!go\r\n\th",
        "\u{3000}\r\n!go\u{2003}i",
        "\u{200b}!go j",
    ]);
    let synced = json!({ "next_batch": "s2", "rooms": { "join": { ROOM: { "timeline": {
        "events": serde_json::from_str::<serde_json::Value>(&body).unwrap()["events"]
    } } } } })
    .to_string();
    let since = Syncing::new().since(Cursor::new("s1"));
    let strict = CommandRules::new();
    for (rules, expected) in [
        (strict, vec!["a", "g", "h"]),
        (
            strict.after_blanks(),
            vec!["a", "b", "c", "", "g", "h", "i"],
        ),
    ] {
        let inbox = Inbox::matrix_with("!go", BOT, rules).unwrap();
        let verified = matrix_verified(&body);
        let read = inbox
            .read(Vouched::Delivery(&verified), body.as_bytes())
            .unwrap();
        assert_eq!(texts(&read), expected);
        let read = inbox.read_sync(ROOM, &since, synced.as_bytes()).unwrap();
        assert_eq!(texts(read.interactions()), expected);
        let local = Inbox::matrix_local_with("!go", "bot", rules).unwrap();
        let read = local.read_joined(&since, synced.as_bytes()).unwrap();
        assert_eq!(texts(read.interactions()), expected);
    }
}

#[test]
fn a_prefix_is_as_long_as_its_rules_say() {
    let long = "!".repeat(MOST_PREFIX_BYTES + 1);
    let refused = |made: Result<Inbox, Error>| made.unwrap_err().reason();
    assert_eq!(refused(Inbox::matrix(&long, BOT)), Kind::BadCommand);
    assert_eq!(refused(Inbox::matrix_local(&long, "bot")), Kind::BadCommand);
    let wide = CommandRules::new().prefix_bytes(long.len());
    assert!(Inbox::matrix_with(&long, BOT, wide).is_ok());
    assert!(Inbox::matrix_local_with(&long, "bot", wide).is_ok());
    let longer = format!("{long}!");
    assert_eq!(
        refused(Inbox::matrix_with(&longer, BOT, wide)),
        Kind::BadCommand
    );
    let narrow = CommandRules::new().prefix_bytes(2);
    assert_eq!(
        refused(Inbox::matrix_with("!go", BOT, narrow)),
        Kind::BadCommand
    );
    assert_eq!(
        refused(Inbox::matrix_with("!go", "bot", CommandRules::new())),
        Kind::BadId
    );
}

#[test]
fn a_prefix_holds_any_text_without_white_space_counted_in_bytes() {
    let prefix = "\u{1f680}\u{e9}:/?";
    let bytes = 9;
    assert_eq!(prefix.len(), bytes);
    let made = |prefix: &str, rules: CommandRules| {
        Inbox::matrix_with(prefix, BOT, rules).map_err(|error| error.reason())
    };
    let rules = CommandRules::new();
    assert!(made(prefix, rules).is_ok());
    assert!(made(prefix, rules.prefix_bytes(bytes)).is_ok());
    let short = made(prefix, rules.prefix_bytes(bytes - 1));
    assert_eq!(short.unwrap_err(), Kind::BadCommand);
    for blank in ["! go", "!\u{a0}go", "!go\u{2003}", "\n!go"] {
        let refused = made(blank, rules.after_blanks()).unwrap_err();
        assert_eq!(refused, Kind::BadCommand, "{blank:?}");
    }
    let body = transaction(&[&format!("{prefix} a")]);
    let verified = matrix_verified(&body);
    let inbox = made(prefix, rules).unwrap();
    let read = inbox
        .read(Vouched::Delivery(&verified), body.as_bytes())
        .unwrap();
    let [Interaction::Command(command)] = &read[..] else {
        panic!("{read:?}")
    };
    assert_eq!((command.name(), command.text()), (Some(prefix), "a"));
}

#[test]
fn a_transaction_is_read_to_the_bytes_its_rules_say() {
    let body = transaction(&["!go a"]);
    let verified = matrix_verified(&body);
    let read = |most: usize| {
        let rules = CommandRules::new().transaction_bytes(most);
        let inbox = Inbox::matrix_with("!go", BOT, rules).unwrap();
        assert_eq!(inbox.most_bytes(), most);
        inbox
            .read(Vouched::Delivery(&verified), body.as_bytes())
            .map(|read| read.len())
            .map_err(|error| error.reason())
    };
    assert_eq!(read(body.len()), Ok(1));
    assert_eq!(read(body.len() - 1), Err(Kind::Unread));
    assert_eq!(CommandRules::default(), CommandRules::new());
    assert_eq!(
        Inbox::matrix("!go", BOT).unwrap().most_bytes(),
        MOST_TRANSACTION_BYTES
    );
}
