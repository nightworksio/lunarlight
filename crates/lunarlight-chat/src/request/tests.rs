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

#[test]
fn a_bot_s_forum_post_opens_its_thread_and_continues_in_it() {
    let target = split(Target::discord_forum(secret("hidden"), "222").unwrap())
        .archive_after(crate::ArchiveAfter::Day)
        .unwrap();
    let thread = target.cut(&post()).unwrap();
    assert_eq!(thread.thread_name(), Some("t"));
    let first = target.request(&thread, 0, &[]).unwrap();
    assert_eq!(
        first.url.expose().as_str(),
        "https://discord.com/api/v10/channels/222/threads"
    );
    assert!(!first.repeatable);
    let body: Json = serde_json::from_slice(&first.body).unwrap();
    assert_eq!(body["name"], "t");
    assert_eq!(body["auto_archive_duration"], 1_440);
    assert_eq!(body["message"]["embeds"][0]["description"], "one");
    assert!(body["message"].get("nonce").is_none());
    let posted = [Posted::kept(Vendor::Discord, "333").unwrap()];
    let later = target.request(&thread, 1, &posted).unwrap();
    assert_eq!(
        later.url.expose().as_str(),
        "https://discord.com/api/v10/channels/333/messages"
    );
    assert!(later.repeatable);
    let error = target.request(&thread, 1, &[]).unwrap_err();
    assert_eq!(error.reason(), Kind::Unthreaded);
}

#[test]
fn a_webhook_s_forum_post_names_its_thread_and_continues_in_it() {
    let target = split(
        Target::discord_webhook(secret("https://discord.com/api/webhooks/1/x"))
            .unwrap()
            .forum()
            .unwrap(),
    );
    let thread = target.cut(&post()).unwrap();
    let first = target.request(&thread, 0, &[]).unwrap();
    assert_eq!(
        first.url.expose().as_str(),
        "https://discord.com/api/webhooks/1/x?wait=true"
    );
    let body: Json = serde_json::from_slice(&first.body).unwrap();
    assert_eq!(body["thread_name"], "t");
    let posted = [Posted::kept(Vendor::Discord, "333").unwrap()];
    let later = target.request(&thread, 1, &posted).unwrap();
    assert_eq!(
        later.url.expose().as_str(),
        "https://discord.com/api/webhooks/1/x?wait=true&thread_id=333"
    );
    let body: Json = serde_json::from_slice(&later.body).unwrap();
    assert!(body.get("thread_name").is_none());
}

#[test]
fn a_forum_post_s_thread_is_named_by_its_title_shortened() {
    let target = Target::discord_forum(secret("hidden"), "222").unwrap();
    let title = "é".repeat(crate::MOST_DISCORD_THREAD_NAME_CHARS + 1);
    let thread = target.cut(&Post::new(&title, "x").unwrap()).unwrap();
    let name = thread.thread_name().unwrap();
    assert_eq!(name.chars().count(), crate::MOST_DISCORD_THREAD_NAME_CHARS);
    assert!(name.ends_with('\u{2026}'));
    assert_eq!(thread.title(), title);
    let whole = "é".repeat(crate::MOST_DISCORD_THREAD_NAME_CHARS);
    let thread = target.cut(&Post::new(&whole, "x").unwrap()).unwrap();
    assert_eq!(thread.thread_name(), Some(whole.as_str()));
    let unnamed = crate::testing::discord().cut(&post()).unwrap();
    assert_eq!(unnamed.thread_name(), None);
}

#[test]
fn a_forum_thread_no_grapheme_names_is_too_narrow() {
    let target = Target::discord_forum(secret("hidden"), "222").unwrap();
    let wide = format!(
        "a{}",
        "\u{301}".repeat(crate::MOST_DISCORD_THREAD_NAME_CHARS)
    );
    let error = target.cut(&Post::new(&wide, "x").unwrap()).unwrap_err();
    assert_eq!(error.reason(), Kind::TooNarrow);
}

#[test]
fn a_message_is_sent_under_the_key_its_caller_chose() {
    let key = IdempotencyKey::new("release 2.0/part-1").unwrap();
    let matrix = crate::testing::matrix();
    let thread = matrix.cut(&post()).unwrap();
    let request = matrix.request_keyed(&thread, 0, &[], &key).unwrap();
    assert!(
        request
            .url
            .expose()
            .as_str()
            .ends_with("/send/m.room.message/release%202.0%2Fpart-1")
    );
    assert!(request.repeatable);
    let mastodon = split(crate::testing::mastodon());
    let thread = mastodon.cut(&post()).unwrap();
    let request = mastodon.request_keyed(&thread, 0, &[], &key).unwrap();
    assert_eq!(
        header(&request, "idempotency-key").as_deref(),
        Some("release 2.0/part-1")
    );
    let discord = split(crate::testing::discord());
    let thread = discord.cut(&post()).unwrap();
    let request = discord.request_keyed(&thread, 0, &[], &key).unwrap();
    let body: Json = serde_json::from_slice(&request.body).unwrap();
    assert_eq!(body["nonce"], "release 2.0/part-1");
    assert!(request.repeatable);
}

