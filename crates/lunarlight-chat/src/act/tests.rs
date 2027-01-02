use lunarlight_http::IdempotencyKey;
use lunarlight_testkit::exchange::{header, response as answer};
use serde_json::{Value as Json, json};

use super::*;
use crate::testing::{discord, mastodon, matrix, secret, sent, slack};
use crate::{Button, Limits, Mention, Post, Statuses};

fn discord_hook(url: &str) -> Target {
    Target::discord_webhook(secret(url)).unwrap()
}

fn teams() -> Target {
    Target::teams_bot(
        "https://smba.example/teams",
        secret("hidden"),
        "19:a@thread.tacv2",
    )
    .unwrap()
}

fn posted(vendor: Vendor, id: &str) -> Posted {
    Posted::kept(vendor, id).unwrap()
}

fn post() -> Post {
    Post::new("Release 2", "Now *ready*.")
        .unwrap()
        .key(&IdempotencyKey::new("post-2").unwrap())
}

fn body(request: &Request) -> Json {
    serde_json::from_slice(&request.body).unwrap()
}

#[test]
fn each_act_is_named_as_a_vector_names_it() {
    assert_eq!(
        Act::ALL.map(Act::name),
        [
            "edit",
            "delete",
            "pin",
            "unpin",
            "crosspost",
            "open_thread",
            "rename",
            "archive",
            "lock"
        ]
    );
}

#[test]
fn a_slack_message_is_edited_deleted_pinned_and_unpinned_by_its_channel_and_ts() {
    let target = slack();
    let thread = target.cut(&post()).unwrap();
    let message = posted(Vendor::Slack, "1503435956.000247");
    let edit = target.edit(&thread, 0, &message).unwrap();
    assert_eq!(edit.method, Method::Post);
    assert_eq!(
        edit.url.expose().as_str(),
        "https://slack.com/api/chat.update"
    );
    assert_eq!(
        body(&edit),
        json!({
            "channel": "C0123",
            "ts": "1503435956.000247",
            "text": "Release 2\n\nNow _ready_.",
            "blocks": [
                { "type": "header", "text": { "type": "plain_text", "text": "Release 2", "emoji": true } },
                { "type": "section", "text": { "type": "mrkdwn", "verbatim": true, "text": "Now _ready_." } },
            ],
        })
    );
    assert_eq!(
        header(&edit, "authorization").as_deref(),
        Some("Bearer xoxb-hidden")
    );
    assert_eq!(header(&edit, "content-type").as_deref(), Some(JSON));
    assert!(!format!("{edit:?}").contains("hidden"));
    assert_eq!(edit.most, Some(MOST_ANSWER_BYTES));
    for (request, url, named) in [
        (target.delete(&message).unwrap(), "chat.delete", "ts"),
        (target.pin(&message).unwrap(), "pins.add", "timestamp"),
        (target.unpin(&message).unwrap(), "pins.remove", "timestamp"),
    ] {
        assert_eq!(
            sent(&request),
            (
                Method::Post,
                format!("https://slack.com/api/{url}"),
                json!({ "channel": "C0123", named: "1503435956.000247" })
            )
        );
    }
}

#[test]
fn a_discord_bot_s_message_is_edited_with_no_nonce_and_its_content_said() {
    let target = discord();
    let thread = target.cut(&post()).unwrap();
    let message = posted(Vendor::Discord, "333");
    let edit = target.edit(&thread, 0, &message).unwrap();
    assert_eq!(
        sent(&edit),
        (
            Method::Patch,
            "https://discord.com/api/v10/channels/222/messages/333".to_owned(),
            json!({
                "content": "",
                "embeds": [{ "title": "Release 2", "description": "Now *ready*\\." }],
                "allowed_mentions": { "parse": [] },
            })
        )
    );
    assert_eq!(
        header(&edit, "authorization").as_deref(),
        Some("Bot hidden")
    );
    assert!(header(&edit, "user-agent").is_some());
    assert!(!edit.repeatable);
    let mentioning = post().mention(Mention::user("444"));
    let thread = target.cut(&mentioning).unwrap();
    let edit = target.edit(&thread, 0, &message).unwrap();
    assert_eq!(body(&edit)["content"], "<@444>");
    assert_eq!(
        body(&edit)["allowed_mentions"],
        json!({ "parse": [], "users": ["444"] })
    );
    for (request, method, url) in [
        (
            target.delete(&message).unwrap(),
            Method::Delete,
            "https://discord.com/api/v10/channels/222/messages/333",
        ),
        (
            target.pin(&message).unwrap(),
            Method::Put,
            "https://discord.com/api/v10/channels/222/messages/pins/333",
        ),
        (
            target.unpin(&message).unwrap(),
            Method::Delete,
            "https://discord.com/api/v10/channels/222/messages/pins/333",
        ),
    ] {
        assert_eq!(sent(&request), (method, url.to_owned(), Json::Null));
        assert_eq!(header(&request, "content-type"), None);
    }
}

