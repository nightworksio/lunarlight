use lunarlight_gateway::discord::Effect;
use lunarlight_http::Method;
use lunarlight_secret::Secret;
use lunarlight_testkit::exchange::header;
use serde_json::{Value as Json, json};

use super::*;
use crate::inbox::{Interaction, discord};

const APPLICATION: &str = "1566100000000000001";

/// A Discord member typing a project's name into `/release latest`.
fn typing() -> Json {
    json!({
        "application_id": APPLICATION,
        "type": 4,
        "id": "1566200000000000103",
        "token": "aW50ZXJhY3Rpb24.dG9rZW4",
        "channel_id": "1566184281406177531",
        "member": { "user": { "id": "80351110224678912" }, "roles": [] },
        "guild_id": "1566100000000000077",
        "data": {
            "name": "release",
            "options": [{
                "name": "latest", "type": 1,
                "options": [
                    { "name": "share", "type": 5, "value": true },
                    { "name": "project", "type": 3, "value": "lu", "focused": true }
                ]
            }]
        }
    })
}

fn completing(body: &Json) -> Option<Interaction> {
    discord::read(APPLICATION, body.to_string().as_bytes())
}

fn secret(text: &str) -> Secret<String> {
    Secret::new(text.to_owned())
}

#[test]
fn a_member_typing_into_an_option_is_read_with_what_was_typed() {
    let Some(Interaction::Completing(typed)) = completing(&typing()) else {
        panic!("typing is read as completing");
    };
    assert_eq!(typed.name(), "release latest");
    assert_eq!((typed.focused(), typed.typed()), ("project", "lu"));
    assert_eq!(typed.place(), "1566184281406177531");
    assert_eq!(typed.user(), "80351110224678912");
    assert_eq!(typed.reply().vendor(), Vendor::Discord);
    assert!(!format!("{typed:?}").contains("dG9rZW4"));
    let mut number = typing();
    number["data"]["options"][0]["options"][1] =
        json!({ "name": "count", "type": 4, "value": 12, "focused": true });
    let Some(Interaction::Completing(typed)) = completing(&number) else {
        panic!("a number typed is read");
    };
    assert_eq!((typed.focused(), typed.typed()), ("count", "12"));
    let mut unfocused = typing();
    unfocused["data"]["options"][0]["options"][1]["focused"] = json!(false);
    assert!(
        matches!(completing(&unfocused), Some(Interaction::Other)),
        "typing into no option is passed over"
    );
    let inbox = Inbox::discord(APPLICATION).unwrap();
    let read = [completing(&typing()).unwrap()];
    assert_eq!(
        inbox.acknowledgement(&read, Seen::Asker, ""),
        None,
        "typing is answered with its choices alone"
    );
}

#[test]
fn typing_in_a_thread_names_its_channel_its_server_and_the_member_s_roles() {
    let plain = typed(&typing());
    assert_eq!(plain.workspace(), Some("1566100000000000077"));
    assert_eq!(plain.parent(), None);
    assert_eq!(plain.roles(), Some(&[][..]));
    let mut body = typing();
    body["channel"] =
        json!({ "id": "1566184281406177531", "type": 11, "parent_id": "1566184281406177000" });
    body["member"]["roles"] = json!(["1566100000000000088"]);
    let threaded = typed(&body);
    assert_eq!(threaded.parent(), Some("1566184281406177000"));
    assert_eq!(
        threaded.roles(),
        Some(&["1566100000000000088".to_owned()][..])
    );
    let mut direct = typing();
    direct.as_object_mut().unwrap().remove("guild_id");
    let direct = typed(&direct);
    assert_eq!((direct.workspace(), direct.roles()), (None, None));
}

/// The member's typing `body` says.
fn typed(body: &Json) -> Completing {
    match completing(body) {
        Some(Interaction::Completing(typed)) => typed,
        other => panic!("typing is read as completing: {other:?}"),
    }
}

