//! Where the answer to a command is sent, and as what, on each service.

use lunarlight_http::Method;
use lunarlight_testkit::exchange::header;

use super::*;
use crate::{ANSWER_PARTS, MOST_DISCORD_CONTENT_CHARS, MOST_TEAMS_BOT_BYTES, Target};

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
        matrix::read(
            "!deploy",
            &bot(),
            CommandRules::new(),
            body.to_string().as_bytes(),
        )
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
