use serde_json::json;

use super::*;
use crate::testing::{discord, mastodon, matrix, secret, sent, slack};

const MESSAGE: &str = "1566200000000000020";
const THREAD: &str = "1566200000000000030";
const SLACK_TS: &str = "1503435956.000247";
const EVENT: &str = "$event:m.example";

fn key(text: &str) -> IdempotencyKey {
    IdempotencyKey::new(text).unwrap()
}

fn teams() -> Target {
    Target::teams_bot(
        "https://smba.trafficmanager.net/teams/",
        secret("hidden"),
        "19:abc@thread.tacv2",
    )
    .unwrap()
}

#[test]
fn each_way_is_named() {
    let names: Vec<&str> = Noting::ALL.iter().map(|noting| noting.name()).collect();
    assert_eq!(names, ["in_thread", "in_thread_and_channel", "quoting"]);
}

#[test]
fn slack_notes_in_the_thread_and_the_channel_too_where_asked() {
    let message = Posted::kept(Vendor::Slack, SLACK_TS).unwrap();
    let (method, url, body) = sent(
        &slack()
            .note(&message, "Shipped", Noting::InThread, None)
            .unwrap(),
    );
    assert_eq!(method, Method::Post);
    assert_eq!(url, "https://slack.com/api/chat.postMessage");
    assert_eq!(body["thread_ts"], SLACK_TS);
    assert_eq!(body["text"], "Shipped");
    assert_eq!(body.get("reply_broadcast"), None);
    let (_, _, body) = sent(
        &slack()
            .note(&message, "Shipped", Noting::InThreadAndChannel, None)
            .unwrap(),
    );
    assert_eq!(body["reply_broadcast"], true);
    let error = slack()
        .note(&message, "Shipped", Noting::Quoting, None)
        .unwrap_err();
    assert_eq!(error.reason(), Kind::Unsupported);
}

#[test]
fn a_discord_bot_notes_in_the_thread_the_message_is_in_or_opened() {
    let opened = Posted::kept_in_thread(Vendor::Discord, MESSAGE, MESSAGE).unwrap();
    let request = discord()
        .note(&opened, "Shipped", Noting::InThread, Some(&key("note-1")))
        .unwrap();
    let (_, url, body) = sent(&request);
    assert_eq!(
        url,
        format!("https://discord.com/api/v10/channels/{MESSAGE}/messages")
    );
    assert_eq!(body["content"], "Shipped");
    assert_eq!(body["allowed_mentions"], json!({ "parse": [] }));
    assert_eq!(body["nonce"], "note-1");
    assert_eq!(body["enforce_nonce"], true);
    assert!(request.repeatable);
    let inside = Posted::kept_in_thread(Vendor::Discord, "1566200000000000031", THREAD).unwrap();
    let (_, url, _) = sent(
        &discord()
            .note(&inside, "Shipped", Noting::InThread, None)
            .unwrap(),
    );
    assert_eq!(
        url,
        format!("https://discord.com/api/v10/channels/{THREAD}/messages")
    );
    let forum = Target::discord_forum(secret("hidden"), "222").unwrap();
    let post = Posted::kept(Vendor::Discord, THREAD).unwrap();
    let (_, url, _) = sent(
        &forum
            .note(&post, "Shipped", Noting::InThread, None)
            .unwrap(),
    );
    assert_eq!(
        url,
        format!("https://discord.com/api/v10/channels/{THREAD}/messages")
    );
}

#[test]
fn a_discord_bot_quotes_a_message_in_its_own_channel() {
    let message = Posted::kept(Vendor::Discord, MESSAGE).unwrap();
    let (_, url, body) = sent(
        &discord()
            .note(&message, "Shipped", Noting::Quoting, None)
            .unwrap(),
    );
    assert_eq!(url, "https://discord.com/api/v10/channels/222/messages");
    assert_eq!(
        body["message_reference"],
        json!({ "message_id": MESSAGE, "fail_if_not_exists": false })
    );
    assert_eq!(body.get("nonce"), None);
    let error = discord()
        .note(&message, "Shipped", Noting::InThread, None)
        .unwrap_err();
    assert_eq!(error.reason(), Kind::Unthreaded);
    let error = discord()
        .note(&message, "Shipped", Noting::InThreadAndChannel, None)
        .unwrap_err();
    assert_eq!(error.reason(), Kind::Unsupported);
    let hook = Target::discord_webhook(secret("https://discord.com/api/webhooks/1/x")).unwrap();
    let error = hook
        .note(&message, "Shipped", Noting::InThread, None)
        .unwrap_err();
    assert_eq!(error.reason(), Kind::Unsupported);
}