#[test]
fn a_discord_webhook_s_message_is_edited_and_deleted_in_its_thread() {
    for (url, expected) in [
        (
            "https://discord.com/api/webhooks/1/hidden",
            "https://discord.com/api/webhooks/1/hidden/messages/333",
        ),
        (
            "https://discord.com/api/webhooks/1/hidden/?thread_id=9",
            "https://discord.com/api/webhooks/1/hidden/messages/333?thread_id=9",
        ),
    ] {
        let target = discord_hook(url);
        let thread = target.cut(&post()).unwrap();
        let message = posted(Vendor::Discord, "333");
        let edit = target.edit(&thread, 0, &message).unwrap();
        assert_eq!(edit.method, Method::Patch);
        assert_eq!(edit.url.expose().as_str(), expected);
        assert!(!format!("{edit:?}{edit}").contains("hidden"));
        assert_eq!(header(&edit, "authorization"), None);
        let delete = target.delete(&message).unwrap();
        assert_eq!(
            (delete.method, delete.url.expose().as_str()),
            (Method::Delete, expected)
        );
        assert_eq!(
            target.pin(&message).unwrap_err().reason(),
            Kind::Unsupported
        );
    }
}

#[test]
fn a_discord_webhook_s_edit_of_the_first_message_asks_for_its_buttons() {
    let buttoned = Post::new("t", "one\n\ntwo")
        .unwrap()
        .button(Button::link("Notes", "https://example.org/n").unwrap());
    let long = Limits::new().first(3).rest(3);
    let message = posted(Vendor::Discord, "333");
    let in_thread = Posted::kept_in_thread(Vendor::Discord, "333", "9").unwrap();
    for (url, message, expected) in [
        (
            "https://discord.com/api/webhooks/1/hidden",
            &message,
            "https://discord.com/api/webhooks/1/hidden/messages/333?with_components=true",
        ),
        (
            "https://discord.com/api/webhooks/1/hidden?thread_id=9",
            &message,
            "https://discord.com/api/webhooks/1/hidden/messages/333?thread_id=9&with_components=true",
        ),
        (
            "https://discord.com/api/webhooks/1/hidden",
            &in_thread,
            "https://discord.com/api/webhooks/1/hidden/messages/333?thread_id=9&with_components=true",
        ),
    ] {
        let target = discord_hook(url).limits(long);
        let thread = target.cut(&buttoned).unwrap();
        assert_eq!(thread.len(), 2);
        let edit = target.edit(&thread, 0, message).unwrap();
        assert_eq!(edit.url.expose().as_str(), expected);
        assert!(!format!("{edit:?}{edit}").contains("hidden"));
        assert_eq!(
            body(&edit)["components"][0]["components"][0]["label"],
            "Notes"
        );
        // A later message carries no button, and neither does a delete.
        let later = target.edit(&thread, 1, message).unwrap();
        let bare = expected
            .trim_end_matches("with_components=true")
            .trim_end_matches(['?', '&']);
        assert_eq!(later.url.expose().as_str(), bare);
        assert_eq!(body(&later).get("components"), None);
        let delete = target.delete(message).unwrap();
        assert_eq!(delete.url.expose().as_str(), bare);
    }
    // A post of no button asks for none.
    let target = discord_hook("https://discord.com/api/webhooks/1/hidden");
    let plain = target
        .edit(&target.cut(&post()).unwrap(), 0, &message)
        .unwrap();
    assert_eq!(
        plain.url.expose().as_str(),
        "https://discord.com/api/webhooks/1/hidden/messages/333"
    );
}

