use lunarlight_testkit::exchange::response;
use serde_json::{Value as Json, json};

use super::*;
use crate::testing::{discord, no_lists, slack};
use crate::vendor::Vendor;

const BOT: &str = "9";
const GUILD: &str = "600";
const MANAGE: u64 = 1 << 28;
const ADMIN: u64 = 1 << 3;

fn bot() -> Account {
    Account::kept(Vendor::Discord, BOT).unwrap()
}

fn now() -> Timestamp {
    "2027-01-15T08:00:00Z".parse().unwrap()
}

fn role(id: &str, position: i64, permissions: u64) -> Json {
    json!({
        "id": id, "name": id, "permissions": permissions.to_string(),
        "position": position, "mentionable": false, "managed": false,
    })
}

fn made(role: &Json) -> Role {
    let body = response(200, &[], role.to_string());
    discord().read_role(&body).unwrap()
}

/// The server of `owner`, whose `@everyone` grants `everyone`, with the
/// roles `701` to `703` at the positions 1 to 3, `702` granting `granted`.
fn server(owner: &str, everyone: u64, granted: u64) -> Json {
    json!({ "id": GUILD, "owner_id": owner, "roles": [
        role(GUILD, 0, everyone), role("701", 1, 0), role("702", 2, granted), role("703", 3, 0),
    ] })
}

fn read(server: &Json, member: &Json) -> Result<Standing, Error> {
    let answer = |body: &Json| response(200, &[], body.to_string());
    discord().read_standing(&bot(), GUILD, [&answer(server), &answer(member)], now())
}

/// Which of the server's roles `standing` gives.
fn given(standing: &Standing) -> Vec<String> {
    [
        role(GUILD, 0, 0),
        role("701", 1, 0),
        role("702", 2, 0),
        role("703", 3, 0),
    ]
    .iter()
    .map(made)
    .filter(|role| standing.gives(role))
    .map(|role| role.id().to_owned())
    .collect()
}

#[test]
fn a_bot_s_standing_is_asked_of_the_server_and_its_membership() {
    let urls: Vec<String> = discord()
        .standing(&bot(), GUILD)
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
            "https://discord.com/api/v10/guilds/600",
            "https://discord.com/api/v10/guilds/600/members/9",
        ]
    );
    let answer = response(200, &[], "{}");
    let kept = Account::kept(Vendor::Slack, "B1").unwrap();
    for (target, account, guild, kind) in [
        (slack(), kept.clone(), GUILD, Kind::Unsupported),
        (discord(), kept, GUILD, Kind::BadId),
        (discord(), bot(), "a server", Kind::BadId),
    ] {
        let error = target.standing(&account, guild).unwrap_err();
        assert_eq!(error.reason(), kind);
        let error = target
            .read_standing(&account, guild, [&answer, &answer], now())
            .unwrap_err();
        assert_eq!(error.reason(), kind);
    }
}

#[test]
fn a_bot_gives_the_roles_below_its_highest_where_it_manages_roles() {
    let member = json!({ "roles": ["701", "702"] });
    let standing = read(&server("1", 0, MANAGE), &member).unwrap();
    assert!(!standing.owner());
    assert_eq!(standing.highest(), 2);
    assert_eq!(standing.permissions().bits(), MANAGE);
    assert_eq!(given(&standing), ["701"]);
    // Without Manage Roles it gives none, whatever its position.
    let standing = read(&server("1", 0, 0), &member).unwrap();
    assert_eq!(given(&standing), [] as [&str; 0]);
    // An administrator manages roles, and stands where it stands.
    let standing = read(&server("1", 0, ADMIN), &member).unwrap();
    assert_eq!(standing.permissions().bits(), u64::MAX);
    assert_eq!(given(&standing), ["701"]);
    // A bot of no role stands at `@everyone`, above none.
    let standing = read(&server("1", MANAGE, 0), &json!({ "roles": [] })).unwrap();
    assert_eq!(standing.highest(), 0);
    assert_eq!(given(&standing), [] as [&str; 0]);
    // A role the server no longer lists raises it nowhere.
    let gone = json!({ "roles": ["701", "799"] });
    assert_eq!(read(&server("1", 0, 0), &gone).unwrap().highest(), 1);
}

