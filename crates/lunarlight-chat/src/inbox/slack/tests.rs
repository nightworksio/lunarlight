use lunarlight_gateway::slack::Effect;
use serde_json::{Value as Json, json};

use super::*;
use crate::testing::enveloped as handed;
use crate::{SLACK_HOOKS, Vendor};

const RESPONSE: &str = "https://hooks.slack.com/actions/T1/2/abc";

/// A press of two buttons, as Slack describes one.
fn pressing() -> Json {
    json!({
        "type": "block_actions",
        "user": { "id": "U1" },
        "team": { "id": "T1" },
        "channel": { "id": "C1" },
        "container": { "type": "message", "message_ts": "1700000000.000100" },
        "response_url": RESPONSE,
        "actions": [
            { "action_id": "merge", "value": "12", "type": "button" },
            { "action_id": "snooze", "selected_option": { "value": "week" } },
        ],
    })
}

/// The fields of a slash command, as an envelope carries them.
fn commanding() -> Json {
    json!({
        "command": "/deploy",
        "text": " staging ",
        "channel_id": "C1",
        "user_id": "U1",
        "team_id": "T1",
        "is_enterprise_install": false,
        "response_url": RESPONSE,
    })
}

/// What Slack's inbox reads of the envelope of `kind` that carries
/// `payload`.
fn read_of(kind: &str, payload: &Json) -> Result<Vec<Interaction>, Error> {
    read_by(&Inbox::slack(), kind, &payload.to_string())
}

/// What `inbox` reads of the envelope of `kind` that carries `payload`.
fn read_by(inbox: &Inbox, kind: &str, payload: &str) -> Result<Vec<Interaction>, Error> {
    let effects = handed(kind, payload);
    let [Effect::Envelope(envelope)] = effects.as_slice() else {
        unreachable!("{effects:?}")
    };
    inbox.read_envelope(envelope)
}

/// The presses of `read`, each its action, its value and its message.
fn presses(read: &[Interaction]) -> Vec<(&str, Option<&str>, Option<&str>)> {
    read.iter()
        .filter_map(|read| match read {
            Interaction::Press(press) => Some((press.action(), press.value(), press.message())),
            _ => None,
        })
        .collect()
}

#[test]
fn each_action_of_a_press_is_read_in_its_order() {
    let message = Some("1700000000.000100");
    let expected = [
        ("merge", Some("12"), message),
        ("snooze", Some("week"), message),
    ];
    let read = pressed(SLACK_HOOKS, &pressing().to_string()).unwrap();
    assert_eq!(read.len(), 2);
    assert_eq!(presses(&read), expected);
    for read in &read {
        let Interaction::Press(press) = read else {
            unreachable!("{read:?}")
        };
        assert_eq!((press.place(), press.user()), ("C1", "U1"));
        assert_eq!(press.workspace(), Some("T1"));
        assert!(matches!(&press.reply().to, To::Slack { url } if url.expose() == RESPONSE));
    }
    let carried = read_of("interactive", &pressing()).unwrap();
    assert_eq!(presses(&carried), expected);
}

#[test]
fn a_press_with_no_action_or_one_that_names_no_id_is_not_read() {
    for actions in [
        json!([]),
        json!([{ "action_id": "merge" }, { "value": "12" }]),
        json!([{ "action_id": "" }]),
        Json::Null,
    ] {
        let mut press = pressing();
        press["actions"] = actions;
        assert!(
            pressed(SLACK_HOOKS, &press.to_string()).is_none(),
            "{press}"
        );
        let error = read_of("interactive", &press).unwrap_err();
        assert_eq!(
            (error.reason(), error.vendor()),
            (Kind::Unread, Some(Vendor::Slack))
        );
    }
}

#[test]
fn a_slash_command_an_envelope_carries_is_read_as_one_posted_is() {
    let read = read_of("slash_commands", &commanding()).unwrap();
    let [Interaction::Command(command)] = read.as_slice() else {
        unreachable!("{read:?}")
    };
    assert_eq!(
        (command.name(), command.text()),
        (Some("/deploy"), "staging")
    );
    assert_eq!((command.place(), command.user()), ("C1", "U1"));
    assert_eq!(command.workspace(), Some("T1"));
    assert_eq!(command.reply().vendor(), Vendor::Slack);
    for missing in ["command", "channel_id", "user_id", "response_url"] {
        let mut asked = commanding();
        asked[missing] = Json::Null;
        let error = read_of("slash_commands", &asked).unwrap_err();
        assert_eq!(error.reason(), Kind::Unread, "{missing}");
    }
    let mut elsewhere = commanding();
    elsewhere["response_url"] = json!("https://evil.example/commands/1");
    assert!(read_of("slash_commands", &elsewhere).is_err());
    let unread = read_by(&Inbox::slack(), "slash_commands", "[]").unwrap_err();
    assert_eq!(unread.reason(), Kind::Unread);
    // An inbox answered at a proxy reads what is answered there.
    let proxied = Inbox::slack().at("https://hooks.proxy.example").unwrap();
    elsewhere["response_url"] = json!("https://hooks.proxy.example/commands/1");
    let read = read_by(&proxied, "slash_commands", &elsewhere.to_string());
    assert_eq!(read.unwrap().len(), 1);
}

#[test]
fn an_envelope_that_carries_no_command_or_press_asks_something_else() {
    let dialog = json!({ "type": "view_submission" });
    for (kind, payload) in [
        ("events_api", &commanding()),
        ("events_api", &pressing()),
        ("interactive", &dialog),
    ] {
        let read = read_of(kind, payload).unwrap();
        assert!(
            matches!(read.as_slice(), [Interaction::Other]),
            "{kind}: {read:?}"
        );
    }
}

#[test]
fn only_slack_s_inbox_reads_an_envelope() {
    for inbox in [
        Inbox::discord("1566100000000000001").unwrap(),
        Inbox::matrix("!deploy", "@bot:example.org").unwrap(),
    ] {
        let error = read_by(&inbox, "interactive", &pressing().to_string()).unwrap_err();
        assert_eq!(
            (error.reason(), error.vendor()),
            (Kind::Unsupported, Some(inbox.vendor()))
        );
    }
}
