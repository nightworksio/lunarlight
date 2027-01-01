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
        .link("https://example.org/r?a=1")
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
                "text": "Release 2.0\n\nFirst _part_.\n\n<https://example.org/r?a=1>",
                "blocks": [
                    { "type": "header", "text": { "type": "plain_text", "text": "Release 2.0", "emoji": true } },
                    { "type": "section", "text": { "type": "mrkdwn", "verbatim": true, "text": "First _part_." } },
                    { "type": "section", "text": { "type": "mrkdwn", "verbatim": true, "text": "<https://example.org/r?a=1>" } },
                ],
                "unfurl_links": false,
                "unfurl_media": false,
            }),
            json!({
                "text": "Second part.",
                "blocks": [{ "type": "section", "text": { "type": "mrkdwn", "verbatim": true, "text": "Second part." } }],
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
                    "url": "https://example.org/r?a=1",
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
                { "type": "TextBlock", "text": "[https://example.org/r?a=1](https://example.org/r?a=1)", "wrap": true },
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
        "Release 2.0\n\nFirst part.\n\nhttps://example.org/r?a=1"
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
                "status": "Release 2.0\n\nFirst part.\n\nhttps://example.org/r?a=1",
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

const GUID: &str = "8d9c3a51-2c0f-4b6e-9a1e-0f3b2c4d5e6f";

/// The first message of `post` with the mentions `mentions`, cut for
/// `target`.
fn first_mentioning(target: &Target, mentions: &[crate::Mention]) -> Json {
    let post = mentions
        .iter()
        .fold(Post::new("t", "Hi @everyone").unwrap(), |post, mention| {
            post.mention(mention.clone())
        });
    bodies(target, &post, &Ids::default()).remove(0)
}

#[test]
fn a_slack_message_mentions_in_a_section_of_its_own() {
    use crate::Mention;
    let target = Target::slack_webhook(secret("https://hooks.slack.com/x")).unwrap();
    let body = first_mentioning(
        &target,
        &[Mention::user("U0123ABCD"), Mention::role("S0456EFGH")],
    );
    let blocks = body["blocks"].as_array().unwrap();
    assert_eq!(
        blocks.last().unwrap()["text"]["text"],
        "<@U0123ABCD> <!subteam^S0456EFGH>"
    );
    assert_eq!(
        body["text"],
        "t\n\nHi @everyone\n\n<@U0123ABCD> <!subteam^S0456EFGH>"
    );
}

#[test]
fn a_discord_message_pings_exactly_whom_it_names() {
    use crate::Mention;
    let target = Target::discord_webhook(secret("https://discord.com/api/webhooks/1/x"))
        .unwrap()
        .limits(Limits::new().first(14).rest(14));
    let post = Post::new("t", "Hi @everyone\n\nmore text here")
        .unwrap()
        .mention(Mention::user("123"))
        .mention(Mention::role("456"));
    let written = bodies(&target, &post, &Ids::default());
    assert_eq!(written[0]["content"], "<@123> <@&456>");
    assert_eq!(
        written[0]["allowed_mentions"],
        json!({ "parse": [], "users": ["123"], "roles": ["456"] })
    );
    assert_eq!(
        written[1].get("content").and_then(Json::as_str),
        Some("more text here")
    );
    assert_eq!(written[1]["allowed_mentions"], json!({ "parse": [] }));
    let roles = first_mentioning(&target, &[Mention::role("456")]);
    assert_eq!(
        roles["allowed_mentions"],
        json!({ "parse": [], "roles": ["456"] })
    );
    let nobody = first_mentioning(&target, &[]);
    assert_eq!(nobody.get("content"), None);
}

#[test]
fn a_matrix_message_mentions_by_pills_and_its_mentions() {
    use crate::Mention;
    let target = Target::matrix("https://m.example", secret("t"), "!r:m.example").unwrap();
    let body = first_mentioning(&target, &[Mention::user("@ann:example.org")]);
    assert_eq!(
        body["m.mentions"],
        json!({ "user_ids": ["@ann:example.org"] })
    );
    assert!(
        body["body"]
            .as_str()
            .unwrap()
            .ends_with("\n\n@ann:example.org")
    );
    assert!(body["formatted_body"].as_str().unwrap().ends_with(
        "\n<p><a href=\"https://matrix.to/#/@ann:example.org\">@ann:example.org</a></p>"
    ));
    let title_alone = bodies(
        &target,
        &Post::new("t", "")
            .unwrap()
            .mention(Mention::user("@ann:example.org")),
        &Ids::default(),
    );
    assert_eq!(title_alone[0]["body"], "t\n\n@ann:example.org");
    // Only the first message mentions anyone.
    let parted = bodies(
        &target.limits(Limits::new().first(60).rest(20)),
        &Post::new("t", "Hi there\n\nmore text here")
            .unwrap()
            .mention(Mention::user("@ann:example.org")),
        &Ids::default(),
    );
    let mentions = |body: &Json| body["body"].as_str().unwrap().ends_with("@ann:example.org");
    assert!(parted.len() > 1);
    assert!(mentions(&parted[0]));
    assert!(!parted[1..].iter().any(mentions));
}

#[test]
fn a_teams_message_mentions_by_its_entities() {
    use crate::Mention;
    let target = Target::teams_webhook(secret("https://h.example/x")).unwrap();
    let body = first_mentioning(&target, &[Mention::user(GUID).named("Ann Lee")]);
    let content = &body["attachments"][0]["content"];
    assert_eq!(
        content["body"].as_array().unwrap().last().unwrap()["text"],
        "<at>Ann Lee</at>"
    );
    assert_eq!(
        content["msteams"],
        json!({ "entities": [{
            "type": "mention",
            "text": "<at>Ann Lee</at>",
            "mentioned": { "id": GUID, "name": "Ann Lee" },
        }] })
    );
    let nobody = first_mentioning(&target, &[]);
    assert_eq!(nobody["attachments"][0]["content"].get("msteams"), None);
}

#[test]
fn an_ntfy_notice_is_its_topic_title_message_link_priority_and_tags() {
    let target = Target::ntfy("https://ntfy.sh", secret("alerts"), None)
        .unwrap()
        .priority(4)
        .unwrap()
        .tags(&["warning", "deploys"])
        .unwrap()
        .limits(Limits::new().message(40));
    let written = bodies(&target, &two_parts(), &Ids::default());
    assert_eq!(
        written,
        [
            json!({
                "topic": "alerts",
                "title": "Release 2.0",
                "message": "First part.\n\nhttps://example.org/r?a=1",
                "click": "https://example.org/r?a=1",
                "priority": 4,
                "tags": ["warning", "deploys"],
            }),
            json!({
                "topic": "alerts",
                "message": "Second part.",
                "priority": 4,
                "tags": ["warning", "deploys"],
            }),
        ]
    );
}

#[test]
fn a_gotify_notice_is_markdown_that_opens_its_link() {
    let target = Target::gotify("https://g.example", secret("t"))
        .unwrap()
        .limits(Limits::new().first(14));
    let written = bodies(&target, &two_parts(), &Ids::default());
    assert_eq!(
        written,
        [
            json!({
                "title": "Release 2.0",
                "message": "First *part*\\.\n\n<https://example.org/r?a=1>",
                "extras": {
                    "client::display": { "contentType": "text/markdown" },
                    "client::notification": { "click": { "url": "https://example.org/r?a=1" } },
                },
            }),
            json!({
                "message": "Second part\\.",
                "extras": { "client::display": { "contentType": "text/markdown" } },
            }),
        ]
    );
}

#[test]
fn a_gotify_notice_in_plain_text_has_no_marks_and_says_so() {
    let target = Target::gotify("https://g.example", secret("t")).unwrap();
    assert!(!target.is_plain_text());
    let target = target.plain_text().unwrap();
    assert!(target.is_plain_text());
    let post = Post::new("Up", "**It** is [up](https://e.org/a_b).")
        .unwrap()
        .link("https://e.org/r_1")
        .unwrap();
    let written = bodies(&target, &post, &Ids::default());
    assert_eq!(
        written,
        [json!({
            "title": "Up",
            "message": "It is up (https://e.org/a_b).\n\nhttps://e.org/r_1",
            "extras": {
                "client::display": { "contentType": "text/plain" },
                "client::notification": { "click": { "url": "https://e.org/r_1" } },
            },
        })]
    );
    // A profile is held to what the notice is written in.
    let plain = Vendor::Ntfy.profile().bullet("* ");
    assert!(target.cut_with(&post, &plain).is_ok());
    let refused = target.cut_with(&post, &Vendor::Gotify.profile());
    assert_eq!(refused.unwrap_err().reason(), crate::Kind::BadProfile);
    let refused = Target::ntfy("https://n.example", secret("t"), None)
        .unwrap()
        .plain_text();
    assert_eq!(refused.unwrap_err().reason(), crate::Kind::Unsupported);
}

#[test]
fn a_notice_of_no_text_says_its_title() {
    let post = Post::new("Up *again*", "").unwrap();
    for target in [
        Target::ntfy("https://ntfy.sh", secret("a"), None).unwrap(),
        Target::gotify("https://g.example", secret("t")).unwrap(),
    ] {
        let written = bodies(&target, &post, &Ids::default());
        assert_eq!(written.len(), 1);
        assert_eq!(written[0]["title"], "Up *again*");
        assert_ne!(written[0]["message"], "");
    }
    let ntfy = Target::ntfy("https://ntfy.sh", secret("a"), None).unwrap();
    assert_eq!(
        bodies(&ntfy, &post, &Ids::default())[0]["message"],
        "Up *again*"
    );
}

#[test]
fn an_ntfy_notice_is_cut_by_the_bytes_of_its_message() {
    let target = Target::ntfy("https://ntfy.sh", secret("a"), None).unwrap();
    let post = Post::new("t", &"word ".repeat(1_000)).unwrap();
    let thread = target.cut(&post).unwrap();
    assert_eq!(thread.len(), 2);
    for (index, part) in thread.parts.iter().enumerate() {
        assert!(notice(&thread.head, part, index == 0).len() <= crate::MOST_NTFY_MESSAGE_BYTES);
    }
}

#[test]
fn a_teams_bot_s_message_is_held_to_its_bytes_as_utf16() {
    let bot = Target::teams_bot("https://smba.example", secret("t"), "a").unwrap();
    assert_eq!(bot.most_message(), Some(crate::MOST_TEAMS_BOT_BYTES));
    let webhook = Target::teams_webhook(secret("https://h.example/x")).unwrap();
    assert_eq!(webhook.most_message(), Some(crate::MOST_TEAMS_BYTES));
    // Each `é` is two bytes in UTF-8 and in UTF-16 alike, and each `a` one
    // in UTF-8 and two in UTF-16: a bound between the two counts tells them
    // apart.
    let post = Post::new("t", &"a".repeat(600)).unwrap();
    let single = |target: Target, most: usize| {
        target
            .limits(Limits::new().message(most))
            .cut(&post)
            .map(|thread| thread.len())
    };
    let body = bodies(&bot, &post, &Ids::default())[0].to_string();
    let utf8 = body.len();
    let utf16 = body.encode_utf16().count() * 2;
    assert_eq!(single(bot.clone(), utf16), Ok(1));
    assert!(single(bot.clone(), utf8).unwrap() > 1);
    assert_eq!(single(webhook, utf8), Ok(1));
}

#[test]
fn a_card_shows_its_actions_after_its_body_and_names_its_version() {
    let actions = New::Array(vec![New::Object(vec![
        ("type", New::String("Action.OpenUrl")),
        ("title", New::String("Open")),
        ("url", New::String("https://example.org/")),
    ])]);
    let written: Json = serde_json::from_str(
        &card(vec![block("Text")], Some(actions), Vec::new(), "1.5").compact(),
    )
    .unwrap();
    assert_eq!(
        written,
        json!({
            "contentType": CARD,
            "contentUrl": null,
            "content": {
                "$schema": CARD_SCHEMA,
                "type": "AdaptiveCard",
                "version": "1.5",
                "body": [{ "type": "TextBlock", "text": "Text", "wrap": true }],
                "actions": [{ "type": "Action.OpenUrl", "title": "Open", "url": "https://example.org/" }],
            },
        })
    );
}

#[test]
fn a_text_cut_to_fit_keeps_each_grapheme_that_fits_whole_before_its_ellipsis() {
    // The ellipsis takes three bytes, so four leave room for one more.
    assert_eq!(escaped_within("abcdef", 4), "a\u{2026}");
    assert_eq!(escaped_within("abcdef", 5), "ab\u{2026}");
    assert_eq!(
        escaped_within("a\"cdef", 5),
        "a\u{2026}",
        "a quote escaped is two"
    );
    assert_eq!(escaped_within("abcdef", 6), "abcdef");
    assert_eq!(escaped_within("abcdef", 2), "");
}
