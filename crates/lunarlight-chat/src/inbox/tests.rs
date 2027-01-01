use jiff::Timestamp;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_http::base::origin_of;
use lunarlight_http::percent;
use lunarlight_http::{Headers, Method};
use lunarlight_testkit::exchange::header;
use lunarlight_testkit::{StoppedClock, answered};
use lunarlight_webhook::{Key, Keys, verify};
use serde_json::{Value as Json, json};

use super::*;
use crate::{ANSWER_PARTS, MOST_DISCORD_CONTENT_CHARS, MOST_TEAMS_BOT_BYTES, Target};

/// Slack's published example of a signed slash command
/// (<https://docs.slack.dev/authentication/verifying-requests-from-slack>).
const SLACK_COMMAND: &str = "token=xyzz0WbapA4vBCDEFasx0q6G&team_id=T1DC2JH3J&team_domain=testteamnow&channel_id=G8PSS9T3V&channel_name=foobar&user_id=U2CERLKJA&user_name=roadrunner&command=%2Fwebhook-collect&text=&response_url=https%3A%2F%2Fhooks.slack.com%2Fcommands%2FT1DC2JH3J%2F397700885554%2F96rGlfmibIGlgcZRskXaIFfN&trigger_id=398738663015.47445629121.803a0bc887a14d10d2c447fce8b6703c";
const SLACK_SECRET: &str = "8f742231b10e8888abcd99yyyzzz85a5";
const SLACK_SIGNATURE: &str = "v0=a2114d57b48eac39b9ad189dd8316235a7b4a8d21a10bd27519666489c69b503";
const RESPONSE: &str =
    "https://hooks.slack.com/commands/T1DC2JH3J/397700885554/96rGlfmibIGlgcZRskXaIFfN";
const APPLICATION: &str = "1566100000000000001";
const SERVICE: &str = "https://smba.trafficmanager.net/emea/";
/// The bot the Bot Framework vectors' tokens are issued for.
const BOT: &str = "b07f0000-1111-2222-3333-444455556666";

/// Slack's example, verified as Slack signed it.
fn slack_verified() -> Verified {
    slack_signed(SLACK_COMMAND, SLACK_SIGNATURE, &Keys::from(slack_key()))
}

/// The secret Slack's example is signed with.
fn slack_key() -> Secret<String> {
    Secret::new(SLACK_SECRET.to_owned())
}

/// `body`, verified with `keys` as Slack signed it at its example's time
/// with `signature`.
fn slack_signed(body: &str, signature: &str, keys: &Keys) -> Verified {
    let headers = Headers::received([
        ("X-Slack-Request-Timestamp", "1531420618"),
        ("X-Slack-Signature", signature),
    ]);
    let clock = StoppedClock::at("2018-07-12T18:36:58Z".parse::<Timestamp>().unwrap());
    let crypto = RustCrypto::verifying();
    let checked = verify(
        &crypto,
        &vendors::SLACK,
        &headers,
        body.as_bytes(),
        keys,
        &clock,
    );
    answered(checked).unwrap().unwrap()
}

/// A homeserver's transaction, verified by the token it presents.
fn matrix_verified(body: &str) -> Verified {
    let headers = Headers::received([("Authorization", "Bearer hs-token")]);
    let keys = Keys::from(Secret::new("hs-token".to_owned()));
    let clock = StoppedClock::at("2027-01-15T08:00:00Z".parse::<Timestamp>().unwrap());
    let crypto = RustCrypto::verifying();
    let checked = verify(
        &crypto,
        &vendors::MATRIX_APPSERVICE,
        &headers,
        body.as_bytes(),
        &keys,
        &clock,
    );
    answered(checked).unwrap().unwrap()
}

/// The Matrix user the inbox of these tests is.
fn bot() -> matrix::Own {
    matrix::Own::Id("@bot:example.org".to_owned())
}

fn command(read: Option<Interaction>) -> Command {
    match read {
        Some(Interaction::Command(command)) => command,
        other => panic!("{other:?} is no command"),
    }
}

fn press(read: Option<Interaction>) -> Press {
    match read {
        Some(Interaction::Press(press)) => press,
        other => panic!("{other:?} is no press"),
    }
}

/// The one interaction Slack's delivery `body` asks, where it is read.
fn slack_one(body: &[u8]) -> Option<Interaction> {
    let mut read = slack::read(SLACK_HOOKS, body)?;
    assert_eq!(read.len(), 1, "{read:?}");
    read.pop()
}

fn form(fields: &[(&str, &str)]) -> Vec<u8> {
    let written: Vec<String> = fields
        .iter()
        .map(|(name, value)| {
            let name = percent::form(name.as_bytes());
            format!("{name}={}", percent::form(value.as_bytes()))
        })
        .collect();
    written.join("&").into_bytes()
}

/// The origin of the public cloud's Teams service.
fn public() -> String {
    origin_of(Cloud::Public.service()).unwrap()
}

