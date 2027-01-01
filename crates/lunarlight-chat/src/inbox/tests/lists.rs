//! A list a service writes in what it sends in, written as no list: never
//! read as an empty one.

use serde_json::{Value as Json, json};

use super::{APPLICATION, SERVICE, activity, bot, command, form, public, slack_one};
use crate::inbox::{CommandRules, Interaction, discord, matrix, teams};
use crate::testing::no_lists;

#[test]
fn a_discord_interaction_whose_options_or_values_are_no_list_is_not_read() {
    let read = |body: &Json| discord::read(APPLICATION, body.to_string().as_bytes());
    let given = json!({
        "application_id": APPLICATION,
        "type": 2,
        "id": "1566200000000000101",
        "token": "a-token",
        "channel_id": "1566184281406177531",
        "user": { "id": "80351110224678912" },
        "data": { "name": "release", "options": [{ "name": "latest", "type": 1, "options": [] }] }
    });
    assert_eq!(command(read(&given)).name(), Some("release latest"));
    let option = json!({ "name": "latest", "type": 1 });
    for garbled in no_lists(&option) {
        let mut top = given.clone();
        top["data"]["options"] = garbled.clone();
        assert!(read(&top).is_none(), "{top}");
        let mut deeper = given.clone();
        deeper["data"]["options"][0]["options"] = garbled;
        assert!(read(&deeper).is_none(), "{deeper}");
    }
    let mut pressed = given;
    pressed["type"] = json!(3);
    pressed["data"] = json!({ "custom_id": "pick", "values": ["two"] });
    assert!(read(&pressed).is_some());
    for garbled in no_lists(&json!("two")) {
        pressed["data"]["values"] = garbled;
        assert!(read(&pressed).is_none(), "{pressed}");
    }
}

#[test]
fn a_slack_press_whose_actions_are_no_list_is_not_read() {
    let payload = |actions: Json| {
        let payload = json!({
            "type": "block_actions",
            "user": { "id": "U1" },
            "channel": { "id": "C1" },
            "response_url": "https://hooks.slack.com/actions/T1/2/abc",
            "actions": actions,
        });
        form(&[("payload", payload.to_string().as_str())])
    };
    let action = json!({ "action_id": "subscribe", "value": "lunar" });
    assert!(slack_one(&payload(json!([action]))).is_some());
    for garbled in no_lists(&action) {
        assert!(slack_one(&payload(garbled.clone())).is_none(), "{garbled}");
    }
}

#[test]
fn a_matrix_transaction_whose_events_are_no_list_is_not_read() {
    let event = json!({
        "type": "m.room.message", "room_id": "!room:example.org", "event_id": "$1",
        "sender": "@ann:example.org", "content": { "msgtype": "m.text", "body": "!deploy staging" }
    });
    let read = |events: &Json| {
        let body = json!({ "events": events }).to_string();
        matrix::read("!deploy", &bot(), CommandRules::new(), body.as_bytes())
    };
    assert_eq!(read(&json!([event])).map(|read| read.len()), Some(1));
    for garbled in no_lists(&event) {
        assert!(read(&garbled).is_none(), "{garbled}");
    }
}

#[test]
fn a_teams_message_whose_entities_are_no_list_is_no_command() {
    let origin = &public();
    let read = |body: &Json| teams::read(origin, Some(SERVICE), body.to_string().as_bytes());
    let mut personal = activity();
    personal["conversation"]["conversationType"] = json!("personal");
    // A message Teams writes with no entities mentions nobody, and in a
    // conversation with the bot alone is spoken to it whole.
    let mut unmentioned = personal.clone();
    unmentioned.as_object_mut().unwrap().remove("entities");
    assert_eq!(
        command(Some(read(&unmentioned).unwrap())).text(),
        "<at>Release bot</at> latest lunar"
    );
    let mention = personal["entities"][0].clone();
    for garbled in no_lists(&mention) {
        let mut unlisted = personal.clone();
        unlisted["entities"] = garbled;
        assert!(
            matches!(read(&unlisted), Ok(Interaction::Other)),
            "{unlisted}"
        );
    }
}
