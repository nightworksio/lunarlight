use serde_json::{Value as Json, json};

use super::*;
use crate::Style;
use crate::bot::Cloud;
use crate::inbox::{discord, slack as from_slack, teams as from_teams};

const COMMAND: &[u8] = b"command=%2Fdeploy&text=&channel_id=C1&user_id=U1&response_url=https%3A%2F%2Fhooks.slack.com%2Fcommands%2F1";

fn commanded() -> Vec<Interaction> {
    from_slack::read(crate::SLACK_HOOKS, COMMAND).unwrap()
}

fn service() -> &'static str {
    "https://smba.trafficmanager.net/emea/"
}

/// What Teams sends of `kind`, a message to the bot alone or a press.
fn from_bot(kind: &str) -> Vec<Interaction> {
    let body = json!({
        "type": kind, "id": "1", "channelId": "msteams", "serviceUrl": service(),
        "name": "adaptiveCard/action", "text": "deploy",
        "from": { "id": "29:m" }, "recipient": { "id": "28:b" },
        "conversation": { "id": "a:1", "conversationType": "personal" },
        "value": { "action": { "type": "Action.Execute", "verb": "go" } }
    });
    let origin = "https://smba.trafficmanager.net";
    vec![from_teams::read(origin, Some(service()), body.to_string().as_bytes()).unwrap()]
}

fn teams_inbox() -> Inbox {
    Inbox::teams("app", Cloud::Public).unwrap()
}

fn read(body: Option<String>) -> Json {
    serde_json::from_str(&body.unwrap()).unwrap()
}

fn buttons() -> [Button; 2] {
    [
        Button::action("Subscribe", "subscribe", Style::Primary).unwrap(),
        Button::link("Notes", "https://example.org/n").unwrap(),
    ]
}

#[test]
fn a_slash_command_is_answered_at_once_as_it_is_to_be_seen() {
    let said = |seen: Seen| {
        let inbox = Inbox::slack();
        read(
            inbox
                .at_once(&commanded(), "**Up** <!channel>", seen, &[])
                .unwrap(),
        )
    };
    assert_eq!(
        said(Seen::Asker),
        json!({ "response_type": "ephemeral", "text": "*Up* &lt;!channel&gt;" })
    );
    assert_eq!(said(Seen::Everyone)["response_type"], "in_channel");
}

#[test]
fn a_slash_command_s_answer_carries_its_buttons_under_its_section() {
    let inbox = Inbox::slack();
    let sent = read(
        inbox
            .at_once(&commanded(), "Up", Seen::Asker, &buttons())
            .unwrap(),
    );
    assert_eq!(sent["text"], "Up");
    assert_eq!(sent["blocks"][0]["text"]["text"], "Up");
    assert_eq!(sent["blocks"][1]["elements"][0]["action_id"], "subscribe");
    // A section of no text is none, and the buttons stand alone.
    let sent = read(
        inbox
            .at_once(&commanded(), "", Seen::Asker, &buttons())
            .unwrap(),
    );
    assert_eq!(sent["blocks"].as_array().unwrap().len(), 1);
}

#[test]
fn a_long_answer_to_a_slash_command_is_sections_of_one_message() {
    let inbox = Inbox::slack();
    let long = |sections: usize| vec!["x".repeat(MOST_SLACK_SECTION_CHARS); sections].join("\n\n");
    let whole = read(
        inbox
            .at_once(&commanded(), &long(MOST_SLACK_BLOCKS), Seen::Asker, &[])
            .unwrap(),
    );
    assert_eq!(whole["blocks"].as_array().unwrap().len(), MOST_SLACK_BLOCKS);
    for (sections, buttons, most) in [
        (MOST_SLACK_BLOCKS + 1, &[][..], MOST_SLACK_BLOCKS),
        (MOST_SLACK_BLOCKS, &buttons()[..], MOST_SLACK_BLOCKS - 1),
    ] {
        let refused = inbox
            .at_once(&commanded(), &long(sections), Seen::Asker, buttons)
            .unwrap_err();
        assert_eq!(
            (refused.reason(), refused.sizes()),
            (Kind::TooManyParts, Some((sections, most)))
        );
    }
}