#[test]
fn each_inbox_is_made_of_what_its_service_names() {
    assert_eq!(Inbox::slack().vendor(), Vendor::Slack);
    assert_eq!(
        Inbox::discord(APPLICATION).unwrap().vendor(),
        Vendor::Discord
    );
    for id in ["", "app", "12a4"] {
        assert_eq!(
            Inbox::discord(id).unwrap_err().reason(),
            Kind::BadId,
            "{id}"
        );
    }
    assert!(Inbox::matrix("!deploy", "@bot:example.org").is_ok());
    for prefix in [
        "",
        "!two words",
        "!".repeat(MOST_PREFIX_BYTES + 1).as_str(),
        "!x\u{7}",
    ] {
        let error = Inbox::matrix(prefix, "@bot:example.org").unwrap_err();
        assert_eq!(error.reason(), Kind::BadCommand, "{prefix:?}");
    }
    for own in ["", "bot", "@bot", "@:example.org", "@bot:"] {
        let error = Inbox::matrix("!deploy", own).unwrap_err();
        assert_eq!(error.reason(), Kind::BadId, "{own}");
    }
    assert_eq!(
        Inbox::teams("app id", Cloud::Public).unwrap_err().reason(),
        Kind::BadId
    );
    assert_eq!(
        Inbox::teams("", Cloud::Public).unwrap_err().reason(),
        Kind::BadId
    );
    assert_eq!(
        Inbox::discord(APPLICATION)
            .unwrap()
            .at("https://proxy.example")
            .unwrap_err()
            .reason(),
        Kind::Unsupported
    );
    assert_eq!(
        Inbox::slack()
            .at("ftp://proxy.example")
            .unwrap_err()
            .reason(),
        Kind::BadUrl
    );
}

#[test]
fn each_service_is_checked_under_its_own_scheme_or_rules() {
    assert_eq!(
        Inbox::slack().scheme().map(|scheme| scheme.name()),
        Some("slack")
    );
    let discord = Inbox::discord(APPLICATION).unwrap();
    assert_eq!(
        discord.scheme().map(|scheme| scheme.name()),
        Some("discord")
    );
    let matrix = Inbox::matrix("!deploy", "@bot:example.org").unwrap();
    assert_eq!(
        matrix.scheme().map(|scheme| scheme.name()),
        Some("matrix_appservice")
    );
    let (verifier, headers, keys) = (RustCrypto::verifying(), Headers::new(), JwkSet::default());
    let clock = StoppedClock::at("2027-01-15T08:00:00Z".parse::<Timestamp>().unwrap());
    assert!(
        Inbox::slack()
            .check_token(&verifier, &headers, &keys, &clock)
            .is_none()
    );
    assert!(
        matrix
            .check_token(&verifier, &headers, &keys, &clock)
            .is_none()
    );
    let teams = Inbox::teams(BOT, Cloud::Public).unwrap();
    assert!(teams.scheme().is_none());
    // A delivery that carries no token is refused as the webhook refuses it.
    let checking = teams
        .check_token(&verifier, &headers, &keys, &clock)
        .unwrap();
    assert_eq!(
        answered(checking).unwrap().unwrap_err(),
        Refused::Missing {
            what: "authorization".to_owned(),
        }
    );
}

#[test]
fn a_slack_command_slack_signed_is_read() {
    let read = Inbox::slack()
        .read(
            Vouched::Delivery(&slack_verified()),
            SLACK_COMMAND.as_bytes(),
        )
        .unwrap();
    assert_eq!(read.len(), 1);
    let command = command(read.into_iter().next());
    assert_eq!(command.name(), Some("/webhook-collect"));
    assert_eq!(command.text(), "");
    assert_eq!(
        (command.place(), command.user()),
        ("G8PSS9T3V", "U2CERLKJA")
    );
    assert_eq!(command.reply().vendor(), Vendor::Slack);
    let shown = format!("{command:?}");
    assert!(!shown.contains("96rGlfmibIGlgcZRskXaIFfN"), "{shown}");
    // An inbox whose response URLs are at a proxy reads a command answered
    // there, and none answered at Slack's own.
    let proxied = Inbox::slack().at("https://hooks.proxy.example").unwrap();
    let there = SLACK_COMMAND.replace("hooks.slack.com", "hooks.proxy.example");
    // Slack's example, its response URL at the proxy, signed as Slack signs.
    let signature = "v0=30b8a88a60c993b87b15e6f3bf7d499dc61433a374f1d069bc3aa9f2243b06f3";
    let signed = slack_signed(&there, signature, &Keys::from(slack_key()));
    let read = proxied.read(Vouched::Delivery(&signed), there.as_bytes());
    assert_eq!(read.unwrap().len(), 1);
    let read = proxied.read(
        Vouched::Delivery(&slack_verified()),
        SLACK_COMMAND.as_bytes(),
    );
    assert_eq!(read.unwrap_err().reason(), Kind::Unread);
}

