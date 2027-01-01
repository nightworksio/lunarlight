use lunarlight_http::Request;
use lunarlight_testkit::exchange::{header, response};
use serde_json::json;

use super::*;
use crate::inbox::{Reply, Seen, Syncing};
use crate::testing::{bodies, secret};
use crate::{Account, ArchiveAfter, Kind, Noting, Post, Posted, Written};

fn slack() -> Target {
    Target::slack_unplaced(secret("xoxb-hidden")).unwrap()
}

fn discord() -> Target {
    Target::discord_unplaced(secret("hidden")).unwrap()
}

fn matrix() -> Target {
    Target::matrix_unplaced("https://m.example/", secret("hidden")).unwrap()
}

fn teams() -> Target {
    Target::teams_bot_unplaced("https://smba.example/teams", secret("hidden")).unwrap()
}

fn url(request: &Request) -> String {
    request.url.expose().to_string()
}

#[test]
fn a_bot_in_no_place_is_its_vendor_s_with_its_token_checked() {
    for (target, vendor) in [
        (slack(), Vendor::Slack),
        (discord(), Vendor::Discord),
        (matrix(), Vendor::Matrix),
        (teams(), Vendor::Teams),
    ] {
        assert_eq!(target.vendor(), vendor);
        assert!(!target.is_placed() && !target.is_webhook());
        assert!(target.is_signed() && target.is_addressed());
        assert!(!format!("{target:?}").contains("hidden"));
    }
    assert!(crate::testing::discord().is_placed());
    let broken = || secret("a\nb");
    for refused in [
        Target::slack_unplaced(broken()),
        Target::discord_unplaced(broken()),
        Target::matrix_unplaced("https://m.example", broken()),
        Target::teams_bot_unplaced("https://smba.example", broken()),
    ] {
        assert_eq!(refused.unwrap_err().reason(), Kind::BadToken);
    }
    for refused in [
        Target::matrix_unplaced("http://m.example", secret("t")),
        Target::teams_bot_unplaced("https://a@smba.example", secret("t")),
    ] {
        assert_eq!(refused.unwrap_err().reason(), Kind::BadUrl);
    }
}

#[test]
fn a_bot_in_no_place_does_what_needs_none() {
    let bot = discord();
    let given = bot.give_role("1", "2", "3").unwrap();
    assert_eq!(
        url(&given),
        "https://discord.com/api/v10/guilds/1/members/2/roles/3"
    );
    assert_eq!(
        header(&given, "authorization").as_deref(),
        Some("Bot hidden")
    );
    assert!(header(&given, "user-agent").is_some());
    assert!(bot.register("1", &[], None).is_ok());
    assert!(bot.roles("1").is_ok());
    let account = Account::kept(Vendor::Discord, "7").unwrap();
    let [server, member] = bot.standing(&account, "1").unwrap();
    assert!(url(&server).ends_with("/guilds/1"));
    assert!(url(&member).ends_with("/guilds/1/members/7"));
    let role = response(
        200,
        &[],
        r#"{"id":"3","name":"ops","permissions":"0","position":1,"mentionable":true,"managed":false}"#,
    );
    assert_eq!(bot.read_role(&role).unwrap().id(), "3");
    for (target, asked) in [
        (slack(), "https://slack.com/api/auth.test"),
        (discord(), "https://discord.com/api/v10/users/@me"),
        (
            matrix(),
            "https://m.example/_matrix/client/v3/account/whoami",
        ),
    ] {
        assert_eq!(url(&target.whoami().unwrap()), asked);
    }
    let asked = slack().in_team("T012").unwrap().whoami().unwrap();
    assert!(url(&asked).ends_with("?team_id=T012"));
    assert!(matrix().sync_joined(&Syncing::new()).is_ok());
}

#[test]
fn a_bot_in_no_place_answers_where_it_was_asked() {
    let reply = Reply::kept("!r:m.example", "$e", None).unwrap();
    let sent = matrix().answer(&reply, "Done", Seen::Asker).unwrap();
    assert!(url(&sent[0]).contains("/rooms/%21r%3Am.example/send/"));
    let written = [Written::new("Done")];
    let sent = matrix()
        .answer_written(&reply, &written, Seen::Asker)
        .unwrap();
    assert_eq!(bodies(&sent)[0]["body"], json!("Done"));
}

#[test]
fn a_bot_in_no_place_posts_and_reads_back_nothing() {
    let post = Post::new("Up", "It is up.").unwrap();
    for (target, vendor, id) in [
        (slack(), Vendor::Slack, "1503435956.000247"),
        (discord(), Vendor::Discord, "20"),
        (matrix(), Vendor::Matrix, "$e"),
        (teams(), Vendor::Teams, "17"),
    ] {
        let posted = Posted::kept(vendor, id).unwrap();
        let placed = match vendor {
            Vendor::Slack => crate::testing::slack(),
            Vendor::Discord => crate::testing::discord(),
            Vendor::Matrix => crate::testing::matrix(),
            _ => Target::teams_bot("https://smba.example", secret("t"), "19:a").unwrap(),
        };
        let thread = placed.cut(&post).unwrap();
        for refused in [
            target.cut(&post).map(|_| ()),
            target.request(&thread, 0, &[]).map(|_| ()),
            target.edit(&thread, 0, &posted).map(|_| ()),
            target.delete(&posted).map(|_| ()),
            target.pin(&posted).map(|_| ()),
            target
                .note(&posted, "x", Noting::InThread, None)
                .map(|_| ()),
        ] {
            let refused = refused.unwrap_err();
            assert_eq!(
                (refused.reason(), refused.vendor()),
                (Kind::Unsupported, Some(vendor))
            );
        }
    }
    for refused in [
        discord().forum(),
        discord().archive_after(ArchiveAfter::Day),
        discord().in_room("!r:m.example"),
        teams().threaded(),
    ] {
        assert_eq!(refused.unwrap_err().reason(), Kind::Unsupported);
    }
}

#[test]
fn a_bot_in_no_place_is_moved_signed_anew_and_given_a_room() {
    let moved = discord().at("https://proxy.example/api").unwrap();
    let moved = moved.signed(secret("another")).unwrap();
    let asked = moved.roles("1").unwrap();
    assert_eq!(url(&asked), "https://proxy.example/api/guilds/1/roles");
    assert_eq!(
        header(&asked, "authorization").as_deref(),
        Some("Bot another")
    );
    assert!(!moved.is_placed());
    let room = matrix().in_room("!r:m.example").unwrap();
    assert_eq!(
        room,
        Target::matrix("https://m.example", secret("hidden"), "!r:m.example").unwrap()
    );
}
