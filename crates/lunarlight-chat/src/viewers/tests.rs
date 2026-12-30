use lunarlight_testkit::exchange::response;
use serde_json::{Value as Json, json};

use super::*;
use crate::testing::{discord, no_lists, secret, slack};
use crate::vendor::Vendor;

const GUILD: &str = "600";
const VIEW: u64 = 1 << 10;
const ADMIN: u64 = 1 << 3;

/// A role as Discord describes one.
fn role(id: &str, permissions: u64) -> Json {
    json!({
        "id": id, "name": format!("role {id}"), "permissions": permissions.to_string(),
        "position": 1, "mentionable": false, "managed": false,
    })
}

/// The channel `222` with `overwrites`.
fn channel(overwrites: &Json) -> Json {
    json!({ "id": "222", "type": 0, "guild_id": GUILD, "permission_overwrites": overwrites })
}

fn overwrite(id: &str, member: u8, allow: u64, deny: u64) -> Json {
    json!({ "id": id, "type": member, "allow": allow.to_string(), "deny": deny.to_string() })
}

fn server(roles: &[Json]) -> Json {
    json!({ "id": GUILD, "owner_id": "1", "roles": roles })
}

fn onboarding(defaults: &[&str], options: &[(&[&str], &[&str])]) -> Json {
    let options: Vec<Json> = options
        .iter()
        .map(|(channels, roles)| json!({ "channel_ids": channels, "role_ids": roles }))
        .collect();
    json!({
        "guild_id": GUILD, "enabled": true, "default_channel_ids": defaults,
        "prompts": [{ "options": [] }, { "options": options }],
    })
}

fn read(channel: &Json, server: &Json, onboarding: &Json) -> Result<Viewers, Error> {
    let answer = |body: &Json| response(200, &[], body.to_string());
    discord().read_viewers(
        GUILD,
        [&answer(channel), &answer(server), &answer(onboarding)],
    )
}

/// Whether everyone views the channel with `overwrites`, and which of
/// `roles` do, `@everyone` granted `everyone`.
fn seen(overwrites: &Json, everyone: u64, roles: &[(&str, u64)]) -> (bool, Vec<String>) {
    let mut listed = vec![role(GUILD, everyone)];
    listed.extend(roles.iter().map(|(id, granted)| role(id, *granted)));
    let viewers = read(
        &channel(overwrites),
        &server(&listed),
        &onboarding(&[], &[]),
    )
    .unwrap();
    let ids = viewers.roles().iter().map(|role| role.id().to_owned());
    (viewers.everyone(), ids.collect())
}

#[test]
fn the_viewers_are_asked_of_the_channel_its_server_and_its_onboarding() {
    let urls: Vec<String> = discord()
        .viewers(GUILD)
        .unwrap()
        .iter()
        .map(|request| {
            assert_eq!(request.most, Some(MOST_PAGE_BYTES));
            assert!(request.headers.get("Authorization").is_some());
            request.url.expose().as_str().to_owned()
        })
        .collect();
    assert_eq!(
        urls,
        [
            "https://discord.com/api/v10/channels/222",
            "https://discord.com/api/v10/guilds/600",
            "https://discord.com/api/v10/guilds/600/onboarding",
        ]
    );
    let hook = Target::discord_webhook(secret("https://discord.com/api/webhooks/1/x")).unwrap();
    for (target, guild, kind) in [
        (hook, GUILD, Kind::Unsupported),
        (slack(), GUILD, Kind::Unsupported),
        (discord(), "a server", Kind::BadId),
        (discord(), "", Kind::BadId),
    ] {
        assert_eq!(target.viewers(guild).unwrap_err().reason(), kind);
        let answer = response(200, &[], "{}");
        let error = target.read_viewers(guild, [&answer, &answer, &answer]);
        assert_eq!(error.unwrap_err().reason(), kind);
    }
}

#[test]
fn everyone_views_a_channel_that_everyone_may_unless_it_is_taken_away() {
    assert_eq!(seen(&json!([]), VIEW, &[]), (true, vec![]));
    assert_eq!(seen(&json!([]), 0, &[]), (false, vec![]));
    let denied = json!([overwrite(GUILD, 0, 0, VIEW)]);
    assert_eq!(seen(&denied, VIEW, &[]), (false, vec![]));
    let allowed = json!([overwrite(GUILD, 0, VIEW, 0)]);
    assert_eq!(seen(&allowed, 0, &[]), (true, vec![]));
    // An administrator passes over every overwrite.
    assert_eq!(seen(&denied, ADMIN, &[]), (true, vec![]));
}

