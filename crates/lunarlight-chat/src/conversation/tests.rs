use jiff::Timestamp;
use lunarlight_http::Method;
use lunarlight_testkit::exchange::response;

use serde_json::json;

use super::*;
use crate::testing::{discord, no_lists, secret, slack};

#[test]
fn a_channel_is_asked_of_slack_s_web_api_alone() {
    let request = slack().conversation().unwrap();
    assert_eq!(request.method, Method::Get);
    assert_eq!(
        request.url.expose().as_str(),
        "https://slack.com/api/conversations.info?channel=C0123"
    );
    assert_eq!(
        slack()
            .in_team("T0123ABCD")
            .unwrap()
            .conversation()
            .unwrap()
            .url
            .expose()
            .as_str(),
        "https://slack.com/api/conversations.info?channel=C0123&team_id=T0123ABCD"
    );
    let hook = Target::slack_webhook(secret("https://hooks.slack.com/services/T/B/x")).unwrap();
    for target in [hook, discord()] {
        assert_eq!(
            target.conversation().unwrap_err().reason(),
            Kind::Unsupported
        );
    }
}

#[test]
fn a_channel_is_read_as_slack_says_it_is() {
    let read = |channel: &str| {
        slack().read_conversation(&response(
            200,
            &[],
            format!(r#"{{"ok":true,"channel":{channel}}}"#),
        ))
    };
    let open =
        read(r#"{"is_private":false,"is_archived":false,"is_shared":false,"is_ext_shared":false}"#)
            .unwrap();
    assert_eq!(
        [
            open.private(),
            open.archived(),
            open.shared(),
            open.externally_shared(),
            open.pending_externally_shared(),
            open.org_shared(),
        ],
        [false; 6]
    );
    let everything = read(
        r#"{"is_private":true,"is_archived":true,"is_shared":true,"is_ext_shared":true,"is_pending_ext_shared":true,"is_org_shared":true}"#,
    )
    .unwrap();
    assert_eq!(
        [
            everything.private(),
            everything.archived(),
            everything.shared(),
            everything.externally_shared(),
            everything.pending_externally_shared(),
            everything.org_shared(),
        ],
        [true; 6]
    );
    let names = ["is_private", "is_archived", "is_shared", "is_ext_shared"];
    for each in names {
        let said = |missing: bool| {
            names
                .iter()
                .filter(|name| !missing || **name != each)
                .map(|name| {
                    if *name == each {
                        format!(r#""{name}":"yes""#)
                    } else {
                        format!(r#""{name}":true"#)
                    }
                })
                .collect::<Vec<_>>()
                .join(",")
        };
        for missing in [false, true] {
            let error = read(&format!("{{{}}}", said(missing))).unwrap_err();
            assert_eq!(
                (error.reason(), error.status()),
                (Kind::Refused, Some(200)),
                "{each}"
            );
        }
    }
    let error = slack()
        .read_conversation(&response(200, &[], r#"{"ok":true}"#))
        .unwrap_err();
    assert_eq!(error.reason(), Kind::Refused);
    let error = slack()
        .read_conversation(&response(
            200,
            &[],
            r#"{"ok":false,"error":"missing_scope","needed":"groups:read","provided":"chat:write"}"#,
        ))
        .unwrap_err();
    assert_eq!(
        (error.reason(), error.code(), error.needed()),
        (Kind::AuthFailed, Some("missing_scope"), Some("groups:read"))
    );
}

#[test]
fn a_slack_token_names_its_scopes_and_whether_it_is_installed_across_an_organization() {
    let answer = |headers: &[(&str, &str)], body: &str| {
        slack().read_whoami(&response(200, headers, body)).unwrap()
    };
    let bot = r#"{"ok":true,"bot_id":"B1","is_enterprise_install":true}"#;
    let account = answer(
        &[("x-oauth-scopes", "chat:write, channels:history,,pins:read")],
        bot,
    );
    assert_eq!(
        account.scopes(),
        Some(
            ["chat:write", "channels:history", "pins:read"]
                .map(String::from)
                .as_slice()
        )
    );
    assert_eq!(account.enterprise_install(), Some(true));
    for (scopes, read) in [
        ("", Some(Vec::new())),
        (
            "chat:write.public,links.embed:write",
            Some(vec!["chat:write.public", "links.embed:write"]),
        ),
        ("chat:write,Admin", None),
        ("chat:write <x>", None),
    ] {
        assert_eq!(
            answer(&[("X-OAuth-Scopes", scopes)], bot)
                .scopes()
                .map(|scopes| scopes.iter().map(String::as_str).collect::<Vec<_>>()),
            read,
            "{scopes}"
        );
    }
    let long = "a,".repeat(MOST_SCOPES_BYTES / 2 + 1);
    assert_eq!(answer(&[("X-OAuth-Scopes", &long)], bot).scopes(), None);
    let most = "a,".repeat(MOST_SCOPES_BYTES / 2);
    let read = answer(&[("X-OAuth-Scopes", &most)], bot);
    assert_eq!(
        read.scopes().map(<[String]>::len),
        Some(MOST_SCOPES_BYTES / 2)
    );
    let plain = answer(&[], r#"{"ok":true,"bot_id":"B1"}"#);
    assert_eq!((plain.scopes(), plain.enterprise_install()), (None, None));
    let kept = Account::kept(Vendor::Slack, "B1").unwrap();
    assert_eq!((kept.scopes(), kept.enterprise_install()), (None, None));
    let other = discord()
        .read_whoami(&response(
            200,
            &[("X-OAuth-Scopes", "bot")],
            r#"{"id":"9"}"#,
        ))
        .unwrap();
    assert_eq!((other.scopes(), other.enterprise_install()), (None, None));
}

const GUILD: &str = "600";
const BOT: &str = "9";
/// The time the permissions are read at.
const NOW: &str = "2027-01-15T08:00:00Z";

fn now() -> Timestamp {
    NOW.parse().unwrap()
}

fn bot() -> Account {
    Account::kept(Vendor::Discord, BOT).unwrap()
}

/// The permissions of the bot holding the role `700`, from the channel
/// `channel`, of `@everyone` granted `everyone` and the role `role`.
fn held(channel: &str, everyone: u64, role: &str) -> Result<Permissions, Error> {
    let server = format!(
        r#"{{"owner_id":"1","roles":[{{"id":"600","permissions":"{everyone}"}},{{"id":"700","permissions":{role}}}]}}"#
    );
    discord().read_permissions(
        &bot(),
        GUILD,
        [
            &response(200, &[], channel),
            &response(200, &[], server),
            &response(200, &[], r#"{"roles":["700"]}"#),
        ],
        now(),
    )
}

#[test]
fn each_permission_has_its_own_name_and_discord_s_bit() {
    let names: Vec<&str> = Permission::ALL
        .iter()
        .map(|permission| permission.name())
        .collect();
    assert_eq!(
        names,
        [
            "view_channel",
            "send_messages",
            "send_messages_in_threads",
            "create_public_threads",
            "manage_threads",
            "manage_messages",
            "pin_messages",
            "read_message_history",
            "embed_links",
            "mention_everyone",
            "manage_roles",
        ]
    );
    let bits: Vec<u32> = Permission::ALL
        .iter()
        .map(|permission| permission.bit().trailing_zeros())
        .collect();
    assert_eq!(bits, [10, 11, 38, 35, 34, 13, 51, 16, 14, 17, 28]);
    assert!(
        Permission::ALL
            .iter()
            .all(|permission| permission.bit().is_power_of_two())
    );
}

#[test]
fn a_discord_bot_s_permissions_are_asked_of_its_channel_its_server_and_its_membership() {
    let urls: Vec<String> = discord()
        .permissions(&bot(), GUILD)
        .unwrap()
        .iter()
        .map(|request| {
            assert_eq!(request.most, Some(MOST_PAGE_BYTES));
            request.url.expose().as_str().to_owned()
        })
        .collect();
    assert_eq!(
        urls,
        [
            "https://discord.com/api/v10/channels/222",
            "https://discord.com/api/v10/guilds/600",
            "https://discord.com/api/v10/guilds/600/members/9",
        ]
    );
    let hook = Target::discord_webhook(secret(
        "https://discord.com/api/webhooks/1/abcdefghijklmnopqrstuvwxyz",
    ))
    .unwrap();
    for (target, account, guild, kind) in [
        (hook, bot(), GUILD, Kind::Unsupported),
        (
            slack(),
            Account::kept(Vendor::Slack, "B1").unwrap(),
            GUILD,
            Kind::Unsupported,
        ),
        (
            discord(),
            Account::kept(Vendor::Slack, BOT).unwrap(),
            GUILD,
            Kind::BadId,
        ),
        (
            discord(),
            Account::kept(Vendor::Discord, "@me").unwrap(),
            GUILD,
            Kind::BadId,
        ),
        (discord(), bot(), "a server", Kind::BadId),
    ] {
        assert_eq!(
            target.permissions(&account, guild).unwrap_err().reason(),
            kind
        );
        let answer = response(200, &[], "{}");
        assert_eq!(
            target
                .read_permissions(&account, guild, [&answer, &answer, &answer], now())
                .unwrap_err()
                .reason(),
            kind
        );
    }
}

#[test]
fn a_channel_s_overwrites_are_laid_in_discord_s_order() {
    let view = Permission::ViewChannel.bit();
    let send = Permission::SendMessages.bit();
    let pin = Permission::PinMessages.bit();
    let embed = Permission::EmbedLinks.bit();
    let channel = |overwrites: &str| {
        format!(r#"{{"type":0,"guild_id":"600","permission_overwrites":[{overwrites}]}}"#)
    };
    let everyone = view | send | embed;
    let read = held(
        r#"{"type":0,"guild_id":"600"}"#,
        everyone,
        &format!(r#""{pin}""#),
    )
    .unwrap();
    assert_eq!(read.bits(), everyone | pin);
    assert!(read.holds(Permission::PinMessages) && !read.holds(Permission::ManageRoles));
    let overwrites = format!(
        r#"{{"id":"600","type":0,"allow":"0","deny":"{view}"}},{{"id":"700","type":0,"allow":"{view}","deny":"{pin}"}},{{"id":"9","type":1,"allow":"0","deny":"{send}"}},{{"id":"9","type":0,"allow":"{pin}","deny":"0"}},{{"id":"700","type":1,"allow":"{pin}","deny":"0"}}"#
    );
    let read = held(&channel(&overwrites), everyone, &format!(r#""{pin}""#)).unwrap();
    assert_eq!(read.bits(), view);
    let hidden = format!(r#"{{"id":"700","type":0,"allow":"0","deny":"{view}"}}"#);
    assert_eq!(
        held(&channel(&hidden), everyone, r#""0""#).unwrap().bits(),
        0
    );
    let administrator = (1u64 << 3).to_string();
    assert_eq!(
        held(
            &channel(&hidden),
            everyone,
            &format!(r#""{administrator}""#)
        )
        .unwrap()
        .bits(),
        u64::MAX
    );
}

#[test]
fn an_answer_that_does_not_say_what_the_permissions_need_is_refused() {
    let channel = r#"{"type":0,"guild_id":"600"}"#;
    for role in [
        r#""+5""#,
        r#""""#,
        "5",
        r#""5x""#,
        r#""18446744073709551616""#,
    ] {
        let error = held(channel, 0, role).unwrap_err();
        assert_eq!(
            (error.reason(), error.status()),
            (Kind::Refused, Some(200)),
            "{role}"
        );
    }
    for channel in [
        r#"{"guild_id":"600"}"#,
        r#"{"type":"0","guild_id":"600"}"#,
        r#"{"type":0,"guild_id":"600","permission_overwrites":[{"id":"600","allow":"0","deny":"0"}]}"#,
        r#"{"type":0,"guild_id":"600","permission_overwrites":[{"id":"600","type":0,"allow":"0"}]}"#,
        r#"{"type":0,"guild_id":"600","permission_overwrites":[{"type":0,"allow":"0","deny":"0"}]}"#,
    ] {
        assert_eq!(
            held(channel, 0, r#""0""#).unwrap_err().reason(),
            Kind::Refused,
            "{channel}"
        );
    }
    for (channel, kind) in [
        (r#"{"type":0}"#, Kind::BadId),
        (r#"{"type":0,"guild_id":"601"}"#, Kind::BadId),
        (r#"{"type":10,"guild_id":"600"}"#, Kind::Unsupported),
        (r#"{"type":12,"guild_id":"600"}"#, Kind::Unsupported),
    ] {
        assert_eq!(
            held(channel, 0, r#""0""#).unwrap_err().reason(),
            kind,
            "{channel}"
        );
    }
    let answer = |body: &str| response(200, &[], body);
    for (server, member) in [
        (
            r#"{"roles":[{"id":"700","permissions":"0"}]}"#,
            r#"{"roles":[]}"#,
        ),
        (r#"{"owner_id":"1"}"#, r#"{"roles":[]}"#),
        (
            r#"{"roles":[{"id":"600","permissions":"0"}]}"#,
            r#"{"roles":[7]}"#,
        ),
        (r#"{"roles":[{"id":"600","permissions":"0"}]}"#, "{}"),
        (
            r#"{"roles":[{"id":"600","permissions":"0"}]}"#,
            r#"{"roles":[],"communication_disabled_until":"tomorrow"}"#,
        ),
        (
            r#"{"roles":[{"id":"600","permissions":"0"}]}"#,
            r#"{"roles":[],"communication_disabled_until":7}"#,
        ),
    ] {
        let error = discord()
            .read_permissions(
                &bot(),
                GUILD,
                [&answer(channel), &answer(server), &answer(member)],
                now(),
            )
            .unwrap_err();
        assert_eq!(error.reason(), Kind::Refused, "{server} {member}");
    }
    let owner = discord()
        .read_permissions(
            &bot(),
            GUILD,
            [
                &answer(channel),
                &answer(r#"{"owner_id":"9","roles":[]}"#),
                &answer(r#"{"roles":[]}"#),
            ],
            now(),
        )
        .unwrap();
    assert_eq!(owner.bits(), u64::MAX);
}

#[test]
fn a_bot_timed_out_sees_and_reads_alone_until_its_timeout_is_over() {
    let channel = r#"{"guild_id":"600","type":0,"permission_overwrites":[]}"#;
    let everyone = Permission::ALL
        .iter()
        .filter(|permission| **permission != Permission::ManageRoles)
        .fold(0, |bits, permission| bits | permission.bit());
    let server =
        format!(r#"{{"owner_id":"1","roles":[{{"id":"600","permissions":"{everyone}"}}]}}"#);
    let read = |member: &str| {
        discord()
            .read_permissions(
                &bot(),
                GUILD,
                [
                    &response(200, &[], channel),
                    &response(200, &[], server.clone()),
                    &response(200, &[], member),
                ],
                now(),
            )
            .unwrap()
    };
    let timed_out =
        read(r#"{"roles":[],"communication_disabled_until":"2027-01-15T09:00:00+00:00"}"#);
    assert_eq!(
        timed_out.bits(),
        Permission::ViewChannel.bit() | Permission::ReadMessageHistory.bit()
    );
    assert!(!timed_out.holds(Permission::SendMessages));
    let until: Timestamp = "2027-01-15T09:00:00Z".parse().unwrap();
    assert_eq!(timed_out.timed_out(), Some(until));
    for over in [
        r#"{"roles":[],"communication_disabled_until":"2027-01-15T07:00:00+00:00"}"#,
        r#"{"roles":[],"communication_disabled_until":"2027-01-15T08:00:00+00:00"}"#,
        r#"{"roles":[],"communication_disabled_until":null}"#,
        r#"{"roles":[]}"#,
    ] {
        assert_eq!(read(over).bits(), everyone, "{over}");
        assert_eq!(read(over).timed_out(), None, "{over}");
    }
    let administrator = r#"{"owner_id":"1","roles":[{"id":"600","permissions":"8"}]}"#;
    let held = discord()
        .read_permissions(
            &bot(),
            GUILD,
            [
                &response(200, &[], channel),
                &response(200, &[], administrator),
                &response(
                    200,
                    &[],
                    r#"{"roles":[],"communication_disabled_until":"2027-01-15T09:00:00+00:00"}"#,
                ),
            ],
            now(),
        )
        .unwrap();
    assert_eq!(held.bits(), u64::MAX, "an administrator is not held back");
    assert_eq!(held.timed_out(), None);
}

/// The permissions of the bot holding the roles `701` and `702`, each of
/// which the server grants `role`, from the channel of `overwrites`, of
/// `@everyone` granted `everyone`.
fn held_twice(overwrites: &str, everyone: u64, role: u64) -> u64 {
    let channel =
        format!(r#"{{"type":0,"guild_id":"600","permission_overwrites":[{overwrites}]}}"#);
    let server = format!(
        r#"{{"owner_id":"1","roles":[{{"id":"600","permissions":"{everyone}"}},{{"id":"701","permissions":"{role}"}},{{"id":"702","permissions":"{role}"}}]}}"#
    );
    discord()
        .read_permissions(
            &bot(),
            GUILD,
            [
                &response(200, &[], channel),
                &response(200, &[], server),
                &response(200, &[], r#"{"roles":["701","702"]}"#),
            ],
            now(),
        )
        .unwrap()
        .bits()
}

#[test]
fn a_permission_granted_or_taken_twice_is_granted_or_taken_once() {
    let view = Permission::ViewChannel.bit();
    let send = Permission::SendMessages.bit();
    let pin = Permission::PinMessages.bit();
    let embed = Permission::EmbedLinks.bit();
    let manage = Permission::ManageMessages.bit();
    // `@everyone` is granted again what it holds, and each role grants,
    // allows and denies the same.
    let overwrites = format!(
        r#"{{"id":"600","type":0,"allow":"{view}","deny":"0"}},{{"id":"701","type":0,"allow":"{embed}","deny":"{manage}"}},{{"id":"702","type":0,"allow":"{embed}","deny":"{manage}"}}"#
    );
    assert_eq!(
        held_twice(&overwrites, view | send | manage, pin),
        view | send | pin | embed
    );
}

#[test]
fn without_send_messages_a_bot_holds_nothing_that_needs_it() {
    let view = Permission::ViewChannel.bit();
    let history = Permission::ReadMessageHistory.bit();
    // `MENTION_EVERYONE`, `SEND_TTS_MESSAGES`, `EMBED_LINKS` and
    // `ATTACH_FILES`.
    let sending = (1 << 17) | (1 << 12) | (1 << 14) | (1 << 15);
    assert_eq!(held_twice("", view | history | sending, 0), view | history);
    let send = Permission::SendMessages.bit();
    assert_eq!(
        held_twice("", view | send | sending, 0),
        view | send | sending
    );
}

#[test]
fn a_discord_bot_asks_its_channel_which_server_it_is_in() {
    let request = discord().guild().unwrap();
    assert_eq!(request.method, Method::Get);
    assert_eq!(
        request.url.expose().as_str(),
        "https://discord.com/api/v10/channels/222"
    );
    assert_eq!(request.most, Some(MOST_PAGE_BYTES));
    assert_eq!(
        lunarlight_testkit::exchange::header(&request, "authorization").as_deref(),
        Some("Bot hidden")
    );
    let hook = Target::discord_webhook(secret(
        "https://discord.com/api/webhooks/1/abcdefghijklmnopqrstuvwxyz",
    ))
    .unwrap();
    let channel = response(200, &[], r#"{"id":"222","guild_id":"600"}"#);
    for target in [hook, slack()] {
        let vendor = target.vendor();
        let error = target.guild().unwrap_err();
        assert_eq!(
            (error.reason(), error.vendor()),
            (Kind::Unsupported, Some(vendor))
        );
        let error = target.read_guild(&channel).unwrap_err();
        assert_eq!(
            (error.reason(), error.vendor()),
            (Kind::Unsupported, Some(vendor))
        );
    }
}

#[test]
fn the_server_a_channel_names_is_read_and_none_where_it_names_none() {
    let read = |body: &str| discord().read_guild(&response(200, &[], body));
    assert_eq!(
        read(r#"{"id":"222","type":15,"guild_id":"600"}"#).unwrap(),
        Some("600".to_owned())
    );
    // A direct message's channel is in no server.
    assert_eq!(read(r#"{"id":"222","type":1}"#).unwrap(), None);
    assert_eq!(read(r#"{"id":"222","guild_id":null}"#).unwrap(), None);
    for unread in [
        // Another channel's answer, or none's.
        r#"{"id":"223","guild_id":"600"}"#,
        r#"{"guild_id":"600"}"#,
        r#"[{"id":"222","guild_id":"600"}]"#,
        // A server's id that is not one.
        r#"{"id":"222","guild_id":600}"#,
        r#"{"id":"222","guild_id":"six"}"#,
        r#"{"id":"222","guild_id":""}"#,
        r#"{"id":"222","guild_id":"600","guild_id":"601"}"#,
        "not json",
    ] {
        let error = read(unread).unwrap_err();
        assert_eq!(error.reason(), Kind::Refused, "{unread}");
        assert_eq!(error.status(), Some(200), "{unread}");
    }
    let most = format!(
        r#"{{"id":"222","guild_id":"600","topic":"{}"}}"#,
        "t".repeat(MOST_PAGE_BYTES)
    );
    assert_eq!(read(&most).unwrap_err().reason(), Kind::Refused);
    let missing = response(403, &[], r#"{"message":"Missing Access","code":50001}"#);
    let error = discord().read_guild(&missing).unwrap_err();
    assert_eq!(error.reason(), Kind::AuthFailed);
    let gone = response(404, &[], r#"{"message":"Unknown Channel","code":10003}"#);
    let error = discord().read_guild(&gone).unwrap_err();
    assert_eq!(error.status(), Some(404));
}

#[test]
fn a_list_written_as_no_list_is_refused_not_read_as_empty() {
    let answer = |body: &str| response(200, &[], body);
    let read = |channel: &str, server: &str, member: &str| {
        discord().read_permissions(
            &bot(),
            GUILD,
            [&answer(channel), &answer(server), &answer(member)],
            now(),
        )
    };
    let channel = r#"{"type":0,"guild_id":"600"}"#;
    let server = r#"{"owner_id":"1","roles":[{"id":"600","permissions":"1024"}]}"#;
    let member = r#"{"roles":[]}"#;
    // A channel Discord writes with no overwrites has none, and a member of
    // no role but `@everyone` holds what it grants.
    assert_eq!(read(channel, server, member).unwrap().bits(), 1 << 10);
    let overwrite = json!({ "id": "600", "type": 0, "allow": "8", "deny": "0" });
    let role = json!({ "id": "600", "permissions": "8" });
    let overwrites = no_lists(&overwrite).map(|garbled| {
        format!(r#"{{"type":0,"guild_id":"600","permission_overwrites":{garbled}}}"#)
    });
    let roles = no_lists(&role).map(|garbled| format!(r#"{{"owner_id":"1","roles":{garbled}}}"#));
    let held = no_lists(&json!("600")).map(|garbled| format!(r#"{{"roles":{garbled}}}"#));
    let cases = overwrites
        .iter()
        .map(|channel| (channel.as_str(), server, member))
        .chain(
            roles
                .iter()
                .map(|server| (channel, server.as_str(), member)),
        )
        .chain(held.iter().map(|member| (channel, server, member.as_str())));
    for (channel, server, member) in cases {
        let error = read(channel, server, member).unwrap_err();
        assert_eq!(
            (error.reason(), error.status()),
            (Kind::Refused, Some(200)),
            "{channel} {server} {member}"
        );
    }
}
