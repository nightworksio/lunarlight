//! The body a delivery is refused with at once, where its service takes
//! one.

use serde_json::json;

use super::{SERVICE, activity, public};
use crate::inbox::{Cloud, Inbox, Interaction, teams};

#[test]
fn a_press_of_a_teams_card_s_button_alone_is_refused_at_once() {
    let mut body = activity();
    body["type"] = json!("invoke");
    body["name"] = json!("adaptiveCard/action");
    body["value"] = json!({ "action": { "type": "Action.Execute", "verb": "go" } });
    let pressed = teams::read(&public(), Some(SERVICE), body.to_string().as_bytes()).unwrap();
    let asked = teams::read(&public(), Some(SERVICE), activity().to_string().as_bytes()).unwrap();
    let inbox = Inbox::teams("b07f", Cloud::Public).unwrap();
    assert_eq!(
        inbox
            .refusal(&[pressed], "BadRequest", "No longer \"offered\"")
            .as_deref(),
        Some(
            r#"{"statusCode":400,"type":"application/vnd.microsoft.error","value":{"code":"BadRequest","message":"No longer \"offered\""}}"#
        )
    );
    assert_eq!(inbox.refusal(&[asked], "BadRequest", "No"), None);
    assert_eq!(inbox.refusal(&[], "BadRequest", "No"), None);
    assert_eq!(
        Inbox::slack().refusal(&[Interaction::Ping], "BadRequest", "No"),
        None
    );
}
