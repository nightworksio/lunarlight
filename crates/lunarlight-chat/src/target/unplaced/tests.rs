use lunarlight_gateway::discord::Effect;
use lunarlight_gateway::slack::Effect as SlackEffect;
use lunarlight_http::Request;
use lunarlight_testkit::exchange::{header, response};
use serde_json::json;

use super::*;
use crate::inbox::{Callback, Interaction, Reply, Seen, Syncing};
use crate::testing::{bodies, secret};
use crate::{Account, ArchiveAfter, Button, Noting, Post, Posted, Style, Written};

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

/// What Discord and Slack say a command's answer goes through.
fn asked(vendor: Vendor) -> Reply {
    let read = match vendor {
        Vendor::Discord => {
            let inbox = crate::Inbox::discord("1").unwrap();
            let body = r#"{"application_id":"1","type":2,"id":"2","token":"hidden","channel_id":"3","user":{"id":"4"},"data":{"name":"ping"}}"#;
            let effects = crate::testing::dispatched("INTERACTION_CREATE", body);
            let [Effect::Dispatch(dispatch)] = &effects[..] else {
                panic!("{effects:?} is no dispatch");
            };
            inbox.read_dispatch(dispatch).unwrap()
        }
        _ => {
            let payload = r#"{"command":"/ping","text":"","channel_id":"C1","user_id":"U1","response_url":"https://hooks.slack.com/commands/hidden"}"#;
            let effects = crate::testing::enveloped("slash_commands", payload);
            let [SlackEffect::Envelope(envelope)] = &effects[..] else {
                panic!("{effects:?} is no envelope");
            };
            crate::Inbox::slack().read_envelope(envelope).unwrap()
        }
    };
    match &read[..] {
        [Interaction::Command(command)] => command.reply().clone(),
        other => panic!("{other:?} is no command"),
    }
}

#[test]
fn an_app_with_no_token_answers_with_no_authorization() {
    for app in [Target::discord_unsigned(), Target::slack_unsigned()] {
        assert!(!app.is_signed() && !app.is_placed() && app.is_addressed());
        let reply = asked(app.vendor());
        let deploy = [Button::action("Deploy", "deploy", Style::Primary).unwrap()];
        let written = [Written::new("One"), Written::new("Two")];
        let mut sent = app.answer(&reply, "Done", Seen::Asker).unwrap();
        sent.extend(app.answer_with(&reply, "Up", Seen::Asker, &deploy).unwrap());
        sent.extend(
            app.answer_written(&reply, &written, Seen::Everyone)
                .unwrap(),
        );
        sent.extend(
            app.answer_written_with(&reply, &written, Seen::Asker, &deploy)
                .unwrap(),
        );
        if app.vendor() == Vendor::Discord {
            sent.push(app.callback(&reply, Callback::Defer(Seen::Asker)).unwrap());
        } else {
            let gathered = app.clone().gathering_sections().unwrap();
            sent.extend(
                gathered
                    .answer_written(&reply, &written, Seen::Asker)
                    .unwrap(),
            );
        }
        assert_eq!(sent.len(), 7);
        for request in &sent {
            assert_eq!(header(request, "authorization"), None);
            assert!(!format!("{request:?}{request}").contains("hidden"));
        }
        // It answers as one that holds a token does, which it never sends.
        let signed = app.clone().signed(secret("t")).unwrap();
        assert_eq!(
            signed.answer(&reply, "Done", Seen::Asker).unwrap(),
            app.answer(&reply, "Done", Seen::Asker).unwrap()
        );
    }
}

/// Why `asked` was refused.
fn kind<T: std::fmt::Debug>(asked: Result<T, Error>) -> Kind {
    asked.unwrap_err().reason()
}