#[test]
fn a_teams_bot_s_activity_is_replaced_and_deleted() {
    let target = teams();
    let thread = target.cut(&post()).unwrap();
    let message = posted(Vendor::Teams, "1:1fJ");
    let url =
        "https://smba.example/teams/v3/conversations/19%3Aa%40thread.tacv2/activities/1%3A1fJ"
            .to_owned();
    let edit = target.edit(&thread, 0, &message).unwrap();
    assert_eq!(
        (edit.method, edit.url.expose().to_string()),
        (Method::Put, url.clone())
    );
    assert_eq!(body(&edit)["type"], "message");
    assert_eq!(
        header(&edit, "authorization").as_deref(),
        Some("Bearer hidden")
    );
    assert_eq!(
        sent(&target.delete(&message).unwrap()),
        (Method::Delete, url, Json::Null)
    );
    assert_eq!(
        target.pin(&message).unwrap_err().reason(),
        Kind::Unsupported
    );
}

#[test]
fn a_matrix_edit_replaces_the_event_and_pings_no_one_again() {
    let target = matrix();
    let mentioning = post().mention(Mention::user("@ann:m.example"));
    let thread = target.cut(&mentioning).unwrap();
    let message = posted(Vendor::Matrix, "$event:m.example");
    let edit = target.edit(&thread, 0, &message).unwrap();
    assert_eq!(edit.method, Method::Put);
    assert!(edit.repeatable);
    let url = edit.url.expose().to_string();
    let txn = url
        .strip_prefix(
            "https://m.example/_matrix/client/v3/rooms/%21room%3Am.example/send/m.room.message/",
        )
        .unwrap();
    assert_eq!(txn.len(), 32);
    let edited = body(&edit);
    let content = &edited["m.new_content"];
    assert_eq!(content["msgtype"], "m.text");
    assert_eq!(
        content["m.mentions"],
        json!({ "user_ids": ["@ann:m.example"] })
    );
    assert_eq!(content.get("m.relates_to"), None);
    assert_eq!(edited["m.mentions"], json!({}));
    assert_eq!(
        edited["m.relates_to"],
        json!({ "rel_type": "m.replace", "event_id": "$event:m.example" })
    );
    assert_eq!(
        edited["body"],
        format!("* {}", content["body"].as_str().unwrap())
    );
    assert_eq!(
        edited["formatted_body"],
        format!("* {}", content["formatted_body"].as_str().unwrap())
    );
    // The same edit is sent under the same transaction; another key, the
    // next version of the post, under another.
    let again = target.edit(&thread, 0, &message).unwrap();
    assert_eq!(again.url.expose(), edit.url.expose());
    let next = mentioning.key(&IdempotencyKey::new("post-3").unwrap());
    let next = target
        .edit(&target.cut(&next).unwrap(), 0, &message)
        .unwrap();
    assert_ne!(next.url.expose(), edit.url.expose());
    let unkeyed = target.cut(&Post::new("Release 2", "x").unwrap()).unwrap();
    assert_eq!(
        target.edit(&unkeyed, 0, &message).unwrap_err().reason(),
        Kind::NoKey
    );
}

#[test]
fn each_different_matrix_edit_is_a_transaction_of_its_own() {
    let target = matrix();
    let message = posted(Vendor::Matrix, "$event:m.example");
    let edited = |markdown: &str| {
        let post = Post::new("Release 2", markdown)
            .unwrap()
            .key(&IdempotencyKey::new("post-2").unwrap());
        let thread = target.cut(&post).unwrap();
        target
            .edit(&thread, 0, &message)
            .unwrap()
            .url
            .expose()
            .to_string()
    };
    assert_eq!(edited("Now ready"), edited("Now ready"));
    assert_ne!(edited("Now ready"), edited("Now shipped"));
}

