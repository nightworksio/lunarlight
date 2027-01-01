use lunarlight_testkit::exchange::{header, response as answer};
use serde_json::{Value as Json, json};

use super::*;
use crate::conversation::Permission;
use crate::testing::{discord, secret, sent, slack};

fn status() -> Registered {
    Registered::new("status", "What is running")
        .unwrap()
        .option(Choice::boolean("share", "Shown to everyone").unwrap())
        .unwrap()
        .option(
            Choice::text("project", "Which project")
                .unwrap()
                .required()
                .autocomplete()
                .unwrap(),
        )
        .unwrap()
}

#[test]
fn each_kind_of_option_is_named_as_a_vector_names_it() {
    assert_eq!(Takes::ALL.map(Takes::name), ["text", "integer", "boolean"]);
    assert_eq!(Takes::ALL.map(Takes::discord), ["3", "4", "5"]);
}

#[test]
fn a_command_says_what_it_was_made_of() {
    let command = status();
    assert_eq!(
        (command.name(), command.description()),
        ("status", "What is running")
    );
    let options = command.options();
    let said = options
        .iter()
        .map(|option| {
            (
                option.takes(),
                option.name(),
                option.description(),
                option.is_required(),
                option.completes(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        said,
        [
            (Takes::Boolean, "share", "Shown to everyone", false, false),
            (Takes::Text, "project", "Which project", true, true),
        ]
    );
}

#[test]
fn commands_are_registered_in_every_server_or_in_one() {
    let target = discord();
    let everywhere = target.register("111", &[status()], None).unwrap();
    assert_eq!(
        sent(&everywhere),
        (
            Method::Put,
            "https://discord.com/api/v10/applications/111/commands".to_owned(),
            json!([{
                "type": 1,
                "name": "status",
                "description": "What is running",
                "options": [
                    {
                        "type": 3,
                        "name": "project",
                        "description": "Which project",
                        "required": true,
                        "autocomplete": true
                    },
                    {
                        "type": 5,
                        "name": "share",
                        "description": "Shown to everyone",
                        "required": false
                    }
                ]
            }])
        )
    );
    let one = target.register("111", &[], Some("333")).unwrap();
    assert_eq!(
        sent(&one),
        (
            Method::Put,
            "https://discord.com/api/v10/applications/111/guilds/333/commands".to_owned(),
            json!([])
        )
    );
}

#[test]
fn a_command_s_subcommands_are_its_options() {
    let group = Registered::new("report", "Everything")
        .unwrap()
        .subcommand(status())
        .unwrap()
        .subcommand(
            Registered::new("count", "How many")
                .unwrap()
                .option(Choice::integer("days", "Over how many days").unwrap())
                .unwrap(),
        )
        .unwrap();
    assert_eq!(group.subcommands().len(), 2);
    let written = sent(&discord().register("111", &[group], None).unwrap()).2;
    assert_eq!(written[0]["options"][0]["type"], json!(1));
    assert_eq!(
        written[0]["options"][0]["options"][0]["name"],
        json!("project")
    );
    assert_eq!(
        written[0]["options"][1]["options"],
        json!([{
            "type": 4,
            "name": "days",
            "description": "Over how many days",
            "required": false
        }])
    );
}

#[test]
fn a_name_is_one_discord_takes() {
    assert!(Registered::new("ab-c_d'e9", "x").is_ok());
    assert!(Registered::new("über", "x").is_ok());
    assert!(Registered::new(&"x".repeat(MOST_COMMAND_NAME_CHARS), "x").is_ok());
    for name in [
        String::new(),
        "Status".to_owned(),
        "two words".to_owned(),
        "a/b".to_owned(),
        "x".repeat(MOST_COMMAND_NAME_CHARS + 1),
    ] {
        assert_eq!(
            Registered::new(&name, "x").unwrap_err().reason(),
            Kind::BadName
        );
        assert_eq!(
            Choice::text(&name, "x").unwrap_err().reason(),
            Kind::BadName
        );
    }
    for description in [
        String::new(),
        " ".to_owned(),
        "a\nb".to_owned(),
        "x".repeat(MOST_COMMAND_DESCRIPTION_CHARS + 1),
    ] {
        assert_eq!(
            Registered::new("status", &description)
                .unwrap_err()
                .reason(),
            Kind::BadName
        );
    }
}

#[test]
fn a_command_takes_options_or_subcommands_each_named_once() {
    let twice = status()
        .option(Choice::text("project", "Again").unwrap())
        .unwrap_err();
    assert_eq!(twice.reason(), Kind::BadName);
    let mixed = status()
        .subcommand(Registered::new("count", "x").unwrap())
        .unwrap_err();
    assert_eq!(mixed.reason(), Kind::Unsupported);
    let parent = Registered::new("report", "x")
        .unwrap()
        .subcommand(Registered::new("count", "x").unwrap())
        .unwrap();
    assert_eq!(
        parent
            .clone()
            .option(Choice::text("project", "x").unwrap())
            .unwrap_err()
            .reason(),
        Kind::Unsupported
    );
    assert_eq!(
        Registered::new("top", "x")
            .unwrap()
            .subcommand(parent)
            .unwrap_err()
            .reason(),
        Kind::Unsupported
    );
    let error = Choice::boolean("share", "x")
        .unwrap()
        .autocomplete()
        .unwrap_err();
    assert_eq!(error.reason(), Kind::Unsupported);
}

#[test]
fn a_command_takes_at_most_its_options() {
    let mut command = Registered::new("many", "x").unwrap();
    for index in 0..MOST_OPTIONS {
        command = command
            .option(Choice::text(&format!("o{index}"), "x").unwrap())
            .unwrap();
    }
    let error = command
        .option(Choice::text("last", "x").unwrap())
        .unwrap_err();
    assert_eq!(error.reason(), Kind::TooManyChoices);
    assert_eq!(error.sizes(), Some((MOST_OPTIONS + 1, MOST_OPTIONS)));
}

#[test]
fn commands_are_registered_each_named_once_and_at_most_a_hundred() {
    let target = discord();
    let error = target
        .register("111", &[status(), status()], None)
        .unwrap_err();
    assert_eq!(error.reason(), Kind::BadName);
    let many: Vec<Registered> = (0..=MOST_COMMANDS)
        .map(|index| Registered::new(&format!("c{index}"), "x").unwrap())
        .collect();
    let error = target.register("111", &many, None).unwrap_err();
    assert_eq!(error.reason(), Kind::TooManyChoices);
    assert_eq!(error.sizes(), Some((MOST_COMMANDS + 1, MOST_COMMANDS)));
    assert!(target.register("111", &many[..MOST_COMMANDS], None).is_ok());
}

#[test]
fn only_a_discord_bot_registers_and_with_ids_discord_writes() {
    let hook = Target::discord_webhook(secret("https://discord.com/api/webhooks/1/x")).unwrap();
    for target in [hook, slack()] {
        assert_eq!(
            target.register("111", &[], None).unwrap_err().reason(),
            Kind::Unsupported
        );
        assert_eq!(target.roles("333").unwrap_err().reason(), Kind::Unsupported);
    }
    let target = discord();
    assert_eq!(
        target.register("app", &[], None).unwrap_err().reason(),
        Kind::BadId
    );
    assert_eq!(
        target
            .register("111", &[], Some("../x"))
            .unwrap_err()
            .reason(),
        Kind::BadId
    );
    assert_eq!(
        target.give_role("333", "444", "x").unwrap_err().reason(),
        Kind::BadId
    );
}

#[test]
fn a_role_is_given_taken_listed_and_made() {
    let target = discord();
    assert_eq!(
        sent(&target.give_role("333", "444", "555").unwrap()),
        (
            Method::Put,
            "https://discord.com/api/v10/guilds/333/members/444/roles/555".to_owned(),
            Json::Null
        )
    );
    assert_eq!(
        sent(&target.take_role("333", "444", "555").unwrap()).0,
        Method::Delete
    );
    let listed = target.roles("333").unwrap();
    assert_eq!(
        sent(&listed),
        (
            Method::Get,
            "https://discord.com/api/v10/guilds/333/roles".to_owned(),
            Json::Null
        )
    );
    assert_eq!(listed.reads(), MOST_ROLES_BYTES);
    assert_eq!(
        sent(&target.create_role("333", "release watchers").unwrap()),
        (
            Method::Post,
            "https://discord.com/api/v10/guilds/333/roles".to_owned(),
            json!({ "name": "release watchers", "mentionable": true })
        )
    );
    for name in ["", " ", "a\tb"] {
        assert_eq!(
            target.create_role("333", name).unwrap_err().reason(),
            Kind::BadName
        );
    }
    let long = "x".repeat(MOST_ROLE_NAME_CHARS + 1);
    assert_eq!(
        target.create_role("333", &long).unwrap_err().reason(),
        Kind::BadName
    );
}

#[test]
fn an_act_names_its_reason_in_one_header_percent_encoded() {
    let target = discord();
    let given = || target.give_role("333", "444", "555").unwrap();
    let reasoned = |reason: &str| {
        target
            .reasoned(given(), reason)
            .map(|request| header(&request, "x-audit-log-reason"))
            .map_err(|error| (error.reason(), error.sizes()))
    };
    assert_eq!(header(&given(), "x-audit-log-reason"), None);
    assert_eq!(
        reasoned("Asked by Zo\u{eb} / #ops"),
        Ok(Some("Asked%20by%20Zo%C3%AB%20%2F%20%23ops".to_owned()))
    );
    // It is counted as it is written, and not as it is encoded.
    let whole = "\u{eb}".repeat(MOST_REASON_CHARS);
    assert!(reasoned(&whole).is_ok());
    assert_eq!(
        reasoned(&format!("{whole}x")),
        Err((
            Kind::BadReason,
            Some((MOST_REASON_CHARS + 1, MOST_REASON_CHARS))
        ))
    );
    for none in ["", " ", "a\r\nb"] {
        assert_eq!(reasoned(none), Err((Kind::BadReason, None)), "{none:?}");
    }
    // The last reason named is the one.
    let twice = target
        .reasoned(target.reasoned(given(), "one").unwrap(), "two")
        .unwrap();
    assert_eq!(twice.headers.all("x-audit-log-reason").count(), 1);
    assert_eq!(header(&twice, "x-audit-log-reason").as_deref(), Some("two"));
    let refused = slack().reasoned(given(), "one").unwrap_err();
    assert_eq!(refused.reason(), Kind::Unsupported);
}

/// A role as Discord describes one.
fn described(id: &str, name: &str) -> Json {
    json!({
        "id": id, "name": name, "color": 0, "hoist": false, "position": 1,
        "permissions": "2048", "managed": false, "mentionable": true, "flags": 0,
    })
}

#[test]
fn the_roles_listed_are_read_whole() {
    let target = discord();
    let mut everyone = described("333", "@everyone");
    everyone["position"] = json!(0);
    everyone["mentionable"] = json!(false);
    let mut bot = described("555", "a bot");
    bot["position"] = json!(-1);
    bot["managed"] = json!(true);
    bot["permissions"] = json!("8");
    let read = |roles: &Json| target.read_roles(&answer(200, &[], roles.to_string()));
    let roles = read(&json!([everyone, bot])).unwrap();
    let shown: Vec<_> = roles
        .iter()
        .map(|role| {
            let who = (role.mentionable(), role.managed());
            (
                role.id(),
                role.name(),
                role.position(),
                who,
                role.permissions().bits(),
            )
        })
        .collect();
    assert_eq!(
        shown,
        [
            ("333", "@everyone", 0, (false, false), 2048),
            ("555", "a bot", -1, (true, true), 8),
        ]
    );
    // An administrator's role grants every permission.
    let grants = |role: &Role| {
        [Permission::SendMessages, Permission::ManageRoles]
            .map(|permission| role.permissions().holds(permission))
    };
    assert_eq!(grants(&roles[0]), [true, false]);
    assert_eq!(grants(&roles[1]), [true, true]);
    // A role that is not one is not passed over.
    let whole = described("555", "watchers");
    let members = [
        "id",
        "name",
        "position",
        "permissions",
        "managed",
        "mentionable",
    ];
    for name in members {
        let mut part = whole.clone();
        part.as_object_mut().unwrap().remove(name).unwrap();
        let error = read(&json!([whole, part])).unwrap_err();
        assert_eq!(error.reason(), Kind::Refused, "{name}");
    }
    for position in [json!("1"), json!(1.5), json!(null)] {
        let mut placed = whole.clone();
        placed["position"] = position.clone();
        let error = read(&json!([placed])).unwrap_err();
        assert_eq!(error.reason(), Kind::Refused, "{position}");
    }
    let error = read(&json!([described("x", "bad")])).unwrap_err();
    assert_eq!(error.reason(), Kind::Refused);
    for body in ["{}", "not json", r#"[{"id":"1","id":"2","name":"x"}]"#] {
        assert_eq!(
            target
                .read_roles(&answer(200, &[], body))
                .unwrap_err()
                .reason(),
            Kind::Refused
        );
    }
    let refused = target
        .read_roles(&answer(
            403,
            &[],
            r#"{"code":50013,"message":"Missing Permissions"}"#,
        ))
        .unwrap_err();
    assert_eq!(refused.reason(), Kind::AuthFailed);
}

#[test]
fn the_role_made_is_read_with_its_id_and_name() {
    let target = discord();
    let role = target
        .read_role(&answer(200, &[], described("555", "watchers").to_string()))
        .unwrap();
    assert_eq!((role.id(), role.name()), ("555", "watchers"));
    assert_eq!(
        target
            .read_role(&answer(200, &[], r#"{"name":"watchers"}"#))
            .unwrap_err()
            .reason(),
        Kind::Refused
    );
    assert!(target.read_done(&answer(204, &[], "")).is_ok());
    assert_eq!(
        target
            .read_done(&answer(
                404,
                &[],
                r#"{"code":10011,"message":"Unknown Role"}"#
            ))
            .unwrap_err()
            .reason(),
        Kind::Refused
    );
}