#[test]
fn a_role_views_as_a_member_who_holds_it_alone_does() {
    let private = overwrite(GUILD, 0, 0, VIEW);
    let roles = [
        ("701", 0),
        ("702", VIEW),
        ("703", ADMIN),
        ("704", 0),
        ("705", VIEW),
    ];
    // Without an overwrite, what a role grants is all it takes.
    let ids = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>();
    assert_eq!(
        seen(&json!([]), 0, &roles),
        (false, ids(&["702", "703", "705"]))
    );
    // The overwrite of `@everyone` takes away what a role grants, and an
    // overwrite of the role gives it back. One of a member is no role's.
    let laid = json!([
        private,
        overwrite("704", 0, VIEW, 0),
        overwrite("701", 1, VIEW, 0)
    ]);
    assert_eq!(seen(&laid, VIEW, &roles), (false, ids(&["703", "704"])));
    // A role kept out is not among the viewers where everyone else views.
    let kept_out = json!([overwrite("701", 0, 0, VIEW), overwrite("703", 0, 0, VIEW)]);
    assert_eq!(
        seen(&kept_out, VIEW, &roles),
        (true, ids(&["702", "703", "704", "705"]))
    );
}

#[test]
fn every_role_of_the_server_is_kept_whether_or_not_it_views_the_channel() {
    let overwrites = json!([overwrite("702", 0, 0, VIEW)]);
    let listed = [role(GUILD, VIEW), role("701", 0), role("702", 0)];
    let viewers = read(
        &channel(&overwrites),
        &server(&listed),
        &onboarding(&[], &[]),
    )
    .unwrap();
    let ids =
        |roles: &[Role]| -> Vec<String> { roles.iter().map(|role| role.id().to_owned()).collect() };
    assert_eq!(ids(viewers.roles()), ["701"]);
    assert_eq!(ids(viewers.server_roles()), [GUILD, "701", "702"]);
    assert_eq!(viewers.server_roles()[2].name(), "role 702");
}

#[test]
fn a_member_let_in_alone_and_the_owner_are_named() {
    let overwrites = json!([
        overwrite("9", 1, VIEW, 0),
        overwrite("10", 1, 0, VIEW),
        overwrite("11", 1, 1 << 11, 0),
        overwrite("12", 1, VIEW | 1 << 11, 0),
        overwrite("701", 0, VIEW, 0),
    ]);
    let roles = server(&[role(GUILD, 0)]);
    let viewers = read(&channel(&overwrites), &roles, &onboarding(&[], &[])).unwrap();
    assert_eq!(viewers.members(), ["9", "12"]);
    assert_eq!(viewers.owner(), "1");
    let mut unowned = roles.clone();
    unowned.as_object_mut().unwrap().remove("owner_id");
    let error = read(&channel(&overwrites), &unowned, &onboarding(&[], &[])).unwrap_err();
    assert_eq!(error.reason(), Kind::Refused);
    let unnamed = channel(&json!([overwrite("someone", 1, VIEW, 0)]));
    let error = read(&unnamed, &roles, &onboarding(&[], &[])).unwrap_err();
    assert_eq!(error.reason(), Kind::Refused);
}

#[test]
fn the_onboarding_says_what_whoever_joins_may_take() {
    let roles = server(&[role(GUILD, 0), role("701", VIEW), role("702", 0)]);
    let with = |onboarding: &Json| read(&channel(&json!([])), &roles, onboarding).unwrap();
    let handed = |viewers: &Viewers| {
        let ids = viewers
            .roles_on_joining()
            .map(|role| role.id().to_owned())
            .collect::<Vec<_>>();
        (viewers.shown_on_joining(), ids)
    };
    let quiet = with(&onboarding(&["223"], &[(&["224"], &[])]));
    assert!(quiet.onboards());
    assert_eq!(handed(&quiet), (false, vec![]));
    let default = with(&onboarding(&["223", "222"], &[]));
    assert_eq!(handed(&default), (true, vec![]));
    let chosen = with(&onboarding(&[], &[(&[], &[]), (&["222"], &[])]));
    assert_eq!(handed(&chosen), (true, vec![]));
    // A role it gives that does not view the channel changes nothing.
    let given = with(&onboarding(&[], &[(&[], &["702"]), (&[], &["9", "701"])]));
    assert_eq!(handed(&given), (false, vec!["701".to_owned()]));
    let mut off = onboarding(&["222"], &[]);
    off["enabled"] = json!(false);
    let off = with(&off);
    assert!(!off.onboards());
    assert!(off.shown_on_joining());
}