#[test]
fn a_delivery_vouches_for_the_body_it_was_checked_with_alone() {
    let slack = slack_verified();
    // The body is the one that was verified, and nothing else: one byte
    // more, or another delivery Slack signed, is vouched for by nothing.
    let longer = format!("{SLACK_COMMAND}&");
    let there = SLACK_COMMAND.replace("hooks.slack.com", "hooks.proxy.example");
    for body in [longer.as_str(), there.as_str(), ""] {
        let error = Inbox::slack()
            .read(Vouched::Delivery(&slack), body.as_bytes())
            .unwrap_err();
        assert_eq!(error.reason(), Kind::Unvouched, "{body}");
    }
    let body = r#"{"events":[]}"#;
    let matrix = matrix_verified(body);
    let mx = Inbox::matrix("!deploy", "@bot:example.org").unwrap();
    let error = mx
        .read(Vouched::Delivery(&matrix), br#"{"events":[{}]}"#)
        .unwrap_err();
    assert_eq!(error.reason(), Kind::Unvouched);
    assert!(mx.read(Vouched::Delivery(&matrix), body.as_bytes()).is_ok());
}

#[test]
fn a_keyed_inbox_reads_what_its_own_key_verified_alone() {
    let ours = Key::new(slack_key()).with_id("app-b");
    let theirs = Key::new(Secret::new("another app's secret".to_owned())).with_id("app-a");
    let keyed = |key: Key| {
        let keys: Keys = [key].into_iter().collect();
        slack_signed(SLACK_COMMAND, SLACK_SIGNATURE, &keys)
    };
    let inbox = Inbox::slack().keyed("app-b").unwrap();
    let read = inbox.read(Vouched::Delivery(&keyed(ours)), SLACK_COMMAND.as_bytes());
    assert_eq!(read.unwrap().len(), 1);
    // Verified with both apps' keys, the one that held is named.
    let both: Keys = [theirs, Key::new(slack_key()).with_id("app-b")]
        .into_iter()
        .collect();
    let read = inbox.read(
        Vouched::Delivery(&slack_signed(SLACK_COMMAND, SLACK_SIGNATURE, &both)),
        SLACK_COMMAND.as_bytes(),
    );
    assert_eq!(read.unwrap().len(), 1);
    // Another app's key, or one that names none, vouches for nothing here.
    let other = Inbox::slack().keyed("app-a").unwrap();
    let unnamed = slack_verified();
    for (inbox, verified) in [
        (&other, keyed(Key::new(slack_key()).with_id("app-b"))),
        (&inbox, unnamed),
    ] {
        let error = inbox
            .read(Vouched::Delivery(&verified), SLACK_COMMAND.as_bytes())
            .unwrap_err();
        assert_eq!(error.reason(), Kind::Unvouched);
    }
    // An inbox held to no key reads what any key verified.
    let read = Inbox::slack().read(
        Vouched::Delivery(&keyed(Key::new(slack_key()).with_id("app-b"))),
        SLACK_COMMAND.as_bytes(),
    );
    assert_eq!(read.unwrap().len(), 1);
    // It is kept as the inbox is moved to a proxy, or its Matrix user named.
    let proxied = inbox.clone().at("https://hooks.proxy.example").unwrap();
    assert_eq!(proxied.key.as_deref(), Some("app-b"));
    // A Teams bot's token is held to its bot, and names no key.
    let teams = Inbox::teams("b07f", Cloud::Public).unwrap().keyed("app-b");
    assert_eq!(teams.unwrap_err().reason(), Kind::Unsupported);
}

#[test]
fn a_delivery_vouched_for_by_another_scheme_is_not_read() {
    let slack = slack_verified();
    let body = r#"{"events":[]}"#;
    let matrix = matrix_verified(body);
    let discord = Inbox::discord(APPLICATION).unwrap();
    let mx = Inbox::matrix("!deploy", "@bot:example.org").unwrap();
    let teams = Inbox::teams("b07f", Cloud::Public).unwrap();
    for (inbox, vouched, body) in [
        (&discord, Vouched::Delivery(&slack), SLACK_COMMAND),
        (&mx, Vouched::Delivery(&slack), body),
        (&Inbox::slack(), Vouched::Delivery(&matrix), SLACK_COMMAND),
        (&teams, Vouched::Delivery(&slack), body),
    ] {
        let error = inbox.read(vouched, body.as_bytes()).unwrap_err();
        assert_eq!(error.reason(), Kind::Unvouched, "{:?}", inbox.vendor());
    }
    assert!(
        mx.read(Vouched::Delivery(&matrix), body.as_bytes())
            .unwrap()
            .is_empty()
    );
    // Another token that signs nothing is presented as the homeserver's
    // is, and names no id: its scheme tells it apart.
    let headers = Headers::received([("X-Gitlab-Token", "hs-token")]);
    let keys = Keys::from(Secret::new("hs-token".to_owned()));
    let clock = StoppedClock::at("2027-01-15T08:00:00Z".parse::<Timestamp>().unwrap());
    let crypto = RustCrypto::verifying();
    let checked = verify(
        &crypto,
        &vendors::GITLAB_TOKEN,
        &headers,
        body.as_bytes(),
        &keys,
        &clock,
    );
    let gitlab = answered(checked).unwrap().unwrap();
    assert_eq!((gitlab.proof(), gitlab.id()), (matrix.proof(), matrix.id()));
    let error = mx
        .read(Vouched::Delivery(&gitlab), body.as_bytes())
        .unwrap_err();
    assert_eq!(error.reason(), Kind::Unvouched);
}

#[test]
fn another_issuer_s_rules_are_the_framework_s_but_for_its_name() {
    for cloud in Cloud::ALL {
        let own = cloud.bot_framework().issuer();
        // Every rule is shown by its `Debug`, so the two are alike whole.
        assert_eq!(
            format!("{:?}", ruled(BOT, cloud, Some(own))),
            format!("{:?}", ruled(BOT, cloud, None))
        );
        let another = format!("{:?}", ruled(BOT, cloud, Some("https://relay.example")));
        assert!(!another.contains(own), "{another}");
    }
}

#[test]
fn an_inbox_of_another_issuer_takes_its_tokens_alone() {
    let body = activity().to_string();
    let made = |issuer: &str| Inbox::teams(BOT, Cloud::Public).unwrap().issued_by(issuer);
    let public = bot_framework_token(
        include_str!("../../../../vectors/webhook/bot-framework/accepted.json"),
        BotFramework::Public,
        BOT,
    );
    let government = bot_framework_token(
        include_str!("../../../../vectors/webhook/bot-framework/accepted-in-us-government.json"),
        BotFramework::UsGovernment,
        BOT,
    );
    let read = |inbox: &Inbox, token: &IdToken| {
        inbox
            .read(Vouched::Bot(token), body.as_bytes())
            .map(|read| read.len())
            .map_err(|error| error.reason())
    };
    let taking = made(government.issuer()).unwrap();
    assert_eq!(read(&taking, &public), Err(Kind::Unvouched));
    // The name is compared as it is written.
    for near in [
        "https://api.botframework.com/",
        "https://API.botframework.com",
    ] {
        let taking = made(near).unwrap();
        assert_eq!(read(&taking, &public), Err(Kind::Unvouched), "{near}");
    }
    // Where its services lie is asked of it as of any other.
    let same = made(public.issuer()).unwrap();
    assert_eq!(read(&same, &public), Ok(1));
    let moved = same.at("https://relay.example").unwrap();
    assert_eq!(read(&moved, &public), Err(Kind::Unvouched));
    // And it stays another issuer's wherever its services are.
    let moved = made(government.issuer()).unwrap().at(SERVICE).unwrap();
    assert_eq!(read(&moved, &public), Err(Kind::Unvouched));
    for none in [
        "",
        "a b",
        "https://relay.example\n",
        "https://r\u{e9}lay.example",
    ] {
        assert_eq!(made(none).unwrap_err().reason(), Kind::BadId, "{none:?}");
    }
    for other in [
        Inbox::slack(),
        Inbox::discord(APPLICATION).unwrap(),
        Inbox::matrix("!deploy", "@bot:example.org").unwrap(),
    ] {
        let refused = other.issued_by("https://relay.example").unwrap_err();
        assert_eq!(refused.reason(), Kind::Unsupported);
    }
}

/// The token of the Bot Framework vector `text` of `lunarlight-webhook`,
/// checked under the rules of `cloud` for the bot `app`.
fn bot_framework_token(text: &str, cloud: BotFramework, app: &str) -> IdToken {
    let vector: Json = serde_json::from_str(&text.replace("<>", "")).unwrap();
    let input = &vector["input"];
    let written = input["headers"][0][1].as_str().unwrap();
    let token = written.strip_prefix("Bearer ").unwrap();
    let set = input["bot_framework"]["jwks"].to_string();
    let keys = BotFramework::endorsed(set.as_bytes(), TEAMS_CHANNEL).unwrap();
    let verifier = RustCrypto::verifying().taking_rsa_from(lunarlight_openid::FEWEST_RSA_BITS);
    let clock = StoppedClock::at("2027-01-15T08:00:00Z".parse::<Timestamp>().unwrap());
    answered(cloud.rules(app).check(&verifier, token, &keys, &clock))
        .unwrap()
        .unwrap()
}

#[test]
fn a_token_checked_under_another_cloud_s_or_bot_s_rules_vouches_for_nothing() {
    let teams = Inbox::teams(BOT, Cloud::Public).unwrap();
    let body = activity().to_string();
    let accepted = bot_framework_token(
        include_str!("../../../../vectors/webhook/bot-framework/accepted.json"),
        BotFramework::Public,
        BOT,
    );
    assert!(teams.read(Vouched::Bot(&accepted), body.as_bytes()).is_ok());
    let government = bot_framework_token(
        include_str!("../../../../vectors/webhook/bot-framework/accepted-in-us-government.json"),
        BotFramework::UsGovernment,
        BOT,
    );
    let another_bot = bot_framework_token(
        include_str!("../../../../vectors/webhook/bot-framework/another-app.json"),
        BotFramework::Public,
        "b07f0000-9999-2222-3333-444455556666",
    );
    for token in [&government, &another_bot] {
        let error = teams
            .read(Vouched::Bot(token), body.as_bytes())
            .unwrap_err();
        assert_eq!(error.reason(), Kind::Unvouched, "{}", token.issuer());
    }
    // An inbox whose services are at a proxy takes no activity that names
    // the cloud's own, and one at the cloud's own origin takes it.
    let proxied = Inbox::teams(BOT, Cloud::Public).unwrap();
    let proxied = proxied.at("https://teams.proxy.example").unwrap();
    let error = proxied.read(Vouched::Bot(&accepted), body.as_bytes());
    assert_eq!(error.unwrap_err().reason(), Kind::Unvouched);
    let own = Inbox::teams(BOT, Cloud::Public)
        .unwrap()
        .at(&public())
        .unwrap();
    assert!(own.read(Vouched::Bot(&accepted), body.as_bytes()).is_ok());
}

#[test]
fn slack_s_forms_are_read_as_slack_posts_them() {
    assert!(matches!(
        slack_one(&form(&[("ssl_check", "1"), ("token", "x")])),
        Some(Interaction::Ping)
    ));
    let asked = command(slack_one(&form(&[
        ("command", "/deploy"),
        ("text", "  staging now "),
        ("channel_id", "C1"),
        ("user_id", "U1"),
        ("response_url", RESPONSE),
    ])));
    assert_eq!(
        (asked.name(), asked.text()),
        (Some("/deploy"), "staging now")
    );
    assert_eq!(asked.options(), []);
    assert_eq!(asked.option("anything"), None);
    for fields in [
        // A response URL that is not Slack's, or none.
        vec![
            ("command", "/d"),
            ("channel_id", "C1"),
            ("user_id", "U1"),
            ("response_url", "https://evil.example/commands/1"),
        ],
        vec![
            ("command", "/d"),
            ("channel_id", "C1"),
            ("user_id", "U1"),
            ("response_url", "https://hooks.slack.com.evil.example/x"),
        ],
        vec![
            ("command", "/d"),
            ("channel_id", "C1"),
            ("user_id", "U1"),
            ("response_url", "https://hooks.slack.com/"),
        ],
        vec![("command", "/d"), ("channel_id", "C1"), ("user_id", "U1")],
        // No channel, no member, no command.
        vec![
            ("command", "/d"),
            ("user_id", "U1"),
            ("response_url", RESPONSE),
        ],
        vec![
            ("command", "/d"),
            ("channel_id", "C1"),
            ("response_url", RESPONSE),
        ],
        vec![
            ("channel_id", "C1"),
            ("user_id", "U1"),
            ("response_url", RESPONSE),
        ],
        // A field named twice.
        vec![
            ("command", "/d"),
            ("command", "/e"),
            ("channel_id", "C1"),
            ("user_id", "U1"),
            ("response_url", RESPONSE),
        ],
    ] {
        assert!(slack_one(&form(&fields)).is_none(), "{fields:?}");
    }
}

#[test]
fn a_slack_press_is_read_from_its_payload() {
    let payload = json!({
        "type": "block_actions",
        "user": { "id": "U1" },
        "channel": { "id": "C1" },
        "container": { "type": "message", "message_ts": "1700000000.000100" },
        "response_url": "https://hooks.slack.com/actions/T1/2/abc",
        "actions": [{ "action_id": "subscribe", "value": "lunar", "type": "button" }],
    });
    let pressed = press(slack_one(&form(&[(
        "payload",
        payload.to_string().as_str(),
    )])));
    assert_eq!(pressed.action(), "subscribe");
    assert_eq!(pressed.value(), Some("lunar"));
    assert_eq!(pressed.message(), Some("1700000000.000100"));
    assert_eq!((pressed.place(), pressed.user()), ("C1", "U1"));
    let mut chosen = payload.clone();
    chosen["actions"] = json!([{ "action_id": "pick", "selected_option": { "value": "two" } }]);
    let pressed = press(slack_one(&form(&[(
        "payload",
        chosen.to_string().as_str(),
    )])));
    assert_eq!((pressed.action(), pressed.value()), ("pick", Some("two")));
    let dialog = json!({ "type": "view_submission" });
    assert!(matches!(
        slack_one(&form(&[("payload", dialog.to_string().as_str())])),
        Some(Interaction::Other)
    ));
    for unread in ["not json", r#"{"type":"block_actions","actions":[]}"#] {
        assert!(slack_one(&form(&[("payload", unread)])).is_none());
    }
    let mut elsewhere = payload;
    elsewhere["response_url"] = json!("https://evil.example/actions/1");
    assert!(slack_one(&form(&[("payload", elsewhere.to_string().as_str())])).is_none());
}

#[test]
fn a_matrix_transaction_gives_the_commands_its_messages_start_with() {
    let message = |id: &str, sender: &str, content: Json| {
        json!({
            "type": "m.room.message", "room_id": "!room:example.org", "event_id": id,
            "sender": sender, "content": content
        })
    };
    let body = json!({ "events": [
        message("$1", "@ann:example.org", json!({ "msgtype": "m.text", "body": "!deploy staging" })),
        message("$2", "@ann:example.org", json!({ "msgtype": "m.text", "body": "!deployx staging" })),
        message("$3", "@bot:example.org", json!({ "msgtype": "m.text", "body": "!deploy loop" })),
        message("$4", "@ann:example.org", json!({ "msgtype": "m.notice", "body": "!deploy notice" })),
        message("$5", "@ann:example.org", json!({
            "msgtype": "m.text", "body": "* !deploy fixed",
            "m.relates_to": { "rel_type": "m.replace", "event_id": "$1" }
        })),
        message("$6", "@ann:example.org", json!({
            "msgtype": "m.text", "body": "!deploy",
            "m.relates_to": { "rel_type": "m.thread", "event_id": "$root", "is_falling_back": true }
        })),
        { "type": "m.room.member", "room_id": "!room:example.org", "event_id": "$7", "sender": "@ann:example.org", "content": {} },
    ]});
    let read = matrix::read("!deploy", &bot(), body.to_string().as_bytes()).unwrap();
    let commands: Vec<Command> = read.into_iter().map(|one| command(Some(one))).collect();
    let said: Vec<(&str, &str)> = commands
        .iter()
        .map(|command| (command.text(), command.user()))
        .collect();
    assert_eq!(
        said,
        [("staging", "@ann:example.org"), ("", "@ann:example.org")]
    );
    assert_eq!(commands[0].name(), Some("!deploy"));
    assert_eq!(commands[0].place(), "!room:example.org");
    assert!(matches!(
        &commands[1].reply().to,
        To::Matrix { thread: Some(root), event, .. } if root == "$root" && event == "$6"
    ));
    assert!(matrix::read("!deploy", &bot(), b"{}").is_none());
    assert!(matrix::read("!deploy", &bot(), b"[").is_none());
}

/// A Teams activity: a message in a channel mentioning the bot.
fn activity() -> Json {
    json!({
        "type": "message",
        "id": "1700000000001",
        "channelId": "msteams",
        "serviceUrl": SERVICE,
        "from": { "id": "29:member" },
        "recipient": { "id": "28:bot", "name": "Release bot" },
        "conversation": { "id": "19:abc@thread.tacv2;messageid=1699999999999", "conversationType": "channel" },
        "text": "<at>Release bot</at> latest lunar",
        "entities": [{ "type": "mention", "text": "<at>Release bot</at>", "mentioned": { "id": "28:bot" } }]
    })
}

#[test]
fn a_teams_activity_is_taken_only_from_the_service_its_token_names() {
    let origin = &public();
    let body = activity().to_string();
    for vouched in [None, Some("https://smba.trafficmanager.net/amer/")] {
        let error = teams::read(origin, vouched, body.as_bytes()).unwrap_err();
        assert_eq!(error.reason(), Kind::Unvouched, "{vouched:?}");
    }
    let mut elsewhere = activity();
    elsewhere["serviceUrl"] = json!("https://smba.trafficmanager.net.evil.example/");
    let error = teams::read(
        origin,
        Some("https://smba.trafficmanager.net.evil.example/"),
        elsewhere.to_string().as_bytes(),
    )
    .unwrap_err();
    assert_eq!(error.reason(), Kind::Unvouched);
    let mut skype = activity();
    skype["channelId"] = json!("skype");
    let error = teams::read(origin, Some(SERVICE), skype.to_string().as_bytes()).unwrap_err();
    assert_eq!(error.reason(), Kind::Unread);
    for missing in ["id", "conversation", "recipient", "from"] {
        let mut without = activity();
        without.as_object_mut().unwrap().remove(missing);
        let error = teams::read(origin, Some(SERVICE), without.to_string().as_bytes()).unwrap_err();
        assert_eq!(error.reason(), Kind::Unread, "{missing}");
    }
}

#[test]
fn a_teams_activity_names_its_own_id_whatever_its_reply_goes_to() {
    let origin = &public();
    let read = |body: &Json| teams::read(origin, Some(SERVICE), body.to_string().as_bytes());
    let asked = command(read(&activity()).ok());
    assert_eq!(asked.activity(), Some("1700000000001"));
    let mut body = activity();
    body["type"] = json!("invoke");
    body["id"] = json!("f:1700000000002");
    body["name"] = json!("adaptiveCard/action");
    body["replyToId"] = json!("1700000000001");
    body["value"] = json!({ "action": { "type": "Action.Execute", "verb": "go" } });
    let pressed = press(read(&body).ok());
    assert_eq!(pressed.activity(), Some("f:1700000000002"));
    assert_eq!(pressed.message(), Some("1700000000001"));
    let slack = press(slack_one(&form(&[(
        "payload",
        &json!({
            "type": "block_actions", "user": { "id": "U1" }, "channel": { "id": "C1" },
            "response_url": RESPONSE, "actions": [{ "action_id": "a" }]
        })
        .to_string(),
    )])));
    assert_eq!(slack.activity(), None);
    // The press is answered where the command is, and nowhere else.
    assert_eq!(pressed.reply(), asked.reply());
    assert_ne!(pressed.reply(), slack.reply());
    assert_eq!(slack.reply(), &slack.reply().clone());
}

#[test]
fn the_keys_kept_are_those_endorsed_for_teams() {
    let key = |id: &str, channels: &[&str]| {
        json!({
            "kty": "RSA", "kid": id, "use": "sig", "e": "AQAB",
            "n": "ofgWCuLjybRlzo0tZWJjNiuSfb4p4fAkd_wWJcyQoTbji9k0l8W26mPddxHmfHQp-Vaw-4qPCJrcS2mJPMEzP1Pt0Bm4d4QlL-yRT-SFd2lZS-pCgNMsD1W_YpRPEwOWvG6b32690r2jZ47soMZo9wGzjb_7OMg0LOL-bSf63kpaSHSXndS5z5rexMdbBYUsLA9e-KXBdQOS-UTo7WTBEMa2R2CapHg665xsmtdVMTBQY4uDZlxvb3qCo5ZwKh9kG4LT6_I5IhlJH7aGhyxXFvUK-DWNmoudF8NAco9_h9iaGNj8q2ethFkMLs91kzk2PAcDTW9gb54h4FRWyuXpoQ",
            "endorsements": channels
        })
    };
    let set = json!({ "keys": [key("teams", &["msteams", "skype"]), key("web", &["webchat"])] });
    let teams = Inbox::teams("b07f", Cloud::Public).unwrap();
    let kept = teams.endorsed(set.to_string().as_bytes()).unwrap();
    assert!(kept.find("teams").is_some());
    assert!(kept.find("web").is_none());
    assert_eq!(teams.endorsed(b"[]").unwrap_err().reason(), Kind::Unread);
    assert_eq!(
        Inbox::slack().endorsed(b"{}").unwrap_err().reason(),
        Kind::Unsupported
    );
}

#[test]
fn each_delivery_is_answered_at_once_as_its_service_asks() {
    let discord = Inbox::discord(APPLICATION).unwrap();
    let asked = command(discord::read(
        APPLICATION,
        json!({
            "application_id": APPLICATION, "type": 2, "id": "1", "token": "t",
            "channel_id": "2", "user": { "id": "80351110224678913" }, "data": { "name": "ping" }
        })
        .to_string()
        .as_bytes(),
    ));
    let asked = [Interaction::Command(asked)];
    assert_eq!(
        discord
            .acknowledgement(&[Interaction::Ping], Seen::Asker, "")
            .as_deref(),
        Some(r#"{"type":1}"#)
    );
    assert_eq!(
        discord.acknowledgement(&asked, Seen::Asker, "").as_deref(),
        Some(r#"{"type":5,"data":{"flags":64}}"#)
    );
    assert_eq!(
        discord
            .acknowledgement(&asked, Seen::Everyone, "")
            .as_deref(),
        Some(r#"{"type":5}"#)
    );
    assert_eq!(
        discord.acknowledgement(&[Interaction::Other], Seen::Asker, ""),
        None
    );
    assert_eq!(
        Inbox::slack()
            .acknowledgement(&asked, Seen::Asker, "")
            .as_deref(),
        Some("")
    );
    let matrix = Inbox::matrix("!deploy", "@bot:example.org").unwrap();
    assert_eq!(
        matrix.acknowledgement(&[], Seen::Asker, "").as_deref(),
        Some("{}")
    );
    let teams = Inbox::teams("b07f", Cloud::Public).unwrap();
    assert_eq!(
        teams.acknowledgement(&asked, Seen::Asker, "").as_deref(),
        Some("{}")
    );
    let mut body = activity();
    body["type"] = json!("invoke");
    body["name"] = json!("adaptiveCard/action");
    body["value"] = json!({ "action": { "type": "Action.Execute", "verb": "go" } });
    let pressed = teams::read(&public(), Some(SERVICE), body.to_string().as_bytes()).unwrap();
    assert_eq!(
        teams
            .acknowledgement(&[pressed], Seen::Asker, "On it")
            .as_deref(),
        Some(
            r#"{"statusCode":200,"type":"application/vnd.microsoft.activity.message","value":"On it"}"#
        )
    );
}

fn secret(text: &str) -> Secret<String> {
    Secret::new(text.to_owned())
}

#[test]
fn an_answer_to_slack_goes_to_the_response_url_with_no_token() {
    let asked = command(slack_one(&form(&[
        ("command", "/d"),
        ("channel_id", "C1"),
        ("user_id", "U1"),
        ("response_url", RESPONSE),
    ])));
    let target = Target::slack(secret("xoxb-hidden"), "C1").unwrap();
    let requests = target
        .answer(asked.reply(), "Latest release is ready", Seen::Asker)
        .unwrap();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request.method, Method::Post);
    assert_eq!(request.url.expose().as_str(), RESPONSE);
    assert!(!format!("{request:?}").contains("96rGlfmibIGlgcZRskXaIFfN"));
    assert_eq!(header(request, "authorization"), None);
    let body: Json = serde_json::from_slice(&request.body).unwrap();
    assert_eq!(
        body,
        json!({ "response_type": "ephemeral", "replace_original": false, "text": "Latest release is ready" })
    );
    let shared = target
        .answer(asked.reply(), "Ready", Seen::Everyone)
        .unwrap();
    let body: Json = serde_json::from_slice(&shared[0].body).unwrap();
    assert_eq!(body["response_type"], "in_channel");
    let discord = Target::discord(secret("hidden"), "222").unwrap();
    assert_eq!(
        discord
            .answer(asked.reply(), "x", Seen::Asker)
            .unwrap_err()
            .reason(),
        Kind::Unsupported
    );
}

#[test]
fn an_answer_to_discord_edits_the_deferred_word_then_follows_it() {
    let asked = command(discord::read(
        APPLICATION,
        json!({
            "application_id": APPLICATION, "type": 2, "id": "1", "token": "aW50.dG9r",
            "channel_id": "2", "user": { "id": "80351110224678913" }, "data": { "name": "ping" }
        })
        .to_string()
        .as_bytes(),
    ));
    let target = Target::discord(secret("hidden"), "222").unwrap();
    let narrow = "word ".repeat(MOST_DISCORD_CONTENT_CHARS / 5 + 1);
    let requests = target.answer(asked.reply(), &narrow, Seen::Asker).unwrap();
    assert_eq!(requests.len(), 2);
    let hook = format!("https://discord.com/api/v10/webhooks/{APPLICATION}/aW50.dG9r");
    assert_eq!(requests[0].method, Method::Patch);
    assert_eq!(
        requests[0].url.expose().as_str(),
        format!("{hook}/messages/@original")
    );
    assert_eq!(requests[1].method, Method::Post);
    assert_eq!(requests[1].url.expose().as_str(), hook);
    for request in &requests {
        assert_eq!(header(request, "authorization"), None);
        assert!(!format!("{request:?}").contains("dG9r"));
    }
    let first: Json = serde_json::from_slice(&requests[0].body).unwrap();
    assert_eq!(first["allowed_mentions"], json!({ "parse": [] }));
    assert_eq!(first.get("flags"), None);
    let later: Json = serde_json::from_slice(&requests[1].body).unwrap();
    assert_eq!(later["flags"], 64);
    let shared = target
        .answer(asked.reply(), &narrow, Seen::Everyone)
        .unwrap();
    let later: Json = serde_json::from_slice(&shared[1].body).unwrap();
    assert_eq!(later.get("flags"), None);
    // A webhook's target answers on Discord's own API.
    let hooked = Target::discord_webhook(secret("https://discord.com/api/webhooks/1/x")).unwrap();
    let answered = hooked.answer(asked.reply(), "Ready", Seen::Asker).unwrap();
    assert_eq!(
        answered[0].url.expose().as_str(),
        format!("{hook}/messages/@original")
    );
    let long = "word ".repeat(MOST_DISCORD_CONTENT_CHARS * ANSWER_PARTS / 5 + 1);
    assert_eq!(
        target
            .answer(asked.reply(), &long, Seen::Asker)
            .unwrap_err()
            .reason(),
        Kind::TooManyParts
    );
    // An answer of as many parts as one may have, five, each of the 2000
    // characters a message of Discord holds, is sent whole.
    let full = "x".repeat(2_000);
    let most = [full.as_str(); 5].join("\n\n");
    let sent = target.answer(asked.reply(), &most, Seen::Asker).unwrap();
    assert_eq!(sent.len(), 5);
}

#[test]
fn an_answer_to_matrix_is_a_notice_in_reply_sent_again_as_the_same() {
    let body = json!({ "events": [{
        "type": "m.room.message", "room_id": "!room:example.org", "event_id": "$cmd",
        "sender": "@ann:example.org",
        "content": {
            "msgtype": "m.text", "body": "!deploy",
            "m.relates_to": { "rel_type": "m.thread", "event_id": "$root" }
        }
    }]});
    let asked = command(
        matrix::read("!deploy", &bot(), body.to_string().as_bytes())
            .unwrap()
            .into_iter()
            .next(),
    );
    let target = Target::matrix("https://m.example", secret("hidden"), "!other:m.example").unwrap();
    let requests = target.answer(asked.reply(), "Ready", Seen::Asker).unwrap();
    let again = target.answer(asked.reply(), "Ready", Seen::Asker).unwrap();
    assert_eq!(requests[0].url.expose(), again[0].url.expose());
    let request = &requests[0];
    assert_eq!(request.method, Method::Put);
    assert!(request.repeatable);
    assert!(request.url.expose().starts_with(
        "https://m.example/_matrix/client/v3/rooms/%21room%3Aexample.org/send/m.room.message/"
    ));
    assert!(header(request, "authorization").is_some());
    let sent: Json = serde_json::from_slice(&request.body).unwrap();
    assert_eq!(sent["msgtype"], "m.notice");
    assert_eq!(sent["m.mentions"], json!({}));
    assert_eq!(
        sent["m.relates_to"],
        json!({
            "rel_type": "m.thread", "event_id": "$root", "is_falling_back": false,
            "m.in_reply_to": { "event_id": "$cmd" }
        })
    );
}

#[test]
fn an_answer_to_teams_carries_the_bot_s_token_to_its_own_origin_alone() {
    let origin = &public();
    let asked = command(Some(
        teams::read(origin, Some(SERVICE), activity().to_string().as_bytes()).unwrap(),
    ));
    let bot = Target::teams_bot(
        Cloud::Public.service(),
        secret("hidden"),
        "19:abc@thread.tacv2",
    )
    .unwrap();
    let requests = bot.answer(asked.reply(), "Ready", Seen::Asker).unwrap();
    assert_eq!(
        requests[0].url.expose().as_str(),
        "https://smba.trafficmanager.net/emea/v3/conversations/19%3Aabc%40thread.tacv2%3Bmessageid%3D1699999999999/activities/1700000000001"
    );
    let sent: Json = serde_json::from_slice(&requests[0].body).unwrap();
    assert_eq!(
        sent,
        json!({
            "type": "message",
            "attachments": [{
                "contentType": "application/vnd.microsoft.card.adaptive",
                "contentUrl": null,
                "content": {
                    "$schema": "http://adaptivecards.io/schemas/adaptive-card.json",
                    "type": "AdaptiveCard",
                    "version": "1.0",
                    "body": [{ "type": "TextBlock", "text": "Ready", "wrap": true }]
                }
            }],
            "replyToId": "1700000000001"
        })
    );
    let hooked = Target::teams_webhook(secret("https://h.example/x")).unwrap();
    let error = hooked.answer(asked.reply(), "Ready", Seen::Asker);
    assert_eq!(error.unwrap_err().reason(), Kind::Unsupported);
    let elsewhere = Target::teams_bot("https://bots.example", secret("hidden"), "19:abc").unwrap();
    assert_eq!(
        elsewhere
            .answer(asked.reply(), "Ready", Seen::Asker)
            .unwrap_err()
            .reason(),
        Kind::BadUrl
    );
}

#[test]
fn a_teams_answer_is_counted_in_bytes_of_utf_16() {
    let origin = &public();
    let asked = command(Some(
        teams::read(origin, Some(SERVICE), activity().to_string().as_bytes()).unwrap(),
    ));
    let bot = Target::teams_bot(
        Cloud::Public.service(),
        secret("hidden"),
        "19:abc@thread.tacv2",
    )
    .unwrap();
    // Over 40,000 units of UTF-16 fit in 80,000 units, but not in 80,000
    // bytes of UTF-16, so the answer is cut between its two paragraphs.
    let paragraph = "word ".repeat(4_200);
    let markdown = format!("{}\n\n{}", paragraph.trim_end(), paragraph.trim_end());
    assert!(markdown.encode_utf16().count() > 40_000);
    let requests = bot.answer(asked.reply(), &markdown, Seen::Asker).unwrap();
    assert_eq!(requests.len(), 2);
    for request in &requests {
        let body = std::str::from_utf8(&request.body).unwrap();
        assert!(body.encode_utf16().count() * 2 <= MOST_TEAMS_BOT_BYTES);
    }
}

#[test]
fn a_url_lies_under_a_base_past_a_slash_and_in_printable_ascii() {
    let base = "https://a.example";
    assert_eq!(under("https://a.example", base), Some(""));
    assert_eq!(under("https://a.example/x", base), Some("/x"));
    assert_eq!(under("https://a.example.evil/x", base), None);
    assert_eq!(under("https://a.examplex", base), None);
    assert_eq!(under("https://a.example/a b", base), None);
    assert_eq!(under("https://a.example/\u{e9}", base), None);
    assert_eq!(under("https://b.example/x", base), None);
}

mod answers;
mod discord_read;
mod fields;
mod lists;
mod refusal;
mod teams_read;
