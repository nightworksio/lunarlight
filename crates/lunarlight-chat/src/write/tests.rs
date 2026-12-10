use lunarlight_secret::Secret;
use serde_json::{Value as Json, json};

use super::*;
use crate::{Limits, Post, Statuses, Thread};

fn secret(text: &str) -> Secret<String> {
    Secret::new(text.to_owned())
}

/// The body of each message of `post` cut for `target`, as JSON, each
/// naming `ids` where it is not the first.
fn bodies(target: &Target, post: &Post, ids: &Ids) -> Vec<Json> {
    let thread: Thread = target.cut(post).unwrap();
    thread
        .parts
        .iter()
        .enumerate()
        .map(|(index, part)| {
            let first = index == 0;
            let ids = if first { Ids::default() } else { ids.clone() };
            serde_json::from_str(&body(target, &thread.head, part, first, &ids)).unwrap()
        })
        .collect()
}

fn two_parts() -> Post {
    Post::new("Release 2.0", "First *part*.\n\nSecond part.")
        .unwrap()
        .link("https://example.org/r?a=1&b=2")
        .unwrap()
}

fn replies() -> Ids {
    Ids {
        root: Some("root".to_owned()),
        before: Some("before".to_owned()),
        key: Some("k".repeat(KEY_DIGITS)),
    }
}

#[test]
fn a_slack_message_is_blocks_with_the_text_a_notification_shows() {
    let target = Target::slack_webhook(secret("https://hooks.slack.com/x"))
        .unwrap()
        .limits(Limits::new().first(14).rest(40));
    let written = bodies(&target, &two_parts(), &Ids::default());
    assert_eq!(
        written,
        [
            json!({
                "text": "Release 2.0\n\nFirst _part_.\n\n<https://example.org/r?a=1&amp;b=2>",
                "blocks": [
                    { "type": "header", "text": { "type": "plain_text", "text": "Release 2.0", "emoji": true } },
                    { "type": "section", "text": { "type": "mrkdwn", "text": "First _part_." } },
                    { "type": "section", "text": { "type": "mrkdwn", "text": "<https://example.org/r?a=1&amp;b=2>" } },
                ],
                "unfurl_links": false,
                "unfurl_media": false,
            }),
            json!({
                "text": "Second part.",
                "blocks": [{ "type": "section", "text": { "type": "mrkdwn", "text": "Second part." } }],
                "unfurl_links": false,
                "unfurl_media": false,
            }),
        ]
    );
}

#[test]
fn a_slack_message_through_the_api_names_its_channel_and_its_thread() {
    let target = Target::slack(secret("t"), "C0123")
        .unwrap()
        .limits(Limits::new().first(14).rest(40));
    let written = bodies(&target, &two_parts(), &replies());
    assert_eq!(written[0]["channel"], "C0123");
    assert_eq!(written[0].get("thread_ts"), None);
    assert_eq!(written[1]["channel"], "C0123");
    assert_eq!(written[1]["thread_ts"], "root");
    let empty = bodies(&target, &Post::new("t", "").unwrap(), &Ids::default());
    assert_eq!(empty[0]["blocks"].as_array().unwrap().len(), 1);
}

#[test]
fn a_discord_message_is_an_embed_then_content_and_mentions_nobody() {
    let post = two_parts()
        .color(0xE3, 0x9A, 0x26)
        .time("2026-10-31T12:00:00Z".parse().unwrap());
    let target = Target::discord_webhook(secret("https://discord.com/api/webhooks/1/x"))
        .unwrap()
        .limits(Limits::new().first(14).rest(14));
    let written = bodies(&target, &post, &replies());
    assert_eq!(
        written,
        [
            json!({
                "embeds": [{
                    "title": "Release 2.0",
                    "description": "First *part*\\.",
                    "color": 14_916_134,
                    "timestamp": "2026-10-31T12:00:00Z",
                    "url": "https://example.org/r?a=1&b=2",
                }],
                "allowed_mentions": { "parse": [] },
            }),
            json!({ "content": "Second part\\.", "allowed_mentions": { "parse": [] } }),
        ]
    );
    let bot = Target::discord(secret("t"), "1").unwrap();
    let keyed = bodies(&bot, &Post::new("t", "").unwrap(), &Ids::default());
    assert_eq!(keyed[0].get("nonce"), None);
    let nonce = Ids {
        key: Some("0123456789abcdef0123456789abcdef".to_owned()),
        ..Ids::default()
    };
    let thread = bot.cut(&Post::new("t", "").unwrap()).unwrap();
    let body: Json =
        serde_json::from_str(&body(&bot, &thread.head, &thread.parts[0], true, &nonce)).unwrap();
    assert_eq!(body["nonce"], "0123456789abcdef012345678");
    assert_eq!(body["enforce_nonce"], true);
    assert_eq!(body["embeds"][0].get("description"), None);
}

