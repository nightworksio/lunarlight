//! `lunarlight_chat` writes any post for every vendor and reads any answer
//! without stopping the process.
//!
//! The first byte picks the target, whether the post has a key and a link,
//! whether it mentions its vendor's people and groups, and one more named
//! by its link, and whether the target cuts it to one message; the second
//! how far its limits are lowered, and the third the status of an answer;
//! the rest is the title, the Markdown, the link, the answer's body and a
//! button's label, parted by NUL; a post given a label carries a link and
//! an action labelled by it. A post is cut into at least one message, one
//! alone where the target says so, and no more than its limits allow, or
//! refused for a piece that is never cut, for its count, for its Markdown,
//! for a mention, or for buttons its target does not show. Its first
//! message carries every button it was given. Discord's and Matrix's
//! messages, taken in order, ping exactly whom the post names, each once.
//! Every message's request is written, its body JSON within the vendor's
//! bound of a whole message, and each section of Slack, each embed and
//! content of Discord, within theirs; a Teams bot's counted as UTF-16, as
//! it is bounded. An answer is a message posted only for a `2xx`, with an
//! id of the vendor's shape, and a refusal with a wait only where it is
//! one to send again. What an ntfy topic answers, and a Gotify server with a
//! client's token, is read as its notices too. Where the target takes JSON,
//! the answer's body is sent as the caller's own, byte for byte, where it is
//! JSON a payload may be.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_chat::{
    Account, Button, Kind, Limits, MOST_CODE, MOST_DISCORD_CONTENT_CHARS,
    MOST_DISCORD_DESCRIPTION_CHARS, MOST_DISCORD_TITLE_CHARS, MOST_ID_BYTES, MOST_SLACK_BLOCKS,
    MOST_SLACK_SECTION_CHARS, Mention, Payload, Post, Posted, Statuses, Style, Target, Vendor,
};
use lunarlight_http::{Headers, IdempotencyKey, Response};
use lunarlight_secret::Secret;
use serde_json::Value;

/// The statuses the third byte picks from.
const STATUSES: [u16; 12] = [200, 202, 204, 302, 400, 401, 403, 404, 410, 413, 429, 503];

/// How many targets the first byte picks from.
const TARGETS: u8 = 17;
/// Where the Teams bot is among them.
const TEAMS_BOT: u8 = 7;

