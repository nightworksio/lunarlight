//! `lunarlight_chat` writes any post for every vendor and reads any answer
//! without stopping the process.
//!
//! The first byte picks the target and whether the post has a key and a
//! link, the second how far its limits are lowered, and the third the
//! status of an answer; the rest is the title, the Markdown, the link and
//! the answer's body, parted by NUL. A post is cut into at least one
//! message and no more than its limits allow, or refused for a piece that
//! is never cut, for its count, or for its Markdown. Every message's
//! request is written, its body JSON within the vendor's bound of a whole
//! message, and each section of Slack, each embed and content of Discord,
//! within theirs. An answer is a message posted only for a `2xx`, with an
//! id of the vendor's shape, and a refusal with a wait only where it is one
//! to send again.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_chat::{
    Kind, Limits, MOST_CODE, MOST_DISCORD_CONTENT_CHARS, MOST_DISCORD_DESCRIPTION_CHARS,
    MOST_DISCORD_TITLE_CHARS, MOST_ID_BYTES, MOST_SLACK_BLOCKS, MOST_SLACK_SECTION_CHARS, Post,
    Posted, Statuses, Target, Vendor,
};
use lunarlight_http::{Headers, IdempotencyKey, Response};
use lunarlight_secret::Secret;
use serde_json::Value;

/// The statuses the third byte picks from.
const STATUSES: [u16; 12] = [200, 202, 204, 302, 400, 401, 403, 404, 410, 413, 429, 503];

/// Each way of each vendor, which the first byte picks from.
fn targets() -> [Target; 7] {
    let secret = |text: &str| Secret::new(text.to_owned());
    [
        Target::slack_webhook(secret("https://hooks.slack.com/x")).expect("an https URL"),
        Target::slack(secret("t"), "C1").expect("a channel"),
        Target::discord_webhook(secret("https://discord.com/api/webhooks/1/x"))
            .expect("an https URL"),
        Target::discord(secret("t"), "1").expect("a snowflake"),
        Target::teams_webhook(secret("https://h.example/x")).expect("an https URL"),
        Target::matrix("https://m.example", secret("t"), "!r:m.example").expect("a room"),
        Target::mastodon(
            "https://m.example",
            secret("t"),
            Statuses::new().warning("cw"),
        )
        .expect("a base"),
    ]
}

/// The id a vendor might answer each message with, for the requests of
/// the messages after it.
fn posted(vendor: Vendor) -> Option<Posted> {
    let id = match vendor {
        Vendor::Slack => "1503435956.000247",
        Vendor::Discord => "1566200000000000020",
        Vendor::Matrix => "$event:m.example",
        Vendor::Mastodon => "109372843234",
        _ => return None,
    };
    Some(Posted::kept(vendor, id).expect("an id of the vendor's shape"))
}

/// The length of the text of `value` as Slack and Discord count it.
fn chars(value: &Value) -> usize {
    value.as_str().map_or(0, |text| text.chars().count())
}