#[test]
fn a_teams_message_is_one_adaptive_card() {
    let target = Target::teams_webhook(secret("https://h.example/x"))
        .unwrap()
        .limits(Limits::new().first(14).rest(14));
    let written = bodies(&target, &two_parts(), &Ids::default());
    let card = |body: Json| {
        json!({
            "type": "message",
            "attachments": [{
                "contentType": "application/vnd.microsoft.card.adaptive",
                "contentUrl": null,
                "content": {
                    "$schema": "http://adaptivecards.io/schemas/adaptive-card.json",
                    "type": "AdaptiveCard",
                    "version": "1.0",
                    "body": body,
                },
            }],
        })
    };
    assert_eq!(
        written,
        [
            card(json!([
                { "type": "TextBlock", "text": "Release 2\\.0", "size": "Large", "weight": "Bolder", "wrap": true },
                { "type": "TextBlock", "text": "First _part_\\.", "wrap": true },
                { "type": "TextBlock", "text": "[https://example.org/r?a=1&b=2](https://example.org/r?a=1&b=2)", "wrap": true },
            ])),
            card(json!([{ "type": "TextBlock", "text": "Second part\\.", "wrap": true }])),
        ]
    );
}

#[test]
fn a_matrix_message_carries_html_and_a_later_one_its_thread() {
    let target = Target::matrix("https://m.example", secret("t"), "!r:m.example")
        .unwrap()
        .limits(Limits::new().first(40).rest(40));
    let written = bodies(&target, &two_parts(), &replies());
    assert_eq!(written[0]["msgtype"], "m.text");
    assert_eq!(
        written[0]["body"],
        "Release 2.0\n\nFirst part.\n\nhttps://example.org/r?a=1&b=2"
    );
    assert_eq!(written[0]["format"], "org.matrix.custom.html");
    let html = written[0]["formatted_body"].as_str().unwrap();
    assert!(html.starts_with("<h4>Release 2.0</h4>\n"), "{html}");
    assert!(html.contains("<em>part</em>"), "{html}");
    assert_eq!(written[0]["m.mentions"], json!({}));
    assert_eq!(written[0].get("m.relates_to"), None);
    assert_eq!(written[1]["body"], "Second part.");
    assert_eq!(
        written[1]["m.relates_to"],
        json!({
            "rel_type": "m.thread",
            "event_id": "root",
            "is_falling_back": true,
            "m.in_reply_to": { "event_id": "before" },
        })
    );
}

#[test]
fn a_mastodon_status_is_plain_text_with_its_options() {
    let statuses = Statuses::new().language("en").unwrap().warning("notes");
    let target = Target::mastodon("https://m.example", secret("t"), statuses)
        .unwrap()
        .limits(Limits::new().first(14).rest(14));
    let written = bodies(&target, &two_parts(), &replies());
    assert_eq!(
        written,
        [
            json!({
                "status": "Release 2.0\n\nFirst part.\n\nhttps://example.org/r?a=1&b=2",
                "language": "en",
                "spoiler_text": "notes",
                "visibility": "public",
            }),
            json!({
                "status": "Second part.",
                "language": "en",
                "spoiler_text": "notes",
                "visibility": "public",
                "in_reply_to_id": "before",
            }),
        ]
    );
}

#[test]
fn a_mastodon_status_is_counted_as_mastodon_counts_it_at_least() {
    let statuses = Statuses::new().warning("cw");
    let target = Target::mastodon("https://m.example", secret("t"), statuses).unwrap();
    let thread = target
        .cut(
            &Post::new("T", "x https://a.example HTTP://B.EXAMPLE")
                .unwrap()
                .link("https://l.example")
                .unwrap(),
        )
        .unwrap();
    let part = &thread.parts[0];
    // "cw", then "T\n\nx https://a.example HTTP://B.EXAMPLE", two addresses
    // more, then "\n\n" and the link as 23.
    let text = 2 + 1 + 2 + 36 + 2 * 23 + 2 + 23;
    assert_eq!(counted(&target, &thread.head, part, true), text);
    assert_eq!(counted(&target, &thread.head, part, false), 2 + 36 + 2 * 23);
}