#[test]
fn a_press_is_answered_with_a_card_and_its_buttons() {
    let sent = read(
        teams_inbox()
            .at_once(
                &from_bot("invoke"),
                "**Following** main",
                Seen::Asker,
                &buttons(),
            )
            .unwrap(),
    );
    assert_eq!(sent["statusCode"], 200);
    assert_eq!(sent["type"], "application/vnd.microsoft.card.adaptive");
    let card = &sent["value"];
    assert_eq!(card["type"], "AdaptiveCard");
    assert_eq!(card["body"][0]["text"], "**Following** main");
    assert_eq!(card["actions"][0]["verb"], "subscribe");
    assert_eq!(card["actions"][1]["url"], "https://example.org/n");
    let plain = read(
        teams_inbox()
            .at_once(&from_bot("invoke"), "x", Seen::Asker, &[])
            .unwrap(),
    );
    assert_eq!(plain["value"].get("actions"), None);
}

#[test]
fn a_card_is_held_to_what_the_bot_framework_takes() {
    let empty = teams("", &[]).unwrap().len();
    // Each of these is one unit of UTF-16, and two bytes of it.
    let room = MOST_TEAMS_BOT_BYTES / 2 - empty;
    assert!(teams(&"x".repeat(room), &[]).is_ok());
    let refused = teams(&"x".repeat(room + 1), &[]).unwrap_err();
    assert_eq!(
        (refused.reason(), refused.sizes()),
        (
            Kind::TooNarrow,
            Some((MOST_TEAMS_BOT_BYTES + 2, MOST_TEAMS_BOT_BYTES))
        )
    );
}

#[test]
fn what_shows_no_answer_in_its_response_has_none() {
    let pressed = json!({
        "type": "block_actions", "user": { "id": "U1" }, "channel": { "id": "C1" },
        "response_url": "https://hooks.slack.com/actions/1", "actions": [{ "action_id": "a" }]
    });
    let form = format!(
        "payload={}",
        lunarlight_encoding::percent::form(pressed.to_string().as_bytes())
    );
    let pressed = from_slack::read(crate::SLACK_HOOKS, form.as_bytes()).unwrap();
    assert!(matches!(pressed[0], Interaction::Press(_)));
    let asked = json!({
        "application_id": "1", "type": 2, "id": "1", "token": "t", "channel_id": "2",
        "user": { "id": "3" }, "data": { "name": "ping" }
    });
    let asked = discord::read("1", asked.to_string().as_bytes()).unwrap();
    for (inbox, read) in [
        (Inbox::slack(), pressed),
        (Inbox::slack(), Vec::new()),
        (teams_inbox(), from_bot("message")),
        (Inbox::discord("1").unwrap(), vec![asked]),
    ] {
        let said = inbox.at_once(&read, "x", Seen::Asker, &[]).unwrap();
        assert_eq!(said, None, "{read:?}");
    }
}

#[test]
fn an_answer_at_once_refuses_what_a_post_does() {
    let confirmed = Button::action("Go", "go", Style::Primary)
        .unwrap()
        .confirm(crate::Confirm::new("t", "x", "y", "n").unwrap())
        .unwrap();
    let again = Button::action("Go", "go", Style::Primary).unwrap();
    let press = from_bot("invoke");
    let refused = teams_inbox().at_once(&press, "x", Seen::Asker, &[confirmed]);
    assert_eq!(refused.unwrap_err().reason(), Kind::Unsupported);
    let twice = [again.clone(), again];
    let refused = Inbox::slack().at_once(&commanded(), "x", Seen::Asker, &twice);
    assert_eq!(refused.unwrap_err().reason(), Kind::BadButton);
    let long = "x".repeat(lunarlight_markdown::Limits::default().most_bytes() + 1);
    for (inbox, read) in [(Inbox::slack(), commanded()), (teams_inbox(), press)] {
        let refused = inbox.at_once(&read, &long, Seen::Asker, &[]).unwrap_err();
        assert_eq!(refused.reason(), Kind::Markdown);
    }
}
