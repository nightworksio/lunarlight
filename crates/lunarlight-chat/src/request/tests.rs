use lunarlight_http::IdempotencyKey;
use lunarlight_testkit::exchange::header;
use serde_json::Value as Json;

use super::*;
use crate::{Limits, Post, Statuses};

fn secret(text: &str) -> Secret<String> {
    Secret::new(text.to_owned())
}

fn post() -> Post {
    Post::new("t", "one\n\ntwo")
        .unwrap()
        .key(&IdempotencyKey::new("post-1").unwrap())
}

fn split(target: Target) -> Target {
    target.limits(Limits::new().first(3).rest(3))
}

#[test]
fn a_webhook_is_sent_to_its_url_which_is_shown_by_its_origin_alone() {
    let target = split(
        Target::slack_webhook(secret("https://hooks.slack.com/services/T/B/hidden")).unwrap(),
    );
    let thread = target.cut(&post()).unwrap();
    let request = target.request(&thread, 1, &[]).unwrap();
    assert_eq!(request.method, Method::Post);
    assert_eq!(
        request.url.expose().as_str(),
        "https://hooks.slack.com/services/T/B/hidden"
    );
    assert_eq!(
        request.url.redacted(),
        "https://hooks.slack.com[REDACTED:a URL the service led to]"
    );
    assert!(!format!("{request:?}{request}").contains("hidden"));
    assert_eq!(header(&request, "content-type").as_deref(), Some(JSON));
    assert_eq!(request.headers.iter().count(), 1);
    assert_eq!(request.most, Some(MOST_ANSWER_BYTES));
    assert!(!request.repeatable);
}

#[test]
fn a_discord_webhook_is_asked_to_wait_for_its_message() {
    for (url, sent) in [
        (
            "https://discord.com/api/webhooks/1/x",
            "https://discord.com/api/webhooks/1/x?wait=true",
        ),
        (
            "https://discord.com/api/webhooks/1/x?thread_id=2",
            "https://discord.com/api/webhooks/1/x?thread_id=2&wait=true",
        ),
    ] {
        let target = Target::discord_webhook(secret(url))
            .unwrap()
            .identified("Mine/1");
        let thread = target.cut(&post()).unwrap();
        let request = target.request(&thread, 0, &[]).unwrap();
        assert_eq!(request.url.expose().as_str(), sent);
        assert_eq!(
            request.url.redacted(),
            "https://discord.com[REDACTED:a URL the service led to]?wait=true"
                .replace("?wait", if url.contains('?') { "&wait" } else { "?wait" })
        );
        assert_eq!(header(&request, "user-agent").as_deref(), Some("Mine/1"));
        let body: Json = serde_json::from_slice(&request.body).unwrap();
        assert_eq!(body.get("nonce"), None);
    }
}

#[test]
fn a_discord_bot_posts_to_its_channel_with_a_nonce() {
    let target = Target::discord(secret("bot.token"), "1566184281406177531").unwrap();
    let thread = target.cut(&post()).unwrap();
    let request = target.request(&thread, 0, &[]).unwrap();
    assert_eq!(
        request.url.expose().as_str(),
        "https://discord.com/api/v10/channels/1566184281406177531/messages"
    );
    assert_eq!(
        header(&request, "authorization").as_deref(),
        Some("Bot bot.token")
    );
    assert!(header(&request, "user-agent").is_some_and(|agent| agent.starts_with("DiscordBot (")));
    assert!(request.repeatable);
    assert!(!format!("{request:?}").contains("bot.token"));
    let unkeyed = target.cut(&Post::new("t", "").unwrap()).unwrap();
    assert!(!target.request(&unkeyed, 0, &[]).unwrap().repeatable);
}