/// What of `app` needs a token and a place alike for its vendor, each as it
/// was refused.
fn in_a_place(app: &Target) -> Vec<Kind> {
    let (vendor, placed, id) = match app.vendor() {
        Vendor::Discord => (Vendor::Discord, crate::testing::discord(), "20"),
        vendor => (vendor, crate::testing::slack(), "1503435956.000247"),
    };
    let post = Post::new("Up", "It is up.").unwrap();
    let thread = placed.cut(&post).unwrap();
    let posted = Posted::kept(vendor, id).unwrap();
    let account = Account::kept(vendor, if vendor == Vendor::Slack { "B1" } else { "7" }).unwrap();
    let key = lunarlight_http::IdempotencyKey::new("k").unwrap();
    vec![
        kind(app.cut(&post)),
        kind(app.request(&thread, 0, &[])),
        kind(app.request_keyed(&thread, 0, &[], &key)),
        kind(app.edit(&thread, 0, &posted)),
        kind(app.delete(&posted)),
        kind(app.pin(&posted)),
        kind(app.unpin(&posted)),
        kind(app.note(&posted, "x", Noting::InThread, None)),
        kind(app.note_written(&posted, "x", Noting::InThread, None)),
        kind(app.message(&posted)),
        kind(app.replies(&account, &posted, None)),
        kind(app.history(&account, None)),
        kind(app.pinned_messages(None)),
        kind(app.permalink(&posted)),
        kind(app.conversation()),
        kind(app.guild()),
        kind(app.pinned_posts("1")),
        kind(app.crosspost(&posted)),
    ]
}

#[test]
fn an_app_with_no_token_says_so_of_whatever_needs_one() {
    let app = Target::discord_unsigned();
    let account = Account::kept(Vendor::Discord, "7").unwrap();
    let given = discord().give_role("1", "2", "3").unwrap();
    for refused in [
        kind(app.whoami()),
        kind(app.register("1", &[], None)),
        kind(app.give_role("1", "2", "3")),
        kind(app.take_role("1", "2", "3")),
        kind(app.roles("1")),
        kind(app.create_role("1", "ops")),
        kind(app.reasoned(given, "x")),
        kind(app.standing(&account, "1")),
        kind(app.permissions(&account, "1")),
        kind(app.viewers("1")),
    ] {
        assert_eq!(refused, Kind::NoToken);
    }
    let slack = Target::slack_unsigned();
    let bot = Account::kept(Vendor::Slack, "B1").unwrap();
    assert_eq!(kind(slack.whoami()), Kind::NoToken);
    assert_eq!(kind(slack.app(&bot)), Kind::NoToken);
    for app in [app, slack] {
        for (at, refused) in in_a_place(&app).into_iter().enumerate() {
            assert_eq!(refused, Kind::NoToken, "{at} of {}", app.vendor());
        }
        // A token given, what is missing is the place.
        let signed = app.signed(secret("t")).unwrap();
        assert!(signed.is_signed() && !signed.is_placed());
        assert!(signed.whoami().is_ok());
        for (at, refused) in in_a_place(&signed).into_iter().enumerate() {
            assert_eq!(refused, Kind::Unsupported, "{at} of {}", signed.vendor());
        }
    }
    // A Teams bot not signed in writes each request for its caller to sign.
    let teams = Target::teams_bot_unsigned("https://smba.example", "19:a").unwrap();
    assert!(teams.cut(&Post::new("Up", "It is up.").unwrap()).is_ok());
}

#[test]
fn an_app_with_no_token_is_moved_and_signed_as_any_other() {
    let moved = Target::discord_unsigned()
        .at("https://proxy.example/api")
        .unwrap();
    assert!(!moved.is_signed());
    let reply = asked(Vendor::Discord);
    let sent = moved.answer(&reply, "Done", Seen::Asker).unwrap();
    assert!(url(&sent[0]).starts_with("https://proxy.example/api/webhooks/1/"));
    assert_eq!(
        Target::discord_unsigned().signed(secret("hidden")).unwrap(),
        discord()
    );
    assert_eq!(
        Target::slack_unsigned()
            .signed(secret("xoxb-hidden"))
            .unwrap(),
        slack()
    );
}