#[test]
fn a_key_too_long_for_a_nonce_is_drawn_into_one() {
    let long = IdempotencyKey::new(&"k".repeat(MOST_DISCORD_NONCE_CHARS + 1)).unwrap();
    let longest = IdempotencyKey::new(&"k".repeat(MOST_DISCORD_NONCE_CHARS)).unwrap();
    assert_eq!(nonce(&longest), longest.as_str());
    let drawn = nonce(&long);
    assert_eq!(drawn.len(), MOST_DISCORD_NONCE_CHARS);
    assert!(drawn.bytes().all(|byte| byte.is_ascii_hexdigit()));
    assert_ne!(drawn, nonce(&IdempotencyKey::new(&"k".repeat(30)).unwrap()));
}

#[test]
fn a_target_that_sends_under_no_key_refuses_one() {
    let key = IdempotencyKey::new("k").unwrap();
    let forum = Target::discord_forum(secret("hidden"), "222").unwrap();
    let hook = Target::discord_webhook(secret("https://discord.com/api/webhooks/1/x")).unwrap();
    for target in [
        crate::testing::slack(),
        hook,
        Target::gotify("https://g.example", secret("t")).unwrap(),
    ] {
        let thread = target.cut(&post()).unwrap();
        let error = target.request_keyed(&thread, 0, &[], &key).unwrap_err();
        assert_eq!(error.reason(), Kind::Unsupported);
    }
    let thread = split(forum.clone()).cut(&post()).unwrap();
    let error = forum.request_keyed(&thread, 0, &[], &key).unwrap_err();
    assert_eq!(error.reason(), Kind::Unsupported);
    let posted = [Posted::kept(Vendor::Discord, "333").unwrap()];
    let later = split(forum)
        .request_keyed(&thread, 1, &posted, &key)
        .unwrap();
    assert!(later.repeatable);
}

#[test]
fn a_threaded_teams_bot_replies_in_the_first_message_s_thread() {
    let target = split(
        Target::teams_bot(
            "https://smba.trafficmanager.net/teams/",
            secret("hidden-token"),
            "19:abc@thread.tacv2",
        )
        .unwrap()
        .threaded()
        .unwrap(),
    );
    let thread = target.cut(&post()).unwrap();
    let first = target.request(&thread, 0, &[]).unwrap();
    assert!(
        first
            .url
            .expose()
            .ends_with("/v3/conversations/19%3Aabc%40thread.tacv2/activities")
    );
    let error = target.request(&thread, 1, &[]).unwrap_err();
    assert_eq!(error.reason(), Kind::Unthreaded);
    let posted = [Posted::kept(Vendor::Teams, "1712345678901").unwrap()];
    let later = target.request(&thread, 1, &posted).unwrap();
    assert_eq!(
        later.url.expose().as_str(),
        "https://smba.trafficmanager.net/teams/v3/conversations/19%3Aabc%40thread.tacv2/replyChains/1712345678901"
    );
}

#[test]
fn a_later_discord_message_goes_into_the_thread_its_first_is_in() {
    let bot = split(crate::testing::discord());
    let thread = bot.cut(&post()).unwrap();
    let posted = [Posted::kept_in_thread(Vendor::Discord, "333", "444").unwrap()];
    let later = bot.request(&thread, 1, &posted).unwrap();
    assert!(later.url.expose().ends_with("/channels/444/messages"));
    let unthreaded = [Posted::kept(Vendor::Discord, "333").unwrap()];
    let later = bot.request(&thread, 1, &unthreaded).unwrap();
    assert!(!later.url.expose().contains("/channels/333/"));
    let forum = split(Target::discord_forum(secret("hidden"), "222").unwrap());
    let thread = forum.cut(&post()).unwrap();
    let later = forum.request(&thread, 1, &posted).unwrap();
    assert!(later.url.expose().ends_with("/channels/444/messages"));
    let error = forum.request(&thread, 1, &[]).unwrap_err();
    assert_eq!(error.reason(), Kind::Unthreaded);
    let hook = split(
        Target::discord_webhook(secret("https://discord.com/api/webhooks/1/x?thread_id=444"))
            .unwrap(),
    );
    let thread = hook.cut(&post()).unwrap();
    let later = hook.request(&thread, 1, &posted).unwrap();
    assert_eq!(later.url.expose().matches("thread_id=").count(), 1);
}