#[test]
fn every_role_of_the_server_is_kept_as_it_was_described() {
    let member = json!({ "roles": ["701"] });
    let standing = read(&server("1", 0, MANAGE), &member).unwrap();
    let ids: Vec<&str> = standing.roles().iter().map(Role::id).collect();
    assert_eq!(ids, [GUILD, "701", "702", "703"]);
    assert_eq!(standing.roles()[2], made(&role("702", 2, MANAGE)));
    let given: Vec<&str> = standing
        .roles()
        .iter()
        .filter(|role| standing.gives(role))
        .map(Role::id)
        .collect();
    assert_eq!(given, [] as [&str; 0], "it holds no Manage Roles itself");
}

#[test]
fn the_owner_gives_every_role_that_may_be_given() {
    let standing = read(&server(BOT, 0, 0), &json!({ "roles": [] })).unwrap();
    assert!(standing.owner());
    assert_eq!(given(&standing), ["701", "702", "703"]);
    let mut managed = role("701", 1, 0);
    managed["managed"] = json!(true);
    assert!(!standing.gives(&made(&managed)));
}

#[test]
fn a_bot_timed_out_gives_none_until_its_timeout_is_over() {
    let until = |time: &str| json!({ "roles": ["702"], "communication_disabled_until": time });
    let later = until("2027-01-15T09:00:00+00:00");
    let standing = read(&server("1", 1 << 10, MANAGE), &later).unwrap();
    assert_eq!(standing.permissions().bits(), 1 << 10);
    let end: Timestamp = "2027-01-15T09:00:00Z".parse().unwrap();
    assert_eq!(standing.timed_out(), Some(end));
    assert_eq!(given(&standing), [] as [&str; 0]);
    let over = until("2027-01-15T08:00:00+00:00");
    let standing = read(&server("1", 0, MANAGE), &over).unwrap();
    assert_eq!(standing.timed_out(), None);
    assert_eq!(given(&standing), ["701"]);
    // Neither an administrator nor the owner is held back.
    let standing = read(&server("1", 0, ADMIN), &later).unwrap();
    assert_eq!(standing.permissions().bits(), u64::MAX);
    assert_eq!(standing.timed_out(), None);
    let standing = read(&server(BOT, 0, 0), &later).unwrap();
    assert_eq!(standing.permissions().bits(), u64::MAX);
    assert_eq!(standing.timed_out(), None);
}

#[test]
fn a_standing_that_is_not_all_told_is_refused() {
    let whole = server("1", 0, 0);
    let member = json!({ "roles": [] });
    let mut other = whole.clone();
    other["id"] = json!("601");
    let mut unnamed = whole.clone();
    unnamed["roles"][1] = json!({ "id": "701", "permissions": "0" });
    let mut faceless = whole.clone();
    faceless["roles"].as_array_mut().unwrap().remove(0);
    for (server, member) in [
        (&other, &member),
        (&unnamed, &member),
        (&faceless, &member),
        (&faceless, &json!({ "roles": ["701"] })),
        (&whole, &json!({})),
        (
            &whole,
            &json!({ "roles": [], "communication_disabled_until": 7 }),
        ),
    ] {
        let error = read(server, member).unwrap_err();
        assert_eq!(
            (error.reason(), error.status()),
            (Kind::Refused, Some(200)),
            "{server} {member}"
        );
    }
}

#[test]
fn roles_written_as_no_list_are_refused_not_read_as_none() {
    let whole = server("1", 0, MANAGE);
    let member = json!({ "roles": ["702"] });
    assert_eq!(read(&whole, &member).unwrap().highest(), 2);
    for (roles, held) in no_lists(&role(GUILD, 0, ADMIN))
        .into_iter()
        .zip(no_lists(&json!("702")))
    {
        let mut listed = whole.clone();
        listed["roles"] = roles;
        for (server, member) in [(&listed, &member), (&whole, &json!({ "roles": held }))] {
            let error = read(server, member).unwrap_err();
            assert_eq!(
                (error.reason(), error.status()),
                (Kind::Refused, Some(200)),
                "{server} {member}"
            );
        }
    }
}