#[test]
fn choices_are_offered_as_discord_shows_them() {
    let inbox = Inbox::discord(APPLICATION).unwrap();
    let typing = typed(&typing());
    assert_eq!(
        inbox
            .completed(
                &typing,
                &[("lunar", "lunar"), ("Lunar Light", "lunarlight")]
            )
            .unwrap(),
        r#"{"type":8,"data":{"choices":[{"name":"lunar","value":"lunar"},{"name":"Lunar Light","value":"lunarlight"}]}}"#
    );
    assert_eq!(
        inbox.completed(&typing, &[]).unwrap(),
        r#"{"type":8,"data":{"choices":[]}}"#
    );
    let many: Vec<(&str, &str)> = vec![("a", "a"); MOST_CHOICES + 1];
    let error = inbox.completed(&typing, &many).unwrap_err();
    assert_eq!(error.reason(), Kind::TooManyChoices);
    assert_eq!(error.sizes(), Some((MOST_CHOICES + 1, MOST_CHOICES)));
    assert!(inbox.completed(&typing, &many[..MOST_CHOICES]).is_ok());
    let long = "é".repeat(MOST_CHOICE_CHARS + 1);
    let held = "é".repeat(MOST_CHOICE_CHARS);
    assert!(inbox.completed(&typing, &[(&held, &held)]).is_ok());
    for (name, value) in [
        ("", "a"),
        ("a", ""),
        (long.as_str(), "a"),
        ("a", long.as_str()),
    ] {
        let error = inbox.completed(&typing, &[(name, value)]).unwrap_err();
        assert_eq!(error.reason(), Kind::BadName, "{name:?} {value:?}");
    }
    assert_eq!(
        Inbox::slack().completed(&typing, &[]).unwrap_err().reason(),
        Kind::Unsupported
    );
}

#[test]
fn a_callback_carries_the_interaction_s_token_in_its_url_alone() {
    let Some(Interaction::Completing(typed)) = completing(&typing()) else {
        panic!("typing is read as completing");
    };
    let target = Target::discord(secret("bot-token"), "222").unwrap();
    let request = target
        .callback(
            typed.reply(),
            Callback::Choices(&typed, &[("lunar", "lunar")]),
        )
        .unwrap();
    assert_eq!(request.method, Method::Post);
    assert_eq!(
        request.url.expose().as_str(),
        "https://discord.com/api/v10/interactions/1566200000000000103/aW50ZXJhY3Rpb24.dG9rZW4/callback"
    );
    assert_eq!(header(&request, "authorization"), None);
    assert!(!format!("{request:?}").contains("dG9rZW4"));
    let body: Json = serde_json::from_slice(&request.body).unwrap();
    assert_eq!(body["type"], 8);
    for (seen, expected) in [
        (Seen::Asker, json!({ "type": 5, "data": { "flags": 64 } })),
        (Seen::Everyone, json!({ "type": 5 })),
    ] {
        let request = target
            .callback(typed.reply(), Callback::Defer(seen))
            .unwrap();
        let body: Json = serde_json::from_slice(&request.body).unwrap();
        assert_eq!(body, expected);
    }
    let proxied = Target::discord(secret("bot-token"), "222")
        .unwrap()
        .at("https://proxy.example/api")
        .unwrap();
    let request = proxied
        .callback(typed.reply(), Callback::Defer(Seen::Asker))
        .unwrap();
    assert!(
        request
            .url
            .expose()
            .starts_with("https://proxy.example/api/interactions/")
    );
    let many: Vec<(&str, &str)> = vec![("a", "a"); MOST_CHOICES + 1];
    assert_eq!(
        target
            .callback(typed.reply(), Callback::Choices(&typed, &many))
            .unwrap_err()
            .reason(),
        Kind::TooManyChoices
    );
    let slack = Target::slack(secret("xoxb-hidden"), "C1").unwrap();
    assert_eq!(
        slack
            .callback(typed.reply(), Callback::Defer(Seen::Asker))
            .unwrap_err()
            .reason(),
        Kind::Unsupported
    );
}