/// Each way of each vendor, which the first byte picks from.
fn targets() -> [Target; TARGETS as usize] {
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
        Target::teams_bot(
            "https://smba.example/teams",
            secret("t"),
            "19:c@thread.tacv2",
        )
        .expect("a service"),
        Target::ntfy("https://ntfy.example", secret("alerts"), None).expect("a topic"),
        Target::gotify("https://gotify.example", secret("t")).expect("a server"),
        Target::apprise("https://apprise.example", secret("k")).expect("a key"),
        Target::json_webhook(secret("https://h.example/x")).expect("an https URL"),
        Target::ntfy("https://ntfy.example", secret("alerts"), None)
            .and_then(|target| target.logged_in("ann", &secret("pw")))
            .and_then(|target| target.tags(&["warning"]))
            .expect("a topic, a login and a tag"),
        Target::gotify("https://gotify.example", secret("t"))
            .and_then(|target| target.reading_with(secret("c")))
            .expect("a server and a client"),
        Target::gotify_allowing_http("http://gotify.lan", secret("t"))
            .and_then(Target::plain_text)
            .expect("a server over plain http"),
        Target::json_webhook(secret("https://h.example/x"))
            .and_then(|target| target.signed(secret("t")))
            .expect("an https URL and a token"),
        Target::apprise_at(secret("https://a.example/x"))
            .and_then(|target| target.to_services(&[secret("slack://a/x/c")]))
            .expect("an https URL and a service"),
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

/// The people and the groups the post mentions where it mentions its
/// vendor's own, each of the shape the vendor writes.
fn mentions(vendor: Vendor) -> Vec<Mention> {
    match vendor {
        Vendor::Slack => vec![Mention::user("U0123ABCD"), Mention::role("S0456EFGH")],
        Vendor::Discord => vec![
            Mention::user("1566190000000000099"),
            Mention::role("1566190000000000001"),
        ],
        Vendor::Matrix => vec![Mention::user("@ann:m.example")],
        Vendor::Teams => {
            vec![Mention::user("8d9c3a51-2c0f-4b6e-9a1e-0f3b2c4d5e6f").named("Ann")]
        }
        _ => Vec::new(),
    }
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
    let label = pieces.next();
    let targets = targets();
    let target = targets[usize::from(choice % TARGETS)].clone();
    let bot = choice % TARGETS == TEAMS_BOT;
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
    let target = if choice & 0x10 != 0 {
        target.single()
    } else {
        target
    };
    let mentioned = choice & 0x08 != 0;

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
        let post = if mentioned {
            mentions(vendor).into_iter().fold(post, Post::mention)
        } else {
            post
        };
        let post = match link {
            Some(link) if choice & 0x04 != 0 => post.mention(Mention::role(link)),
            _ => post,
        };
        let buttons: Vec<Button> = label
            .into_iter()
            .flat_map(|label| {
                [
                    Button::link(label, "https://example.org/b"),
                    Button::action(label, "go", Style::Primary),
                ]
            })
            .filter_map(Result::ok)
            .collect();
        let post = buttons.iter().cloned().fold(post, Post::button);
        // Each is named once, however often the post names it.
        let named = |whom: fn(&Mention) -> bool| -> Vec<Value> {
            let mut named: Vec<Value> = Vec::new();
            for mention in post.mentions().iter().filter(|mention| whom(mention)) {
                let id = Value::String(mention.id().to_owned());
                if !named.contains(&id) {
                    named.push(id);
                }
            }
            named
        };
        let users = named(|mention| mention.whom() == lunarlight_chat::Whom::User);
        let roles = named(|mention| mention.whom() == lunarlight_chat::Whom::Role);
        match target.cut(&post) {
            Ok(thread) => {
                assert!(!thread.is_empty());
                assert!(thread.len() <= limits.most_parts());
                assert!(!target.is_single() || thread.len() == 1);
                let answers: Vec<Posted> =
                    (0..thread.len()).filter_map(|_| posted(vendor)).collect();
                let (mut pinged_users, mut pinged_roles) = (Vec::new(), Vec::new());
                let mut every = true;
                for index in 0..thread.len() {
                    let request = match target.request(&thread, index, &answers) {
                        Ok(request) => request,
                        Err(error) => {
                            assert!(
                                vendor == Vendor::Matrix && error.reason() == Kind::NoKey,
                                "{error:?}"
                            );
                            every = false;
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
                        // A Teams bot's message is bounded as UTF-16.
                        let size = if bot {
                            String::from_utf8_lossy(&request.body)
                                .encode_utf16()
                                .count()
                        } else {
                            request.body.len()
                        };
                        assert!(size <= most, "{size} > {most}");
                    }
                    // The first message carries every button, and no
                    // other message any.
                    let carried = match vendor {
                        Vendor::Slack => sent["blocks"]
                            .as_array()
                            .expect("blocks")
                            .iter()
                            .filter(|block| block["type"] == "actions")
                            .map(|block| block["elements"].as_array().map_or(0, Vec::len))
                            .sum(),
                        Vendor::Discord => sent["components"]
                            .as_array()
                            .or_else(|| sent["message"]["components"].as_array())
                            .into_iter()
                            .flatten()
                            .map(|row| row["components"].as_array().map_or(0, Vec::len))
                            .sum(),
                        Vendor::Teams => sent["attachments"][0]["content"]["actions"]
                            .as_array()
                            .map_or(0, Vec::len),
                        _ => 0,
                    };
                    let expected = if index == 0 { buttons.len() } else { 0 };
                    assert_eq!(carried, expected);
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
                            let allowed = &sent["allowed_mentions"];
                            assert_eq!(allowed["parse"], Value::Array(Vec::new()));
                            let pinged = |field: &str| {
                                allowed[field].as_array().cloned().unwrap_or_default()
                            };
                            pinged_users.extend(pinged("users"));
                            pinged_roles.extend(pinged("roles"));
                        }
                        Vendor::Matrix => {
                            pinged_users.extend(
                                sent["m.mentions"]["user_ids"]
                                    .as_array()
                                    .cloned()
                                    .unwrap_or_default(),
                            );
                        }
                        Vendor::Discord => {
                            let most = limits.most_rest().unwrap_or(MOST_DISCORD_CONTENT_CHARS);
                            assert!(chars(&sent["content"]) <= most);
                            let allowed = &sent["allowed_mentions"];
                            assert_eq!(allowed["parse"], Value::Array(Vec::new()));
                            let pinged = |field: &str| {
                                allowed[field].as_array().cloned().unwrap_or_default()
                            };
                            pinged_users.extend(pinged("users"));
                            pinged_roles.extend(pinged("roles"));
                        }
                        _ => {}
                    }
                    // A webhook's URL is shown by its origin alone.
                    let shown = format!("{request:?}{request}");
                    assert!(!target.is_webhook() || !shown.contains("/x"), "{shown}");
                }
                if every && matches!(vendor, Vendor::Discord | Vendor::Matrix) {
                    assert_eq!(pinged_users, users);
                    if vendor == Vendor::Discord {
                        assert_eq!(pinged_roles, roles);
                    }
                }
            }
            Err(error) => {
                assert!(
                    matches!(
                        error.reason(),
                        Kind::TooNarrow
                            | Kind::TooManyParts
                            | Kind::Markdown
                            | Kind::BadMention
                            | Kind::TooManyMentions
                    ) || (error.reason() == Kind::Unsupported
                        && !buttons.is_empty()
                        && (!vendor.shows_buttons() || vendor == Vendor::Teams)),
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
    let answer = Response::new(status, headers, body);
    if vendor == Vendor::Webhook
        && let Ok(payload) = Payload::written(body.to_owned())
    {
        let request = target.request_json(&payload).expect("it takes JSON");
        assert_eq!(request.body, body.as_bytes());
        assert!(!format!("{request:?}{request}").contains("/x"));
    }
    if vendor == Vendor::Gotify {
        // Only a server with a client's token reads its notices back.
        match target.read_history(&Account::of_server(), &answer) {
            Ok(page) => {
                assert!((200..300).contains(&status));
                assert!(
                    page.found()
                        .iter()
                        .all(|found| found.posted().id().is_some())
                );
            }
            Err(error) => assert!(
                error.status() == Some(status) || error.reason() == Kind::Unsupported,
                "{error:?}"
            ),
        }
    }
    if vendor == Vendor::Ntfy {
        // As many notices are found as lines hold one, each by an id of its
        // own shape, and none where the answer refuses.
        match target.read_history(&Account::of_topic(), &answer) {
            Ok(page) => {
                assert!((200..300).contains(&status));
                assert!(page.found().len() <= body.lines().count());
                assert!(
                    page.found()
                        .iter()
                        .all(|found| found.posted().id().is_some())
                );
            }
            Err(error) => assert_eq!(error.status(), Some(status)),
        }
    }
    match target.read(&answer) {
        Ok(posted) => {
            // An Apprise API that keeps no such key may say so by `204`.
            assert!((200..300).contains(&status));
            assert!(vendor != Vendor::Apprise || status != 204);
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
