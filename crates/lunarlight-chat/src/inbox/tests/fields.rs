//! Where a command or a press was given past its place, and who gave it
//! past their id, as each service names them.

use serde_json::{Value as Json, json};

use super::{APPLICATION, SERVICE, activity, bot, command, form, press, public, slack_one};
use crate::inbox::{CommandRules, discord, matrix, teams};
use crate::testing::no_lists;

/// A Discord command, given in a server's channel by a member with roles.
fn discord_command() -> Json {
    json!({
        "application_id": APPLICATION,
        "type": 2,
        "id": "1566200000000000101",
        "token": "aW50ZXJhY3Rpb24.dG9rZW4",
        "guild_id": "1566100000000000077",
        "channel_id": "1566184281406177531",
        "member": { "user": { "id": "80351110224678912" }, "roles": ["11", "not a role", "12"] },
        "data": { "name": "release" }
    })
}

#[test]
fn a_discord_interaction_names_its_server_its_member_s_roles_and_itself() {
    let read = |body: &Json| discord::read(APPLICATION, body.to_string().as_bytes());
    let mut body = discord_command();
    let asked = command(read(&body));
    assert_eq!(asked.workspace(), Some("1566100000000000077"));
    assert_eq!(asked.interaction(), Some("1566200000000000101"));
    assert_eq!(
        asked.roles(),
        Some(["11".to_owned(), "12".to_owned()].as_slice()),
        "a role that is no snowflake is passed over"
    );
    assert_eq!(asked.parent(), None, "a channel that is no thread");
    assert_eq!((asked.enterprise(), asked.member()), (None, None));
    assert_eq!(
        (asked.replies_to(), asked.thread(), asked.at()),
        (None, None, None)
    );
    body["channel"] =
        json!({ "id": "1566184281406177531", "type": 11, "parent_id": "1566184281406177500" });
    assert_eq!(command(read(&body)).parent(), Some("1566184281406177500"));
    body["channel"]["type"] = json!(0);
    assert_eq!(command(read(&body)).parent(), None);
    // A press in a server names its member's roles as a command does.
    let mut pressed = body.clone();
    pressed["type"] = json!(3);
    pressed["data"] = json!({ "custom_id": "go" });
    assert_eq!(
        press(read(&pressed)).roles(),
        Some(["11".to_owned(), "12".to_owned()].as_slice())
    );
    // A member Discord writes with no roles holds none, but roles written as
    // no list are not read as none held.
    let mut roleless = body.clone();
    roleless["member"].as_object_mut().unwrap().remove("roles");
    assert_eq!(command(read(&roleless)).roles(), Some([].as_slice()));
    for garbled in no_lists(&json!("11")) {
        let mut unlisted = body.clone();
        unlisted["member"]["roles"] = garbled;
        assert!(read(&unlisted).is_none(), "{unlisted}");
        unlisted["type"] = json!(3);
        unlisted["data"] = json!({ "custom_id": "go" });
        assert!(read(&unlisted).is_none(), "{unlisted}");
    }
    // Outside a server there is no member, and no roles.
    let mut direct = discord_command();
    let object = direct.as_object_mut().unwrap();
    object.remove("guild_id");
    object.remove("member");
    object.insert("user".to_owned(), json!({ "id": "80351110224678912" }));
    let asked = command(read(&direct));
    assert_eq!((asked.workspace(), asked.roles()), (None, None));
    direct["type"] = json!(3);
    direct["data"] = json!({ "custom_id": "go" });
    let pressed = press(read(&direct));
    assert_eq!(pressed.interaction(), Some("1566200000000000101"));
    assert_eq!((pressed.workspace(), pressed.roles()), (None, None));
    for id in [Json::Null, json!("one")] {
        let mut unnamed = discord_command();
        unnamed["id"] = id;
        assert!(read(&unnamed).is_none(), "an interaction with no id");
    }
}

#[test]
fn a_slack_command_and_press_name_their_workspace_and_organization() {
    let asked = command(slack_one(&form(&[
        ("command", "/d"),
        ("channel_id", "C1"),
        ("user_id", "U1"),
        ("team_id", "T1"),
        ("enterprise_id", "E1"),
        ("response_url", super::RESPONSE),
    ])));
    assert_eq!(
        (asked.workspace(), asked.enterprise()),
        (Some("T1"), Some("E1"))
    );
    assert_eq!((asked.parent(), asked.interaction()), (None, None));
    let mut payload = json!({
        "type": "block_actions",
        "user": { "id": "U1" },
        "channel": { "id": "C1" },
        "team": { "id": "T1" },
        "enterprise": null,
        "response_url": "https://hooks.slack.com/actions/T1/1/x",
        "actions": [{ "action_id": "go" }]
    });
    let read = |payload: &Json| slack_one(&form(&[("payload", payload.to_string().as_str())]));
    let pressed = press(read(&payload));
    assert_eq!(
        (pressed.workspace(), pressed.enterprise()),
        (Some("T1"), None)
    );
    payload["team"] = Json::Null;
    payload["enterprise"] = json!({ "id": "E1" });
    let pressed = press(read(&payload));
    assert_eq!(
        (pressed.workspace(), pressed.enterprise()),
        (None, Some("E1"))
    );
    payload["enterprise"] = json!({ "id": "E\"1" });
    assert_eq!(
        press(read(&payload)).enterprise(),
        None,
        "an id with a quote in it is none"
    );
}