fuzz_target!(|data: &[u8]| {
    let [choice, lowered, status, rest @ ..] = data else {
        return;
    };
    let Ok(text) = std::str::from_utf8(rest) else {
        return;
    };
    let mut pieces = text.split('\0');
    let (title, markdown) = (
        pieces.next().unwrap_or_default(),
        pieces.next().unwrap_or_default(),
    );
    let (link, body) = (pieces.next(), pieces.next().unwrap_or_default());
    let targets = targets();
    let target = targets[usize::from(choice % 7)].clone();
    let vendor = target.vendor();
    // From each vendor's own bounds down to a few dozen, so that most posts
    // are cut and some cannot be.
    let lowered = usize::from(*lowered);
    let limits = if lowered < 128 {
        Limits::new()
    } else {
        Limits::new()
            .first(lowered)
            .rest(lowered)
            .message(lowered.saturating_mul(4))
            .parts(lowered % 12)
    };
    let target = target.limits(limits);

    if let Ok(post) = Post::new(title, markdown) {
        let post = match link {
            Some(link) if choice & 0x40 != 0 => post.clone().link(link).unwrap_or(post),
            _ => post,
        };
        let post = if choice & 0x80 != 0 {
            post.key(&IdempotencyKey::new("fuzz-key").expect("a key"))
        } else {
            post
        };
        match target.cut(&post) {
            Ok(thread) => {
                assert!(!thread.is_empty());
                assert!(thread.len() <= limits.most_parts());
                let answers: Vec<Posted> =
                    (0..thread.len()).filter_map(|_| posted(vendor)).collect();
                for index in 0..thread.len() {
                    let request = match target.request(&thread, index, &answers) {
                        Ok(request) => request,
                        Err(error) => {
                            assert!(
                                vendor == Vendor::Matrix && error.reason() == Kind::NoKey,
                                "{error:?}"
                            );
                            continue;
                        }
                    };
                    let sent: Value =
                        serde_json::from_slice(&request.body).expect("the body is JSON");
                    if let (
                        Some(most),
                        Vendor::Slack | Vendor::Discord | Vendor::Teams | Vendor::Matrix,
                    ) = (limits.most_message(), vendor)
                    {
                        assert!(
                            request.body.len() <= most,
                            "{} > {most}",
                            request.body.len()
                        );
                    }
                    match vendor {
                        Vendor::Slack => {
                            // A section holds the text or the link, each within
                            // the bound of its message's text.
                            let section = limits
                                .most_first()
                                .unwrap_or(MOST_SLACK_SECTION_CHARS)
                                .max(limits.most_rest().unwrap_or(MOST_SLACK_SECTION_CHARS));
                            let blocks = sent["blocks"].as_array().expect("blocks");
                            assert!(blocks.len() <= MOST_SLACK_BLOCKS);
                            for block in blocks.iter().filter(|block| block["type"] == "section") {
                                assert!((1..=section).contains(&chars(&block["text"]["text"])));
                            }
                        }
                        Vendor::Discord if index == 0 => {
                            let embed = &sent["embeds"][0];
                            let most = limits
                                .most_first()
                                .unwrap_or(MOST_DISCORD_DESCRIPTION_CHARS);
                            assert!(chars(&embed["title"]) <= MOST_DISCORD_TITLE_CHARS);
                            assert!(chars(&embed["description"]) <= most);
                            assert_eq!(sent["allowed_mentions"]["parse"], Value::Array(Vec::new()));
                        }
                        Vendor::Discord => {
                            let most = limits.most_rest().unwrap_or(MOST_DISCORD_CONTENT_CHARS);
                            assert!(chars(&sent["content"]) <= most);
                            assert_eq!(sent["allowed_mentions"]["parse"], Value::Array(Vec::new()));
                        }
                        _ => {}
                    }
                    // A webhook's URL is shown by its origin alone.
                    let shown = format!("{request:?}{request}");
                    assert!(!target.is_webhook() || !shown.contains("/x"), "{shown}");
                }
            }
            Err(error) => {
                assert!(
                    matches!(
                        error.reason(),
                        Kind::TooNarrow | Kind::TooManyParts | Kind::Markdown
                    ),
                    "{error:?}"
                );
            }
        }
    }

    let status = STATUSES[usize::from(*status) % STATUSES.len()];
    let mut headers = Headers::new();
    if choice & 0x20 != 0 {
        headers.add("Retry-After", "7".into());
    }
    match target.read(&Response::new(status, headers, body)) {
        Ok(posted) => {
            assert!((200..300).contains(&status));
            assert_eq!(posted.vendor(), vendor);
            if let Some(id) = posted.id() {
                assert!(!id.is_empty() && id.len() <= MOST_ID_BYTES);
                assert_eq!(
                    Posted::kept(vendor, id).as_ref().map(Posted::id),
                    Ok(Some(id))
                );
            }
        }
        Err(error) => {
            assert_eq!(error.status(), Some(status));
            if let Some(code) = error.code() {
                assert!(!code.is_empty() && code.len() <= MOST_CODE);
            }
            if error.retry_after().is_some() {
                assert!(error.transient());
            }
            let _ = (error.to_string(), format!("{error:?}"));
        }
    }
});
