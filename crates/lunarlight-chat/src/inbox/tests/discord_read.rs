//! Discord's interactions, as they are read.

use super::*;

#[test]
fn a_discord_interaction_is_read_with_its_subcommands_and_options() {
    let read = |body: &Json| discord::read(APPLICATION, body.to_string().as_bytes());
    assert!(matches!(
        read(&json!({ "type": 1 })),
        Some(Interaction::Ping)
    ));
    let mut body = json!({
        "application_id": APPLICATION,
        "type": 2,
        "id": "1566200000000000101",
        "token": "aW50ZXJhY3Rpb24.dG9rZW4",
        "channel_id": "1566184281406177531",
        "member": { "user": { "id": "80351110224678912" } },
        "data": {
            "name": "release",
            "options": [{
                "name": "latest", "type": 1,
                "options": [
                    { "name": "project", "type": 3, "value": "lunar" },
                    { "name": "share", "type": 5, "value": true },
                    { "name": "count", "type": 4, "value": 3 },
                    { "name": "none", "type": 3, "value": null }
                ]
            }]
        }
    });
    let asked = command(read(&body));
    assert_eq!(asked.name(), Some("release latest"));
    assert_eq!(asked.option("project"), Some("lunar"));
    assert_eq!(asked.option("share"), Some("true"));
    assert_eq!(asked.option("count"), Some("3"));
    assert_eq!(
        asked.option("none"),
        None,
        "a value that is no scalar is none"
    );
    assert_eq!(asked.user(), "80351110224678912");
    assert!(!format!("{asked:?}").contains("dG9rZW4"));
    body["data"] = json!({
        "name": "release",
        "options": [{ "name": "admin", "type": 2, "options": [{ "name": "pin", "type": 1, "options": [] }] }]
    });
    assert_eq!(command(read(&body)).name(), Some("release admin pin"));
    body["data"]["options"][0]["options"][0]["options"] =
        json!([{ "name": "deeper", "type": 1, "options": [] }]);
    assert_eq!(
        command(read(&body)).name(),
        Some("release admin pin"),
        "a group and a subcommand are as deep as a command goes"
    );
    body["member"] = Json::Null;
    body["user"] = json!({ "id": "80351110224678913" });
    assert_eq!(command(read(&body)).user(), "80351110224678913");
    body["type"] = json!(3);
    body["data"] = json!({ "custom_id": "subscribe:lunar", "component_type": 2 });
    body["message"] = json!({ "id": "1566200000000000021" });
    let pressed = press(read(&body));
    assert_eq!(pressed.action(), "subscribe:lunar");
    assert_eq!(pressed.value(), None);
    assert_eq!(pressed.message(), Some("1566200000000000021"));
    body["data"] = json!({ "custom_id": "pick", "values": ["two", "three"] });
    assert_eq!(press(read(&body)).value(), Some("two"));
    body["type"] = json!(5);
    assert!(matches!(read(&body), Some(Interaction::Other)));
    body["type"] = json!(4);
    assert!(
        read(&body).is_none(),
        "typing into a command it names none of"
    );
    body["type"] = json!(2);
    body["application_id"] = json!("1566100000000000002");
    assert!(matches!(read(&body), Some(Interaction::Other)));
    body["application_id"] = json!(APPLICATION);
    body["data"] = json!({ "name": "release" });
    assert_eq!(command(read(&body)).name(), Some("release"));
    for missing in ["token", "channel_id", "user", "data"] {
        let mut without = body.clone();
        without.as_object_mut().unwrap().remove(missing);
        assert!(read(&without).is_none(), "{missing}");
    }
    assert!(discord::read(APPLICATION, b"[]").is_none());
    assert!(
        read(&json!({ "type": "1" })).is_none(),
        "a kind that is no number"
    );
}