#[test]
fn a_matrix_edit_is_sent_under_the_caller_s_key_where_it_gives_one() {
    let target = matrix();
    let message = posted(Vendor::Matrix, "$event:m.example");
    let unkeyed = target.cut(&Post::new("Release 2", "x").unwrap()).unwrap();
    let key = IdempotencyKey::new("edit/2 of post-2").unwrap();
    let edit = target.edit_keyed(&unkeyed, 0, &message, &key).unwrap();
    assert_eq!(
        edit.url.expose().as_str(),
        "https://m.example/_matrix/client/v3/rooms/%21room%3Am.example/send/m.room.message/edit%2F2%20of%20post-2"
    );
    assert!(edit.repeatable);
    assert_eq!(
        body(&edit)["m.relates_to"],
        json!({ "rel_type": "m.replace", "event_id": "$event:m.example" })
    );
    let thread = discord().cut(&post()).unwrap();
    let error = discord()
        .edit_keyed(&thread, 0, &posted(Vendor::Discord, "1"), &key)
        .unwrap_err();
    assert_eq!(error.reason(), Kind::Unsupported);
}

#[test]
fn a_matrix_edit_too_long_keeps_its_fallback_short() {
    let words = "word ".repeat(40);
    let post = Post::new("t", &words)
        .unwrap()
        .key(&IdempotencyKey::new("k").unwrap());
    let message = posted(Vendor::Matrix, "$e:m.example");
    let whole = matrix()
        .edit(&matrix().cut(&post).unwrap(), 0, &message)
        .unwrap();
    // Without its formatted fallback, and with half its plain one, the
    // edit fits: the plain fallback is shortened.
    let escaped = |field: &str| serde_json::to_string(&body(&whole)[field]).unwrap().len();
    let formatted =
        escaped("formatted_body") + escaped("format") + r#","format":,"formatted_body":"#.len();
    let most = whole.body.len() - formatted - escaped("body") / 2;
    let target = matrix().limits(Limits::new().message(most));
    let thread = target.cut(&post).unwrap();
    assert_eq!(thread.len(), 1);
    let edit = target.edit(&thread, 0, &message).unwrap();
    assert!(edit.body.len() <= most, "{} > {most}", edit.body.len());
    let edited = body(&edit);
    assert_eq!(edited.get("formatted_body"), None);
    assert_eq!(edited.get("format"), None);
    let fallback = edited["body"].as_str().unwrap();
    assert!(fallback.starts_with("* t"), "{fallback}");
    assert!(fallback.ends_with('\u{2026}'), "{fallback}");
    assert_eq!(edited["m.new_content"], body(&whole)["m.new_content"]);
    // Without its formatted fallback alone, the edit fits, and its plain
    // one is kept whole.
    let roomy = matrix().limits(Limits::new().message(whole.body.len() - formatted));
    let edit = roomy.edit(&roomy.cut(&post).unwrap(), 0, &message).unwrap();
    let edited = body(&edit);
    assert_eq!(edited.get("formatted_body"), None);
    assert_eq!(edited["body"], body(&whole)["body"]);
    // A message cut to the very bound leaves no room for an edit's
    // wrapper, whatever its fallback.
    let short = Post::new("t", "")
        .unwrap()
        .key(&IdempotencyKey::new("k").unwrap());
    let content = matrix()
        .request(&matrix().cut(&short).unwrap(), 0, &[])
        .unwrap()
        .body
        .len();
    let narrow = matrix().limits(Limits::new().message(content));
    let thread = narrow.cut(&short).unwrap();
    let error = narrow.edit(&thread, 0, &message).unwrap_err();
    assert_eq!(error.reason(), Kind::TooNarrow);
    // The error says how long the edit is, and how long it may be.
    let (size, most) = error.sizes().unwrap();
    assert_eq!(most, content);
    assert!(size > content, "{size}");
}

#[test]
fn a_matrix_redaction_is_sent_under_its_event_s_own_transaction() {
    let target = matrix();
    let first = target
        .delete(&posted(Vendor::Matrix, "$a:m.example"))
        .unwrap();
    let second = target
        .delete(&posted(Vendor::Matrix, "$b:m.example"))
        .unwrap();
    assert_eq!(first.method, Method::Put);
    assert!(first.repeatable);
    assert_eq!(body(&first), json!({}));
    let url = first.url.expose().to_string();
    assert!(
        url.starts_with(
            "https://m.example/_matrix/client/v3/rooms/%21room%3Am.example/redact/%24a%3Am.example/"
        ),
        "{url}"
    );
    assert_ne!(first.url.expose(), second.url.expose());
    assert_eq!(
        target
            .delete(&posted(Vendor::Matrix, "$a:m.example"))
            .unwrap()
            .url
            .expose(),
        first.url.expose()
    );
    assert_eq!(
        target
            .pin(&posted(Vendor::Matrix, "$a:m.example"))
            .unwrap_err()
            .reason(),
        Kind::Unsupported
    );
}