#[test]
fn a_slack_reply_is_in_the_thread_of_the_first_message() {
    let target = split(Target::slack(secret("xoxb-1"), "C1").unwrap());
    let thread = target.cut(&post()).unwrap();
    assert_eq!(thread.len(), 2);
    let first = target.request(&thread, 0, &[]).unwrap();
    assert_eq!(
        first.url.expose().as_str(),
        "https://slack.com/api/chat.postMessage"
    );
    assert_eq!(
        header(&first, "authorization").as_deref(),
        Some("Bearer xoxb-1")
    );
    let posted = [Posted::kept(Vendor::Slack, "1503435956.000247").unwrap()];
    let second = target.request(&thread, 1, &posted).unwrap();
    let body: Json = serde_json::from_slice(&second.body).unwrap();
    assert_eq!(body["thread_ts"], "1503435956.000247");
    assert_eq!(
        target.request(&thread, 1, &[]).unwrap_err().reason(),
        Kind::Unthreaded
    );
    let other = [Posted::kept(Vendor::Discord, "1").unwrap()];
    assert_eq!(
        target.request(&thread, 1, &other).unwrap_err().reason(),
        Kind::Unthreaded
    );
}

#[test]
fn a_matrix_message_is_put_under_its_transaction_in_its_thread() {
    let target = Target::matrix("https://m.example", secret("syt"), "!r:m.example")
        .unwrap()
        .limits(Limits::new().first(20).rest(20));
    let thread = target.cut(&post()).unwrap();
    let first = target.request(&thread, 0, &[]).unwrap();
    assert_eq!(first.method, Method::Put);
    let url = first.url.expose().to_string();
    let prefix = "https://m.example/_matrix/client/v3/rooms/%21r%3Am.example/send/m.room.message/";
    assert!(url.starts_with(prefix), "{url}");
    assert_eq!(url.len(), prefix.len() + 32);
    assert!(first.repeatable);
    let posted = [Posted::kept(Vendor::Matrix, "$root").unwrap()];
    let second = target.request(&thread, 1, &posted).unwrap();
    assert_ne!(second.url.expose().as_str(), url);
    let body: Json = serde_json::from_slice(&second.body).unwrap();
    assert_eq!(body["m.relates_to"]["event_id"], "$root");
    assert_eq!(body["m.relates_to"]["m.in_reply_to"]["event_id"], "$root");
    let unkeyed = target.cut(&Post::new("t", "").unwrap()).unwrap();
    assert_eq!(
        target.request(&unkeyed, 0, &[]).unwrap_err().reason(),
        Kind::NoKey
    );
}

#[test]
fn a_mastodon_status_replies_to_the_one_before_it_under_its_own_key() {
    let target =
        split(Target::mastodon("https://m.example", secret("tok"), Statuses::new()).unwrap());
    let thread = target.cut(&post()).unwrap();
    let first = target.request(&thread, 0, &[]).unwrap();
    assert_eq!(
        first.url.expose().as_str(),
        "https://m.example/api/v1/statuses"
    );
    assert_eq!(
        header(&first, "authorization").as_deref(),
        Some("Bearer tok")
    );
    assert_eq!(
        header(&first, "idempotency-key").map(|key| key.len()),
        Some(32)
    );
    assert!(first.repeatable);
    let posted = [Posted::kept(Vendor::Mastodon, "109").unwrap()];
    let second = target.request(&thread, 1, &posted).unwrap();
    let body: Json = serde_json::from_slice(&second.body).unwrap();
    assert_eq!(body["in_reply_to_id"], "109");
    let unkeyed = target.cut(&Post::new("t", "").unwrap()).unwrap();
    let request = target.request(&unkeyed, 0, &[]).unwrap();
    assert!(!request.repeatable);
    assert_eq!(header(&request, "idempotency-key"), None);
}