#[test]
fn a_press_names_an_id_of_any_script_as_it_was_written() {
    // The longest id a button takes, each character of two bytes, and one
    // of letters and signs outside ASCII.
    let longest = "\u{e9}".repeat(crate::MOST_BUTTON_ID_CHARS);
    let word = "\u{43e}\u{442}\u{43a}\u{440}\u{44b}\u{442}\u{44c}:\u{2713}";
    for id in [word, longest.as_str()] {
        let button = crate::Button::action("Go", id, crate::Style::Primary).unwrap();
        let buttons = std::slice::from_ref(&button);
        // Slack writes it as an `action_id`, and a press names it.
        let block: Json =
            serde_json::from_str(&crate::button::slack(buttons).unwrap().compact()).unwrap();
        let payload = json!({
            "type": "block_actions",
            "user": { "id": "U1" },
            "channel": { "id": "C1" },
            "response_url": "https://hooks.slack.com/actions/T1/1/x",
            "actions": [{ "action_id": block["elements"][0]["action_id"] }]
        });
        let sent = form(&[("payload", payload.to_string().as_str())]);
        assert_eq!(press(slack_one(&sent)).action(), id);
        // A Teams card names it as its `verb`.
        let mut body = activity();
        body["type"] = json!("invoke");
        body["name"] = json!("adaptiveCard/action");
        body["value"] = json!({ "action": { "type": "Action.Execute", "verb": id } });
        let read = teams::read(&public(), Some(SERVICE), body.to_string().as_bytes());
        assert_eq!(press(Some(read.unwrap())).action(), id);
    }
    // Discord writes it as a `custom_id`, of a hundred characters at most.
    let id = "\u{e9}".repeat(crate::MOST_DISCORD_BUTTON_ID_CHARS);
    let button = crate::Button::action("Go", &id, crate::Style::Primary).unwrap();
    let written = crate::button::discord(std::slice::from_ref(&button)).unwrap();
    let rows: Json = serde_json::from_str(&written.compact()).unwrap();
    let mut pressed = discord_command();
    pressed["type"] = json!(3);
    pressed["data"] = json!({ "custom_id": rows[0]["components"][0]["custom_id"] });
    let read = discord::read(APPLICATION, pressed.to_string().as_bytes());
    assert_eq!(press(read).action(), id);
}

#[test]
fn a_teams_activity_names_its_tenant_its_member_and_its_channel() {
    let origin = &public();
    let read = |body: &Json| teams::read(origin, Some(SERVICE), body.to_string().as_bytes());
    let mut body = activity();
    body["from"]["aadObjectId"] = json!("6b2b6f1e-0000-4000-8000-000000000001");
    body["channelData"] = json!({ "tenant": { "id": "72f988bf-86f1-41af-91ab-2d7cd011db47" } });
    let asked = command(Some(read(&body).unwrap()));
    assert_eq!(
        asked.workspace(),
        Some("72f988bf-86f1-41af-91ab-2d7cd011db47")
    );
    assert_eq!(asked.member(), Some("6b2b6f1e-0000-4000-8000-000000000001"));
    assert_eq!(asked.parent(), Some("19:abc@thread.tacv2"));
    assert_eq!((asked.roles(), asked.interaction()), (None, None));
    body["conversation"]["id"] = json!("19:abc@thread.tacv2");
    body["channelData"] = json!({});
    body["from"] = json!({ "id": "29:member" });
    let asked = command(Some(read(&body).unwrap()));
    assert_eq!(
        (asked.parent(), asked.workspace(), asked.member()),
        (None, None, None)
    );
    body["type"] = json!("invoke");
    body["name"] = json!("adaptiveCard/action");
    body["conversation"]["id"] = json!(";messageid=1");
    body["value"] = json!({ "action": { "type": "Action.Execute", "verb": "go" } });
    let pressed = press(Some(read(&body).unwrap()));
    assert_eq!(pressed.parent(), None, "a thread of no channel");
}

#[test]
fn a_matrix_command_names_the_message_it_replies_to_its_thread_and_its_time() {
    let event = |id: &str, relation: Json| {
        json!({
            "type": "m.room.message", "room_id": "!room:example.org", "event_id": id,
            "sender": "@ann:example.org", "origin_server_ts": 1_800_000_000_000_u64,
            "content": { "msgtype": "m.text", "body": "!deploy", "m.relates_to": relation }
        })
    };
    let replied = json!({ "event_id": "$answer" });
    let body = json!({ "events": [
        event("$1", json!({ "rel_type": "m.thread", "event_id": "$root", "is_falling_back": true, "m.in_reply_to": replied })),
        event("$2", json!({ "rel_type": "m.thread", "event_id": "$root", "m.in_reply_to": replied })),
        event("$3", json!({ "m.in_reply_to": replied })),
        event("$4", json!({ "m.in_reply_to": { "event_id": "answer" } })),
    ]});
    let read = matrix::read(
        "!deploy",
        &bot(),
        CommandRules::new(),
        body.to_string().as_bytes(),
    )
    .unwrap();
    let commands: Vec<_> = read.into_iter().map(|one| command(Some(one))).collect();
    let related: Vec<(Option<&str>, Option<&str>)> = commands
        .iter()
        .map(|command| (command.replies_to(), command.thread()))
        .collect();
    assert_eq!(
        related,
        [
            (None, Some("$root")),
            (Some("$answer"), Some("$root")),
            (Some("$answer"), None),
            (None, None),
        ]
    );
    assert_eq!(
        commands[0].at().map(|at| at.to_string()).as_deref(),
        Some("2027-01-15T08:00:00Z")
    );
    let mut untimed = body["events"][0].clone();
    untimed["origin_server_ts"] = json!("1800000000000");
    let read = matrix::read(
        "!deploy",
        &bot(),
        CommandRules::new(),
        json!({ "events": [untimed] }).to_string().as_bytes(),
    )
    .unwrap();
    assert_eq!(command(read.into_iter().next()).at(), None);
    assert_eq!(commands[0].workspace(), None);
}