#[test]
fn a_mastodon_status_is_edited_deleted_pinned_and_unpinned() {
    let target = Target::mastodon(
        "https://social.example",
        secret("hidden"),
        Statuses::new().language("en").unwrap(),
    )
    .unwrap();
    let thread = target.cut(&post()).unwrap();
    let message = posted(Vendor::Mastodon, "109372843234");
    let edit = target.edit(&thread, 0, &message).unwrap();
    assert_eq!(
        sent(&edit),
        (
            Method::Put,
            "https://social.example/api/v1/statuses/109372843234".to_owned(),
            json!({ "status": "Release 2\n\nNow ready.", "language": "en", "spoiler_text": "" })
        )
    );
    assert_eq!(header(&edit, "idempotency-key"), None);
    let url = "https://social.example/api/v1/statuses/109372843234";
    for (request, method, url) in [
        (
            target.delete(&message).unwrap(),
            Method::Delete,
            url.to_owned(),
        ),
        (
            target.pin(&message).unwrap(),
            Method::Post,
            format!("{url}/pin"),
        ),
        (
            target.unpin(&message).unwrap(),
            Method::Post,
            format!("{url}/unpin"),
        ),
    ] {
        assert_eq!(sent(&request), (method, url, Json::Null));
        assert_eq!(
            header(&request, "authorization").as_deref(),
            Some("Bearer hidden")
        );
    }
}

#[test]
fn what_a_target_cannot_do_is_refused() {
    let ntfy = Target::ntfy("https://ntfy.sh", secret("a"), None).unwrap();
    let gotify = Target::gotify("https://g.example", secret("t")).unwrap();
    let slack_hook = Target::slack_webhook(secret("https://hooks.slack.com/x")).unwrap();
    let teams_hook = Target::teams_webhook(secret("https://h.example/x")).unwrap();
    for target in [ntfy, gotify, slack_hook, teams_hook] {
        let thread = target.cut(&post()).unwrap();
        let message = Posted::kept(target.vendor(), "1")
            .unwrap_or_else(|_| Posted::kept(Vendor::Slack, "1.2").unwrap());
        let refused = [
            target.edit(&thread, 0, &message),
            target.delete(&message),
            target.pin(&message),
            target.unpin(&message),
            target.pins(),
            target.repin(&Pins::default()),
        ];
        for request in refused {
            assert!(
                matches!(
                    request.unwrap_err().reason(),
                    Kind::Unsupported | Kind::BadId
                ),
                "{:?}",
                target.vendor()
            );
        }
    }
}

#[test]
fn a_message_of_another_vendor_or_of_no_id_is_refused() {
    let target = discord();
    let thread = target.cut(&post()).unwrap();
    for message in [posted(Vendor::Slack, "1.2"), {
        let read = target.read(&answer(204, &[], "")).unwrap();
        assert_eq!(read.id(), None);
        read
    }] {
        assert_eq!(
            target.edit(&thread, 0, &message).unwrap_err().reason(),
            Kind::BadId
        );
        assert_eq!(target.delete(&message).unwrap_err().reason(), Kind::BadId);
        assert_eq!(target.pin(&message).unwrap_err().reason(), Kind::BadId);
    }
    // A step through a path is no id, so no request is written under one.
    for id in [".", ".."] {
        assert_eq!(
            Posted::kept(Vendor::Teams, id).unwrap_err().reason(),
            Kind::BadId,
            "{id}"
        );
    }
    let message = posted(Vendor::Discord, "1");
    assert_eq!(
        target.edit(&thread, 1, &message).unwrap_err().reason(),
        Kind::NoPart
    );
    let other = slack().cut(&post()).unwrap();
    assert_eq!(
        target.edit(&other, 0, &message).unwrap_err().reason(),
        Kind::Unsupported
    );
}