/// A webhook's URL bound to `hosts`.
fn bound_url(url: &str, hosts: &[&str]) -> Secret<String> {
    let url: Secret<String> = Secret::named("HOOK_URL", url);
    url.only_to(hosts).unwrap()
}

/// A webhook's URL is its credential, and a request written from it is
/// held to the hosts the URL is bound to, shown by its origin or not.
#[test]
fn a_webhook_s_url_stays_bound_in_the_request_written_from_it() {
    let elsewhere = SecretText::plain("https://hooks.evil.example/x");
    let slack = bound_url(
        "https://hooks.slack.com/services/T/B/hidden",
        &["hooks.slack.com"],
    );
    let discord = bound_url(
        "https://discord.com/api/webhooks/1/hidden",
        &["discord.com"],
    );
    for target in [
        Target::slack_webhook(slack).unwrap(),
        Target::discord_webhook(discord).unwrap(),
    ] {
        let thread = target.cut(&post()).unwrap();
        let request = target.request(&thread, 0, &[]).unwrap();
        assert_eq!(request.misdirected(), None);
        let refused = request.misdirected_to(&elsewhere).unwrap();
        assert_eq!(refused.host(), Some("hooks.evil.example"));
        assert!(request.url.bound().is_some());
    }
    // A URL bound to another host than its own is sent nowhere.
    let astray = bound_url(
        "https://hooks.slack.com/services/T/B/hidden",
        &["slack.example"],
    );
    let target = Target::slack_webhook(astray).unwrap();
    let thread = target.cut(&post()).unwrap();
    let request = target.request(&thread, 0, &[]).unwrap();
    assert_eq!(
        request.misdirected().unwrap().host(),
        Some("hooks.slack.com")
    );
    assert!(request.unsendable().is_some());
}

/// The topic is in the body, which is bytes: its name and hosts are kept
/// beside it, and hold the request.
#[test]
fn an_ntfy_topic_bound_to_hosts_holds_the_request_its_body_names_it_in() {
    let topic: Secret<String> = Secret::named("NTFY_TOPIC", "hidden-topic");
    let bound = topic.clone().only_to(["ntfy.sh"]).unwrap();
    let target = Target::ntfy("https://ntfy.sh", bound, None).unwrap();
    let thread = target.cut(&post()).unwrap();
    let request = target.request(&thread, 0, &[]).unwrap();
    let names: Vec<_> = request
        .carries
        .iter()
        .map(lunarlight_secret::Carried::name)
        .collect();
    assert_eq!(names, [Some("NTFY_TOPIC")]);
    assert_eq!(request.misdirected(), None);

    let astray = topic.clone().only_to(["ntfy.example"]).unwrap();
    let target = Target::ntfy("https://ntfy.sh", astray, None).unwrap();
    let thread = target.cut(&post()).unwrap();
    let request = target.request(&thread, 0, &[]).unwrap();
    let refused = request.misdirected().unwrap();
    assert_eq!(refused.secret(), Some("NTFY_TOPIC"));
    assert_eq!(refused.host(), Some("ntfy.sh"));

    let target = Target::ntfy("https://ntfy.sh", topic, None).unwrap();
    let thread = target.cut(&post()).unwrap();
    assert_eq!(
        target.request(&thread, 0, &[]).unwrap().carries,
        Vec::<lunarlight_secret::Carried>::new()
    );
}

#[test]
fn a_bot_not_signed_in_writes_each_request_with_no_credential() {
    let unsigned = Target::teams_bot_unsigned("https://smba.example", "19:abc").unwrap();
    let signed = unsigned.clone().signed(secret("a-token")).unwrap();
    // It cuts a post as the signed bot does.
    let thread = unsigned.cut(&post()).unwrap();
    assert_eq!(thread, signed.cut(&post()).unwrap());
    let bare = unsigned.request(&thread, 0, &[]).unwrap();
    let carried = signed.request(&thread, 0, &[]).unwrap();
    assert_eq!(header(&bare, "authorization"), None);
    assert_eq!(
        header(&carried, "authorization").as_deref(),
        Some("Bearer a-token")
    );
    // The token its caller adds as the request is sent makes it the
    // request the signed bot writes.
    let token = lunarlight_http::Credential::new(secret("a-token")).unwrap();
    let sent = bare.clone().bearer(&token);
    assert_eq!(
        header(&sent, "authorization"),
        header(&carried, "authorization")
    );
    assert_eq!((bare.method, &bare.body), (carried.method, &carried.body));
    assert_eq!(bare.url.expose(), carried.url.expose());
    assert_eq!(
        bare.headers.iter().count() + 1,
        carried.headers.iter().count()
    );
    assert_eq!(
        bare.url.expose().as_str(),
        "https://smba.example/v3/conversations/19%3Aabc/activities"
    );
    // What it does to a message posted carries none either, and the
    // answer to each is read.
    let message = crate::Posted::kept(Vendor::Teams, "1712345678901").unwrap();
    let edit = unsigned.edit(&thread, 0, &message).unwrap();
    let delete = unsigned.delete(&message).unwrap();
    for request in [&edit, &delete] {
        assert_eq!(header(request, "authorization"), None);
    }
    assert_eq!(
        header(&signed.delete(&message).unwrap(), "authorization").as_deref(),
        Some("Bearer a-token")
    );
}