#[test]
fn viewers_that_are_not_all_told_are_refused() {
    let open = channel(&json!([]));
    let roles = server(&[role(GUILD, 0)]);
    let quiet = onboarding(&[], &[(&[], &[])]);
    assert!(read(&open, &roles, &quiet).is_ok());
    let without = |whole: &Json, name: &str| {
        let mut part = whole.clone();
        part.as_object_mut().unwrap().remove(name).unwrap();
        part
    };
    let set = |whole: &Json, name: &str, value: Json| {
        let mut other = whole.clone();
        other[name] = value;
        other
    };
    let mut unsaid = quiet.clone();
    unsaid["prompts"][1]["options"][0] = json!({ "channel_ids": [] });
    let mut unlisted = quiet.clone();
    unlisted["prompts"][1]["options"][0] = json!({ "role_ids": [] });
    let refused = Kind::Refused;
    for (channel, server, onboarding, kind) in [
        (&set(&open, "id", json!("223")), &roles, &quiet, refused),
        (
            &set(&open, "guild_id", json!("601")),
            &roles,
            &quiet,
            Kind::BadId,
        ),
        (&without(&open, "guild_id"), &roles, &quiet, Kind::BadId),
        (
            &set(&open, "type", json!(11)),
            &roles,
            &quiet,
            Kind::Unsupported,
        ),
        (&open, &set(&roles, "id", json!("601")), &quiet, refused),
        (&open, &server(&[role("701", 0)]), &quiet, refused),
        (&open, &without(&roles, "roles"), &quiet, refused),
        (
            &open,
            &server(&[role(GUILD, 0), json!({ "id": "701" })]),
            &quiet,
            refused,
        ),
        (
            &open,
            &roles,
            &set(&quiet, "guild_id", json!("601")),
            refused,
        ),
        (&open, &roles, &without(&quiet, "enabled"), refused),
        (
            &open,
            &roles,
            &without(&quiet, "default_channel_ids"),
            refused,
        ),
        (
            &open,
            &roles,
            &set(&quiet, "default_channel_ids", json!({})),
            refused,
        ),
        (
            &open,
            &roles,
            &set(&quiet, "default_channel_ids", json!([222])),
            refused,
        ),
        (&open, &roles, &without(&quiet, "prompts"), refused),
        (&open, &roles, &set(&quiet, "prompts", json!([{}])), refused),
        (&open, &roles, &unsaid, refused),
        (&open, &roles, &unlisted, refused),
    ] {
        let error = read(channel, server, onboarding).unwrap_err();
        assert_eq!(error.reason(), kind, "{channel} {server} {onboarding}");
        assert_eq!(error.vendor(), Some(Vendor::Discord));
    }
    let missing = response(403, &[], r#"{"message":"Missing Access","code":50001}"#);
    let said = |body: &Json| response(200, &[], body.to_string());
    let error = discord()
        .read_viewers(GUILD, [&said(&open), &said(&roles), &missing])
        .unwrap_err();
    assert_eq!(
        (error.reason(), error.status()),
        (Kind::AuthFailed, Some(403))
    );
}

#[test]
fn overwrites_or_roles_written_as_no_list_are_refused_not_read_as_none() {
    let roles = server(&[role(GUILD, 0)]);
    let quiet = onboarding(&[], &[]);
    // A channel Discord writes with no overwrites has none: of a server
    // whose `@everyone` views nothing, nobody but its owner views it.
    let mut bare = channel(&json!([]));
    bare.as_object_mut()
        .unwrap()
        .remove("permission_overwrites");
    let viewers = read(&bare, &roles, &quiet).unwrap();
    assert!(!viewers.everyone());
    assert!(viewers.roles().is_empty() && viewers.members().is_empty());
    // Overwrites read as none would judge a channel that lets members or
    // roles in as one nobody views, and roles read as none would leave out
    // every role that views it.
    for (overwrites, listed) in no_lists(&overwrite("9", 1, VIEW, 0))
        .into_iter()
        .zip(no_lists(&role(GUILD, VIEW)))
    {
        let mut garbled = roles.clone();
        garbled["roles"] = listed;
        for (channel, server) in [
            (&channel(&overwrites), &roles),
            (&channel(&json!([])), &garbled),
        ] {
            let error = read(channel, server, &quiet).unwrap_err();
            assert_eq!(
                (error.reason(), error.status()),
                (Kind::Refused, Some(200)),
                "{channel} {server}"
            );
        }
    }
}