#[test]
fn matrix_notes_in_the_thread_under_a_key_or_one_drawn_from_the_note() {
    let message = Posted::kept(Vendor::Matrix, EVENT).unwrap();
    let keyed = matrix()
        .note(&message, "Shipped", Noting::InThread, Some(&key("note 1")))
        .unwrap();
    let (method, url, body) = sent(&keyed);
    assert_eq!(method, Method::Put);
    assert!(url.ends_with("/send/m.room.message/note%201"), "{url}");
    assert!(keyed.repeatable);
    assert_eq!(body["msgtype"], "m.notice");
    assert_eq!(body["m.relates_to"]["rel_type"], "m.thread");
    assert_eq!(body["m.relates_to"]["event_id"], EVENT);
    assert_eq!(body["m.mentions"], json!({}));
    let drawn = |markdown: &str| {
        sent(
            &matrix()
                .note(&message, markdown, Noting::InThread, None)
                .unwrap(),
        )
        .1
    };
    assert_eq!(drawn("Shipped"), drawn("Shipped"));
    assert_ne!(drawn("Shipped"), drawn("Rolled back"));
    let (_, _, body) = sent(
        &matrix()
            .note(&message, "Shipped", Noting::Quoting, None)
            .unwrap(),
    );
    assert_eq!(
        body["m.relates_to"],
        json!({ "m.in_reply_to": { "event_id": EVENT } })
    );
}

#[test]
fn teams_replies_in_the_chain_and_mastodon_to_the_status() {
    let message = Posted::kept(Vendor::Teams, "1:abc").unwrap();
    let (_, url, body) = sent(
        &teams()
            .note(&message, "Shipped", Noting::InThread, None)
            .unwrap(),
    );
    assert_eq!(
        url,
        "https://smba.trafficmanager.net/teams/v3/conversations/19%3Aabc%40thread.tacv2/replyChains/1%3Aabc"
    );
    assert_eq!(body["type"], "message");
    let card = &body["attachments"][0]["content"];
    assert_eq!(card["type"], "AdaptiveCard");
    assert_eq!(card["body"][0]["text"], "Shipped");
    let status = Posted::kept(Vendor::Mastodon, "109372843234").unwrap();
    let request = mastodon()
        .note(&status, "Shipped", Noting::InThread, Some(&key("note-1")))
        .unwrap();
    let (_, url, body) = sent(&request);
    assert_eq!(url, "https://social.example/api/v1/statuses");
    assert_eq!(body["in_reply_to_id"], "109372843234");
    assert!(request.repeatable);
    let unkeyed = mastodon()
        .note(&status, "Shipped", Noting::InThread, None)
        .unwrap();
    assert_eq!(sent(&unkeyed).1, "https://social.example/api/v1/statuses");
    assert!(!unkeyed.repeatable, "a status sent twice is posted twice");
    let error = mastodon()
        .note(&status, "Shipped", Noting::Quoting, None)
        .unwrap_err();
    assert_eq!(error.reason(), Kind::Unsupported);
}

#[test]
fn a_teams_bot_in_a_reply_chain_already_notes_in_no_chain_of_its_own() {
    let chained = Target::teams_bot(
        "https://smba.trafficmanager.net/teams/",
        secret("hidden"),
        "19:abc@thread.tacv2;messageid=1700000000000",
    )
    .unwrap();
    let message = Posted::kept(Vendor::Teams, "1:abc").unwrap();
    let error = chained
        .note(&message, "Shipped", Noting::InThread, None)
        .unwrap_err();
    assert_eq!(error.reason(), Kind::Unsupported);
}