#[test]
fn a_sealed_webhook_shows_nothing_of_its_url() {
    let url = "https://prod-00.westeurope.logic.azure.com:443/workflows/abc?sig=hidden";
    let named: Secret<String> = Secret::named("HOOK", url);
    let bound = named
        .only_to(["prod-00.westeurope.logic.azure.com"])
        .unwrap();
    let open = Target::teams_webhook(bound.clone()).unwrap();
    assert!(!open.is_sealed());
    let sealed = open.clone().sealed().unwrap();
    assert!(sealed.is_sealed());
    let thread = sealed.cut(&post()).unwrap();
    let request = sealed.request(&thread, 0, &[]).unwrap();
    // The URL is one secret, under its own name, bound as it was.
    assert_eq!(request.url.expose().as_str(), url);
    assert_eq!(request.url.redacted(), "[REDACTED:HOOK]");
    assert_eq!(request.url.bound().as_ref(), bound.bound());
    let shown = format!("{request:?}{request}");
    assert!(!shown.contains("azure"), "{shown}");
    assert!(!shown.contains("hidden"), "{shown}");
    // Unsealed, the same request shows where it goes.
    let plain = open.request(&thread, 0, &[]).unwrap();
    assert!(
        plain
            .url
            .redacted()
            .starts_with("https://prod-00.westeurope.logic.azure.com"),
        "{plain}"
    );
    assert_eq!(plain.url.expose(), request.url.expose());
    assert_eq!(
        (plain.method, &plain.headers, &plain.body),
        (request.method, &request.headers, &request.body)
    );
    // A webhook sealed before it is addressed is sealed all the same.
    let later = Target::teams_webhook_unaddressed()
        .sealed()
        .unwrap()
        .addressed(bound)
        .unwrap();
    assert_eq!(later, sealed);
    // What is reached by a token has no URL that is a credential.
    let slack = Target::slack(secret("t"), "C0123ABC").unwrap();
    assert!(!slack.is_sealed());
    let refused = slack.sealed().unwrap_err();
    assert_eq!(
        (refused.reason(), refused.vendor()),
        (Kind::Unsupported, Some(Vendor::Slack))
    );
}

#[test]
fn what_is_added_to_a_sealed_webhook_s_url_is_shown() {
    let open =
        Target::discord_webhook(secret("https://discord.com/api/webhooks/1/hidden")).unwrap();
    let sealed = open.clone().sealed().unwrap();
    let thread = sealed.cut(&post()).unwrap();
    let request = sealed.request(&thread, 0, &[]).unwrap();
    assert_eq!(request.url.redacted(), "[REDACTED]?wait=true");
    assert_eq!(
        request.url.expose().as_str(),
        "https://discord.com/api/webhooks/1/hidden?wait=true"
    );
    // The URL of a message it posted is made from the webhook's, and is
    // held as the webhook's is.
    let message = crate::Posted::kept(Vendor::Discord, "3").unwrap();
    let delete = sealed.delete(&message).unwrap();
    assert_eq!(delete.url.redacted(), "[REDACTED]");
    assert_eq!(
        delete.url.expose().as_str(),
        "https://discord.com/api/webhooks/1/hidden/messages/3"
    );
    let edit = sealed.edit(&thread, 0, &message).unwrap();
    assert_eq!(edit.url.redacted(), "[REDACTED]");
    assert_eq!(edit.url.expose(), delete.url.expose());
    let plain = open.delete(&message).unwrap();
    assert_eq!(
        plain.url.redacted(),
        "https://discord.com[REDACTED:a URL the service led to]"
    );
    assert_eq!(plain.url.expose(), delete.url.expose());
}