#[test]
fn an_interaction_a_gateway_session_received_is_read_from_its_dispatch_alone() {
    let body = typing().to_string();
    let discord = Inbox::discord(APPLICATION).unwrap();
    let dispatch = |name: &str, data: &str| {
        let effects = crate::testing::dispatched(name, data);
        let [Effect::Dispatch(dispatch)] = effects.as_slice() else {
            panic!("a session hands over one dispatch of an event");
        };
        dispatch.clone()
    };
    let interaction = dispatch("INTERACTION_CREATE", &body);
    let read = discord.read_dispatch(&interaction).unwrap();
    assert!(matches!(read.as_slice(), [Interaction::Completing(_)]));
    let message = dispatch("MESSAGE_CREATE", &body);
    let error = discord.read_dispatch(&message).unwrap_err();
    assert_eq!(error.reason(), Kind::Unread);
    let other = dispatch("INTERACTION_CREATE", r#"["not", "an", "interaction"]"#);
    assert_eq!(
        discord.read_dispatch(&other).unwrap_err().reason(),
        Kind::Unread
    );
    // Another application's interaction, and one of a kind that is not
    // read, are answered as other, as one posted is, and not refused.
    let mut another = typing();
    another["application_id"] = json!("1566100000000000002");
    let mut modal = typing();
    modal["type"] = json!(5);
    for unasked in [another, modal] {
        let dispatched = dispatch("INTERACTION_CREATE", &unasked.to_string());
        let read = discord.read_dispatch(&dispatched).unwrap();
        assert!(matches!(read.as_slice(), [Interaction::Other]), "{unasked}");
    }
    // One of the inbox's own that names no member is still not read.
    let mut memberless = typing();
    memberless.as_object_mut().unwrap().remove("member");
    let dispatched = dispatch("INTERACTION_CREATE", &memberless.to_string());
    assert_eq!(
        discord.read_dispatch(&dispatched).unwrap_err().reason(),
        Kind::Unread
    );
    for inbox in [
        Inbox::slack(),
        Inbox::matrix("!deploy", "@bot:example.org").unwrap(),
        Inbox::teams("b07f", crate::Cloud::Public).unwrap(),
    ] {
        let error = inbox.read_dispatch(&interaction).unwrap_err();
        assert_eq!(error.reason(), Kind::Unsupported, "{inbox:?}");
    }
}

#[test]
fn a_choice_of_an_option_that_takes_a_number_is_one() {
    let inbox = Inbox::discord(APPLICATION).unwrap();
    for (kind, value, written) in [
        (4, "12", "12"),
        (4, "-7", "-7"),
        (10, "2.5", "2.5"),
        (10, "3", "3.0"),
    ] {
        let mut body = typing();
        body["data"]["options"][0]["options"][1] =
            json!({ "name": "count", "type": kind, "value": 1, "focused": true });
        assert_eq!(
            inbox
                .completed(&typed(&body), &[("twelve", value)])
                .unwrap(),
            format!(r#"{{"type":8,"data":{{"choices":[{{"name":"twelve","value":{written}}}]}}}}"#)
        );
    }
    for (kind, value) in [
        (4, "twelve"),
        (4, "1.5"),
        (4, "9007199254740993"),
        (10, "NaN"),
        (10, "inf"),
        (10, "1e300"),
        (10, "x"),
    ] {
        let mut body = typing();
        body["data"]["options"][0]["options"][1] =
            json!({ "name": "count", "type": kind, "value": 1, "focused": true });
        let error = inbox
            .completed(&typed(&body), &[("twelve", value)])
            .unwrap_err();
        assert_eq!(error.reason(), Kind::BadName, "{kind} {value}");
    }
}

#[test]
fn a_callback_goes_to_discord_s_api_from_a_webhook_and_answers_no_other_service_s_reply() {
    let Some(Interaction::Completing(typed)) = completing(&typing()) else {
        panic!("typing is read as completing");
    };
    let hook = Target::discord_webhook(secret("https://discord.com/api/webhooks/1/x")).unwrap();
    let request = hook
        .callback(typed.reply(), Callback::Defer(Seen::Asker))
        .unwrap();
    assert_eq!(
        request.url.expose().as_str(),
        "https://discord.com/api/v10/interactions/1566200000000000103/aW50ZXJhY3Rpb24.dG9rZW4/callback"
    );
    let slack = crate::inbox::Reply {
        to: crate::inbox::To::Slack {
            url: secret("https://hooks.slack.com/commands/1/2/3"),
        },
    };
    let target = Target::discord(secret("bot-token"), "222").unwrap();
    let error = target
        .callback(&slack, Callback::Defer(Seen::Asker))
        .unwrap_err();
    assert_eq!(error.reason(), Kind::Unsupported);
}