#[test]
fn a_message_out_of_its_thread_is_refused() {
    let slack = Target::slack_webhook(secret("https://h.example/x")).unwrap();
    let teams = Target::teams_webhook(secret("https://h.example/x")).unwrap();
    let thread = slack.cut(&post()).unwrap();
    assert_eq!(
        slack.request(&thread, 1, &[]).unwrap_err().reason(),
        Kind::NoPart
    );
    assert_eq!(
        teams.request(&thread, 0, &[]).unwrap_err().reason(),
        Kind::Unsupported
    );
    let request = teams.request(&teams.cut(&post()).unwrap(), 0, &[]).unwrap();
    assert_eq!(
        request.url.redacted(),
        "https://h.example[REDACTED:a URL the service led to]"
    );
}

#[test]
fn an_ntfy_notice_is_posted_to_the_server_its_topic_sealed_in_its_body() {
    let target = split(
        Target::ntfy(
            "https://ntfy.sh",
            secret("hidden-topic"),
            Some(secret("tk_hidden")),
        )
        .unwrap()
        .identified("Mine/1"),
    );
    let thread = target.cut(&post()).unwrap();
    for index in 0..2 {
        let request = target.request(&thread, index, &[]).unwrap();
        assert_eq!(request.method, Method::Post);
        assert_eq!(request.url.expose().as_str(), "https://ntfy.sh/");
        assert_eq!(
            header(&request, "authorization").as_deref(),
            Some("Bearer tk_hidden")
        );
        assert_eq!(header(&request, "content-type").as_deref(), Some(JSON));
        assert_eq!(header(&request, "user-agent").as_deref(), Some("Mine/1"));
        assert!(request.sealed);
        assert!(!request.repeatable);
        assert!(!format!("{request:?}{request}").contains("hidden"));
        let body: Json = serde_json::from_slice(&request.body).unwrap();
        assert_eq!(body["topic"], "hidden-topic");
    }
    let open = Target::ntfy("https://ntfy.sh", secret("a"), None).unwrap();
    let thread = open.cut(&post()).unwrap();
    let request = open.request(&thread, 0, &[]).unwrap();
    assert_eq!(header(&request, "authorization"), None);
}

#[test]
fn a_gotify_notice_is_posted_to_its_message_with_the_application_s_key() {
    let target = split(Target::gotify("https://push.example/g/", secret("AbCd")).unwrap());
    let thread = target.cut(&post()).unwrap();
    let request = target.request(&thread, 1, &[]).unwrap();
    assert_eq!(request.method, Method::Post);
    assert_eq!(
        request.url.expose().as_str(),
        "https://push.example/g/message"
    );
    assert_eq!(header(&request, "x-gotify-key").as_deref(), Some("AbCd"));
    assert_eq!(header(&request, "content-type").as_deref(), Some(JSON));
    assert_eq!(request.headers.iter().count(), 2);
    assert!(!request.sealed);
    assert!(!format!("{request:?}{request}").contains("AbCd"));
}

#[test]
fn a_teams_bot_posts_each_message_to_its_conversation() {
    let target = split(
        Target::teams_bot(
            "https://smba.trafficmanager.net/teams/",
            secret("hidden-token"),
            "19:abc@thread.tacv2;messageid=1",
        )
        .unwrap(),
    );
    let thread = target.cut(&post()).unwrap();
    for index in 0..2 {
        let request = target.request(&thread, index, &[]).unwrap();
        assert_eq!(request.method, Method::Post);
        assert_eq!(
            request.url.expose().as_str(),
            "https://smba.trafficmanager.net/teams/v3/conversations/19%3Aabc%40thread.tacv2%3Bmessageid%3D1/activities"
        );
        assert_eq!(
            header(&request, "authorization").as_deref(),
            Some("Bearer hidden-token")
        );
        assert_eq!(header(&request, "content-type").as_deref(), Some(JSON));
        assert!(!request.repeatable);
        assert!(!format!("{request:?}{request}").contains("hidden"));
        let body: Json = serde_json::from_slice(&request.body).unwrap();
        assert_eq!(body["type"], "message");
    }
}