#[test]
fn an_act_already_done_is_read_as_done() {
    let slack_error = |code: &str| answer(200, &[], format!(r#"{{"ok":false,"error":"{code}"}}"#));
    let discord_error =
        |status: u16, code: u32| answer(status, &[], format!(r#"{{"code":{code},"message":"x"}}"#));
    let done = [
        (slack(), Act::Delete, slack_error("message_not_found")),
        (slack(), Act::Pin, slack_error("already_pinned")),
        (slack(), Act::Unpin, slack_error("no_pin")),
        (slack(), Act::Unpin, slack_error("message_not_found")),
        (
            slack(),
            Act::Edit,
            answer(200, &[], r#"{"ok":true,"ts":"1.2"}"#),
        ),
        (discord(), Act::Delete, discord_error(404, 10008)),
        (discord(), Act::Unpin, discord_error(404, 10008)),
        (discord(), Act::Pin, answer(204, &[], "")),
        (teams(), Act::Delete, answer(404, &[], "")),
        (
            matrix(),
            Act::Delete,
            answer(404, &[], r#"{"errcode":"M_NOT_FOUND","error":"x"}"#),
        ),
        (
            mastodon(),
            Act::Delete,
            answer(404, &[], r#"{"error":"Record not found"}"#),
        ),
    ];
    for (target, act, response) in done {
        assert_eq!(
            target.read_act(act, &response),
            Ok(()),
            "{:?} {act:?}",
            target.vendor()
        );
    }
    let refused = [
        (
            slack(),
            Act::Pin,
            slack_error("message_not_found"),
            Kind::Refused,
        ),
        (
            slack(),
            Act::Delete,
            slack_error("cant_delete_message"),
            Kind::Refused,
        ),
        (
            slack(),
            Act::Edit,
            slack_error("message_not_found"),
            Kind::Refused,
        ),
        (
            discord(),
            Act::Pin,
            discord_error(404, 10008),
            Kind::Refused,
        ),
        (
            discord(),
            Act::Unpin,
            discord_error(403, 50013),
            Kind::AuthFailed,
        ),
        (
            matrix(),
            Act::Delete,
            answer(403, &[], r#"{"errcode":"M_FORBIDDEN","error":"x"}"#),
            Kind::AuthFailed,
        ),
        (mastodon(), Act::Edit, answer(404, &[], ""), Kind::Refused),
        (mastodon(), Act::Pin, answer(422, &[], ""), Kind::Refused),
    ];
    for (target, act, response, kind) in refused {
        assert_eq!(
            target.read_act(act, &response).unwrap_err().reason(),
            kind,
            "{:?} {act:?}",
            target.vendor()
        );
    }
}

#[test]
fn a_delete_answered_gone_for_good_is_done_on_every_vendor() {
    let gone = [
        (slack(), answer(410, &[], "")),
        (discord(), answer(410, &[], r#"{"code":0,"message":"x"}"#)),
        (teams(), answer(410, &[], "")),
        (
            teams(),
            answer(
                410,
                &[],
                r#"{"error":{"code":"ConversationNotFound","message":"x"}}"#,
            ),
        ),
        (
            matrix(),
            answer(410, &[], r#"{"errcode":"M_UNKNOWN","error":"x"}"#),
        ),
        (mastodon(), answer(410, &[], r#"{"error":"Gone"}"#)),
        (
            discord_hook("https://discord.com/api/webhooks/1/abc"),
            answer(410, &[], ""),
        ),
    ];
    for (target, response) in gone {
        assert_eq!(
            target.read_act(Act::Delete, &response),
            Ok(()),
            "{:?}",
            target.vendor()
        );
        // Nothing else is done by an answer of what is gone.
        for act in [Act::Edit, Act::Pin, Act::Unpin] {
            let error = target.read_act(act, &response).unwrap_err();
            assert_eq!(error.status(), Some(410), "{:?} {act:?}", target.vendor());
        }
    }
    // One status short and one past are a refusal like any other.
    for status in [409, 411] {
        let error = mastodon()
            .read_act(Act::Delete, &answer(status, &[], ""))
            .unwrap_err();
        assert_eq!(
            (error.reason(), error.status()),
            (Kind::Refused, Some(status))
        );
    }
}

#[test]
fn a_matrix_room_s_pins_are_read_changed_and_written_whole() {
    let target = matrix();
    let read = target.pins().unwrap();
    assert_eq!(
        sent(&read),
        (
            Method::Get,
            "https://m.example/_matrix/client/v3/rooms/%21room%3Am.example/state/m.room.pinned_events"
                .to_owned(),
            Json::Null
        )
    );
    assert_eq!(
        header(&read, "authorization").as_deref(),
        Some("Bearer hidden")
    );
    let pins = target
        .read_pins(&answer(200, &[], r#"{"pinned":["$a:m","$b:m"],"other":7}"#))
        .unwrap();
    assert_eq!(pins.events(), ["$a:m", "$b:m"]);
    assert_eq!(
        target
            .read_pins(&answer(404, &[], r#"{"errcode":"M_NOT_FOUND"}"#))
            .unwrap(),
        Pins::default()
    );
    assert_eq!(
        target
            .read_pins(&answer(403, &[], r#"{"errcode":"M_FORBIDDEN"}"#))
            .unwrap_err()
            .reason(),
        Kind::AuthFailed
    );
    assert_eq!(
        target.read_pins(&answer(200, &[], "{}")).unwrap(),
        Pins::default()
    );
    let c = posted(Vendor::Matrix, "$c:m");
    let a = posted(Vendor::Matrix, "$a:m");
    assert!(pins.holds(&a));
    assert!(!pins.holds(&c));
    let pins = pins.with(&c).with(&c).with(&posted(Vendor::Discord, "1"));
    assert_eq!(pins.events(), ["$a:m", "$b:m", "$c:m"]);
    let pins = pins.without(&a).without(&posted(Vendor::Discord, "1"));
    assert_eq!(pins.events(), ["$b:m", "$c:m"]);
    let write = target.repin(&pins).unwrap();
    assert_eq!(write.method, Method::Put);
    assert!(write.repeatable);
    assert_eq!(body(&write), json!({ "pinned": ["$b:m", "$c:m"] }));
    assert_eq!(write.url.expose(), read.url.expose());
}

#[test]
fn a_matrix_room_s_pins_that_are_not_read_whole_are_no_list_of_none() {
    let target = matrix();
    let big = format!(
        r#"{{"pinned":[],"pad":"{}"}}"#,
        "x".repeat(MOST_ANSWER_BYTES)
    );
    for unread in [
        "",
        "<html>ok</html>",
        r#"["$a:m"]"#,
        r#"{"pinned":"$a:m"}"#,
        r#"{"pinned":{"0":"$a:m"}}"#,
        r#"{"pinned":null}"#,
        r#"{"pinned":["$a:m",7]}"#,
        r#"{"pinned":["$a:m",["$b:m"]]}"#,
        r#"{"pinned":[null]}"#,
        r#"{"pinned":["$a:m"],"pinned":[]}"#,
        big.as_str(),
    ] {
        let error = target.read_pins(&answer(200, &[], unread)).unwrap_err();
        assert_eq!(
            (error.reason(), error.status(), error.vendor()),
            (Kind::Refused, Some(200), Some(Vendor::Matrix)),
            "{}",
            unread.chars().take(40).collect::<String>()
        );
    }
    let mut bare = answer(200, &[], "");
    bare.body = None;
    assert_eq!(
        target.read_pins(&bare).unwrap_err().status(),
        Some(200),
        "a success with no body lists nothing"
    );
    // A list that names none is one of none, and one read whole keeps each
    // id as the room holds it, shaped as an event's or not.
    for (read, events) in [
        (r#"{"pinned":[]}"#, vec![]),
        (r#"{"pinned":["", "not an id"]}"#, vec!["", "not an id"]),
    ] {
        assert_eq!(
            target.read_pins(&answer(200, &[], read)).unwrap().events(),
            events,
            "{read}"
        );
    }
}

#[test]
fn a_matrix_room_has_no_pins_only_where_matrix_says_its_list_is_not_found() {
    let target = matrix();
    let said = |status: u16, code: &str| {
        target.read_pins(&answer(
            status,
            &[],
            format!(r#"{{"errcode":"{code}","error":"x"}}"#),
        ))
    };
    assert_eq!(said(404, "M_NOT_FOUND"), Ok(Pins::default()));
    let unknown = said(404, "M_UNRECOGNIZED").unwrap_err();
    assert_eq!(
        (unknown.reason(), unknown.code()),
        (Kind::Refused, Some("M_UNRECOGNIZED"))
    );
    let elsewhere = said(400, "M_NOT_FOUND").unwrap_err();
    assert_eq!(
        (elsewhere.reason(), elsewhere.status()),
        (Kind::Refused, Some(400))
    );
    assert_eq!(
        target
            .read_pins(&answer(404, &[], "<html>no such page</html>"))
            .unwrap_err()
            .status(),
        Some(404)
    );
    assert_eq!(
        slack()
            .read_pins(&answer(404, &[], r#"{"errcode":"M_NOT_FOUND"}"#))
            .unwrap_err()
            .reason(),
        Kind::Unsupported
    );
}

#[test]
fn a_step_of_a_path_is_no_segment_of_one() {
    for dots in ["", ".", ".."] {
        let error = segment(Vendor::Mastodon, dots).unwrap_err();
        assert_eq!(
            (error.reason(), error.vendor()),
            (Kind::BadId, Some(Vendor::Mastodon)),
            "{dots:?}"
        );
    }
    let written = ["...", ".a", "a/../b"].map(|id| segment(Vendor::Slack, id).unwrap());
    assert_eq!(written, ["...", ".a", "a%2F..%2Fb"]);
}

#[test]
fn a_key_that_is_a_step_of_a_path_names_no_matrix_transaction() {
    let target = matrix();
    let message = posted(Vendor::Matrix, "$a:m.example");
    let thread = target.cut(&Post::new("Release 2", "x").unwrap()).unwrap();
    for dots in [".", ".."] {
        let key = IdempotencyKey::new(dots).unwrap();
        let refused = [
            target.delete_keyed(&message, &key).unwrap_err(),
            target.edit_keyed(&thread, 0, &message, &key).unwrap_err(),
        ];
        assert_eq!(
            refused.map(|error| error.reason()),
            [Kind::BadId; 2],
            "{dots}"
        );
    }
}

#[test]
fn a_matrix_redaction_is_sent_under_the_caller_s_key_where_one_is_given() {
    let target = matrix();
    let message = posted(Vendor::Matrix, "$a:m.example");
    let key = IdempotencyKey::new("withdraw 2/a").unwrap();
    let keyed = target.delete_keyed(&message, &key).unwrap();
    assert_eq!(
        sent(&keyed),
        (
            Method::Put,
            "https://m.example/_matrix/client/v3/rooms/%21room%3Am.example/redact/%24a%3Am.example/withdraw%202%2Fa"
                .to_owned(),
            json!({})
        )
    );
    assert!(keyed.repeatable);
    assert_eq!(keyed.most, Some(MOST_ANSWER_BYTES));
    assert_eq!(
        header(&keyed, "authorization").as_deref(),
        Some("Bearer hidden")
    );
    assert_eq!(
        header(&keyed, "content-type").as_deref(),
        Some("application/json; charset=utf-8")
    );
    // The key names the transaction alone: the event is the message's.
    let other = target
        .delete_keyed(&posted(Vendor::Matrix, "$b:m.example"), &key)
        .unwrap();
    assert!(
        other
            .url
            .expose()
            .ends_with("/redact/%24b%3Am.example/withdraw%202%2Fa"),
        "{}",
        other.url.expose().as_str()
    );
    assert_ne!(
        target.delete(&message).unwrap().url.expose(),
        keyed.url.expose()
    );
}

#[test]
fn only_a_matrix_room_deletes_its_own_message_under_a_key() {
    let key = IdempotencyKey::new("k").unwrap();
    for (target, message) in [
        (slack(), posted(Vendor::Slack, "1503435956.000247")),
        (discord(), posted(Vendor::Discord, "333")),
        (mastodon(), posted(Vendor::Mastodon, "103")),
        (
            discord_hook("https://discord.com/api/webhooks/1/t"),
            posted(Vendor::Discord, "333"),
        ),
        // Another vendor's message is refused as the target's is not: a
        // target that deletes under no key says so first.
        (slack(), posted(Vendor::Matrix, "$a:m.example")),
    ] {
        assert_eq!(
            target.delete_keyed(&message, &key).unwrap_err().reason(),
            Kind::Unsupported,
            "{:?}",
            target.vendor()
        );
    }
    let another = matrix()
        .delete_keyed(&posted(Vendor::Discord, "333"), &key)
        .unwrap_err();
    assert_eq!(
        (another.reason(), another.vendor()),
        (Kind::BadId, Some(Vendor::Matrix))
    );
}

mod gone;
