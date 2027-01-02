//! A Teams activity read as a command or a press, and what is no such
//! activity.

use serde_json::{Value as Json, json};

use super::{SERVICE, activity, command, press, public};
use crate::inbox::{Interaction, teams};

#[test]
fn a_teams_message_to_the_bot_is_a_command() {
    let origin = &public();
    let read = |body: &Json| teams::read(origin, Some(SERVICE), body.to_string().as_bytes());
    let asked = command(Some(read(&activity()).unwrap()));
    assert_eq!((asked.name(), asked.text()), (None, "latest lunar"));
    assert_eq!(asked.user(), "29:member");
    assert_eq!(asked.place(), "19:abc@thread.tacv2;messageid=1699999999999");
    assert_eq!(
        asked.reply().service(),
        Some("https://smba.trafficmanager.net/emea")
    );
    let mut unnamed = activity();
    unnamed["entities"] = json!([]);
    assert!(matches!(read(&unnamed), Ok(Interaction::Other)));
    unnamed["conversation"]["conversationType"] = json!("personal");
    unnamed["text"] = json!("latest lunar");
    assert_eq!(
        command(Some(read(&unnamed).unwrap())).text(),
        "latest lunar"
    );
    for mention in ["<at>Somebody</at>", ""] {
        let mut stray = activity();
        stray["entities"][0]["text"] = json!(mention);
        assert!(
            matches!(read(&stray), Ok(Interaction::Other)),
            "a mention of the bot its text does not hold: {mention:?}"
        );
    }
    let mut twice = activity();
    let once = twice["entities"][0].clone();
    twice["entities"] = json!([once, once]);
    assert_eq!(command(Some(read(&twice).unwrap())).text(), "latest lunar");
    // Past the most mentions told, one more is not looked for.
    let mut crowded = activity();
    let others = (0..16).map(|n| {
        json!({ "type": "mention", "text": format!("<at>Bot {n}</at>"), "mentioned": { "id": "28:bot" } })
    });
    let mention = crowded["entities"][0].clone();
    crowded["entities"] = Json::Array(others.chain([mention]).collect());
    assert!(matches!(read(&crowded), Ok(Interaction::Other)));
    let mut own = activity();
    own["from"] = json!({ "id": "28:bot" });
    assert!(matches!(read(&own), Ok(Interaction::Other)));
    let mut typing = activity();
    typing["type"] = json!("typing");
    assert!(matches!(read(&typing), Ok(Interaction::Other)));
}

#[test]
fn a_press_of_a_teams_card_s_button_is_a_press() {
    let origin = &public();
    let mut body = activity();
    body["type"] = json!("invoke");
    body["name"] = json!("adaptiveCard/action");
    body["replyToId"] = json!("1700000000000");
    body["value"] = json!({
        "action": { "type": "Action.Execute", "verb": "subscribe", "data": { "project": "lunar" } },
        "trigger": "manual"
    });
    let pressed = press(Some(
        teams::read(origin, Some(SERVICE), body.to_string().as_bytes()).unwrap(),
    ));
    assert_eq!(pressed.action(), "subscribe");
    assert_eq!(pressed.value(), Some(r#"{"project":"lunar"}"#));
    assert_eq!(pressed.message(), Some("1700000000000"));
    let mut other = body.clone();
    other["name"] = json!("composeExtension/submitAction");
    assert!(
        matches!(
            teams::read(origin, Some(SERVICE), other.to_string().as_bytes()),
            Ok(Interaction::Other)
        ),
        "an invoke of another name"
    );
    body["value"]["trigger"] = json!("automatic");
    assert!(matches!(
        teams::read(origin, Some(SERVICE), body.to_string().as_bytes()),
        Ok(Interaction::Other)
    ));
    body["value"] = json!({ "action": { "type": "Action.Execute" }, "trigger": "manual" });
    assert!(
        matches!(
            teams::read(origin, Some(SERVICE), body.to_string().as_bytes()),
            Ok(Interaction::Other)
        ),
        "an action with no verb is no press"
    );
}
