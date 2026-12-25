use serde_json::json;

use super::*;
use crate::Limits;
use crate::testing::{discord, matrix, secret, sent, slack};

const MESSAGE: &str = "1566200000000000020";
const THREAD: &str = "1566200000000000030";
/// A line in Discord's markup that Markdown would escape once more.
const LINE: &str = "**Ann** approved <@80351110224678912>'s [release](https://example.org/r) \\*";

fn posted(id: &str) -> Posted {
    Posted::kept(Vendor::Discord, id).unwrap()
}

fn in_thread(id: &str, thread: &str) -> Posted {
    Posted::kept_in_thread(Vendor::Discord, id, thread).unwrap()
}

#[test]
fn a_written_line_is_posted_in_the_thread_as_it_is_and_pings_no_one() {
    let key = IdempotencyKey::new("line-1").unwrap();
    let opened = in_thread(MESSAGE, MESSAGE);
    let request = discord()
        .note_written(&opened, LINE, Noting::InThread, Some(&key))
        .unwrap();
    assert!(request.repeatable);
    assert_eq!(
        sent(&request),
        (
            Method::Post,
            format!("https://discord.com/api/v10/channels/{MESSAGE}/messages"),
            json!({
                "content": LINE,
                "allowed_mentions": { "parse": [] },
                "nonce": "line-1",
                "enforce_nonce": true,
            })
        )
    );
    assert_eq!(
        lunarlight_testkit::exchange::header(&request, "authorization").as_deref(),
        Some("Bot hidden")
    );
    // The same line read as Markdown is escaped, and says something else.
    let (_, _, noted) = sent(
        &discord()
            .note(&opened, LINE, Noting::InThread, None)
            .unwrap(),
    );
    assert_ne!(noted["content"], LINE);
    let inside = in_thread("1566200000000000031", THREAD);
    let unkeyed = discord()
        .note_written(&inside, LINE, Noting::InThread, None)
        .unwrap();
    assert!(!unkeyed.repeatable);
    let (_, url, body) = sent(&unkeyed);
    assert_eq!(
        url,
        format!("https://discord.com/api/v10/channels/{THREAD}/messages")
    );
    assert_eq!(body.get("nonce"), None);
    assert_eq!(body.get("message_reference"), None);
    let forum = Target::discord_forum(secret("hidden"), "222").unwrap();
    let (_, url, _) = sent(
        &forum
            .note_written(&posted(THREAD), LINE, Noting::InThread, None)
            .unwrap(),
    );
    assert_eq!(
        url,
        format!("https://discord.com/api/v10/channels/{THREAD}/messages")
    );
}

#[test]
fn a_written_line_replies_to_the_message_where_it_is() {
    let (_, url, body) = sent(
        &discord()
            .note_written(&posted(MESSAGE), LINE, Noting::Quoting, None)
            .unwrap(),
    );
    assert_eq!(url, "https://discord.com/api/v10/channels/222/messages");
    assert_eq!(
        body,
        json!({
            "content": LINE,
            "allowed_mentions": { "parse": [] },
            "message_reference": { "message_id": MESSAGE, "fail_if_not_exists": false },
        })
    );
    // A message posted into a thread is replied to there.
    let inside = in_thread("1566200000000000031", THREAD);
    let (_, url, body) = sent(
        &discord()
            .note_written(&inside, LINE, Noting::Quoting, None)
            .unwrap(),
    );
    assert_eq!(
        url,
        format!("https://discord.com/api/v10/channels/{THREAD}/messages")
    );
    assert_eq!(
        body["message_reference"]["message_id"],
        "1566200000000000031"
    );
    // One a thread was opened under is still in its channel.
    let opened = in_thread(MESSAGE, MESSAGE);
    let (_, url, _) = sent(
        &discord()
            .note_written(&opened, LINE, Noting::Quoting, None)
            .unwrap(),
    );
    assert_eq!(url, "https://discord.com/api/v10/channels/222/messages");
}

#[test]
fn what_no_discord_bot_says_so_is_refused() {
    let message = posted(MESSAGE);
    let refused = |target: &Target, message: &Posted, noting: Noting| {
        let error = target
            .note_written(message, LINE, noting, None)
            .unwrap_err();
        (error.reason(), error.vendor())
    };
    let discord_s = Some(Vendor::Discord);
    assert_eq!(
        refused(&discord(), &message, Noting::InThread),
        (Kind::Unthreaded, discord_s)
    );
    assert_eq!(
        refused(&discord(), &message, Noting::InThreadAndChannel),
        (Kind::Unsupported, discord_s)
    );
    let hook = Target::discord_webhook(secret("https://discord.com/api/webhooks/1/x")).unwrap();
    assert_eq!(
        refused(&hook, &message, Noting::Quoting),
        (Kind::Unsupported, discord_s)
    );
    let event = Posted::kept(Vendor::Matrix, "$event:m.example").unwrap();
    assert_eq!(
        refused(&matrix(), &event, Noting::Quoting),
        (Kind::Unsupported, Some(Vendor::Matrix))
    );
    let ts = Posted::kept(Vendor::Slack, "1503435956.000247").unwrap();
    assert_eq!(
        refused(&slack(), &ts, Noting::InThread),
        (Kind::Unsupported, Some(Vendor::Slack))
    );
    assert_eq!(
        refused(&discord(), &ts, Noting::Quoting),
        (Kind::BadId, discord_s)
    );
}

#[test]
fn a_written_line_is_never_cut_and_one_too_long_is_refused_with_its_sizes() {
    let message = posted(MESSAGE);
    let said = |target: &Target, line: &str| {
        target
            .note_written(&message, line, Noting::Quoting, None)
            .map_err(|error| (error.reason(), error.sizes()))
    };
    let most = MOST_DISCORD_CONTENT_CHARS;
    let whole = "\u{e9}".repeat(most);
    let request = said(&discord(), &whole).unwrap();
    assert_eq!(sent(&request).2["content"], whole.as_str());
    let over = most.saturating_add(1);
    assert_eq!(
        said(&discord(), &"\u{e9}".repeat(over)).unwrap_err(),
        (Kind::TooNarrow, Some((over, most)))
    );
    // The target's own bound of a later message's text holds the line.
    let narrow = discord().limits(Limits::new().rest(4));
    assert_eq!(
        sent(&said(&narrow, "\u{e9}\u{e9}\u{e9}\u{e9}").unwrap()).2["content"],
        "\u{e9}\u{e9}\u{e9}\u{e9}"
    );
    assert_eq!(
        said(&narrow, "\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}").unwrap_err(),
        (Kind::TooNarrow, Some((5, 4)))
    );
    // And its own bound of a whole message holds the request.
    let bytes = said(&discord(), LINE).unwrap().body.len();
    let fitting = discord().limits(Limits::new().message(bytes));
    assert_eq!(said(&fitting, LINE).unwrap().body.len(), bytes);
    let under = bytes.saturating_sub(1);
    let tight = discord().limits(Limits::new().message(under));
    assert_eq!(
        said(&tight, LINE).unwrap_err(),
        (Kind::TooNarrow, Some((bytes, under)))
    );
}