#[test]
fn a_note_is_one_message_ended_where_the_rest_was_cut_off() {
    let message = Posted::kept(Vendor::Slack, SLACK_TS).unwrap();
    let long = "word ".repeat(1000);
    let (_, _, body) = sent(
        &slack()
            .note(&message, &long, Noting::InThread, None)
            .unwrap(),
    );
    let text = body["text"].as_str().unwrap();
    assert!(text.ends_with('…'), "{text}");
    assert!(text.chars().count() <= crate::vendor::MOST_SLACK_SECTION_CHARS);
}

#[test]
fn a_note_about_another_vendor_s_message_is_refused() {
    let message = Posted::kept(Vendor::Slack, SLACK_TS).unwrap();
    let error = discord()
        .note(&message, "Shipped", Noting::Quoting, None)
        .unwrap_err();
    assert_eq!(error.reason(), Kind::BadId);
}

#[test]
fn an_empty_note_is_an_empty_message() {
    let message = Posted::kept(Vendor::Slack, SLACK_TS).unwrap();
    let (_, _, body) = sent(&slack().note(&message, "", Noting::InThread, None).unwrap());
    assert_eq!(body["text"], "");
}

#[test]
fn a_note_whose_first_piece_does_not_fit_its_message_is_too_narrow() {
    let message = Posted::kept(Vendor::Slack, SLACK_TS).unwrap();
    let narrow = slack().limits(crate::Limits::new().rest(1));
    let error = narrow
        .note(&message, "e\u{301}", Noting::InThread, None)
        .unwrap_err();
    assert_eq!(error.reason(), Kind::TooNarrow);
    // A piece of the text wider than its room is of no size the cut knows.
    assert_eq!(error.sizes(), None);
}

#[test]
fn a_note_is_held_to_its_whole_message_as_its_vendor_counts_one() {
    let message = Posted::kept(Vendor::Slack, SLACK_TS).unwrap();
    let long = "word ".repeat(100);
    // Slack counts the bytes of the request.
    let request = slack()
        .limits(crate::Limits::new().message(200))
        .note(&message, &long, Noting::InThread, None)
        .unwrap();
    let (_, _, body) = sent(&request);
    assert!(
        body["text"].as_str().unwrap().ends_with('\u{2026}'),
        "{body}"
    );
    assert!(request.body.len() <= 200, "{body}");
    // A Teams bot counts them as UTF-16, two bytes to a letter of ASCII.
    let chain = Posted::kept(Vendor::Teams, "1:abc").unwrap();
    let teams = |most: usize| {
        let (_, _, body) = sent(
            &teams()
                .limits(crate::Limits::new().message(most))
                .note(&chain, &long, Noting::InThread, None)
                .unwrap(),
        );
        body["attachments"][0]["content"]["body"][0]["text"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    assert_eq!(teams(4_000).trim_end(), long.trim_end());
    assert!(teams(1_500).ends_with('\u{2026}'));
    // Mastodon counts what a reader sees of the status, and none of the
    // request around it. A note is cut where it would not fit with `…`
    // after it, so the longest whole one is a character short of a status.
    let status = Posted::kept(Vendor::Mastodon, "109372843234").unwrap();
    let most = "a".repeat(crate::vendor::MOST_MASTODON_STATUS - 1);
    let (_, _, body) = sent(
        &mastodon()
            .note(&status, &most, Noting::InThread, None)
            .unwrap(),
    );
    assert_eq!(body["status"], most);
}

#[test]
fn a_note_of_nothing_whose_request_is_longer_than_a_message_is_too_narrow() {
    let message = Posted::kept(Vendor::Slack, SLACK_TS).unwrap();
    let error = slack()
        .limits(crate::Limits::new().message(10))
        .note(&message, "", Noting::InThread, None)
        .unwrap_err();
    assert_eq!(error.reason(), Kind::TooNarrow);
    // The error says how long the request is, and how long it may be.
    let whole = slack()
        .note(&message, "", Noting::InThread, None)
        .unwrap()
        .body
        .len();
    assert_eq!(error.sizes(), Some((whole, 10)));
    let fitting = slack().limits(crate::Limits::new().message(whole));
    assert!(fitting.note(&message, "", Noting::InThread, None).is_ok());
    let short = slack().limits(crate::Limits::new().message(whole - 1));
    let error = short
        .note(&message, "", Noting::InThread, None)
        .unwrap_err();
    assert_eq!(error.sizes(), Some((whole, whole - 1)));
}
