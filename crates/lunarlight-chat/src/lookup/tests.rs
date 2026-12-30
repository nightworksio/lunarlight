use lunarlight_http::Method;
use lunarlight_testkit::exchange::{header, response};

use serde_json::json;

use super::*;
use crate::testing::{discord, mastodon, matrix, no_lists, secret, slack};

fn message(vendor: Vendor, id: &str) -> Posted {
    Posted::kept(vendor, id).unwrap()
}

#[test]
fn a_slack_message_s_link_is_asked_of_its_channel_and_its_timestamp() {
    let request = slack()
        .permalink(&message(Vendor::Slack, "1512085950.000216"))
        .unwrap();
    assert_eq!(request.method, Method::Get);
    assert_eq!(
        request.url.expose().as_str(),
        "https://slack.com/api/chat.getPermalink?channel=C0123&message_ts=1512085950.000216"
    );
    assert_eq!(
        header(&request, "Authorization").as_deref(),
        Some("Bearer xoxb-hidden")
    );
    assert_eq!(request.body, b"");
    assert!(!request.repeatable);
}

#[test]
fn a_link_asked_in_a_team_names_its_workspace() {
    let target = slack().in_team("T0123ABCD").unwrap();
    let request = target
        .permalink(&message(Vendor::Slack, "1512085950.000216"))
        .unwrap();
    assert_eq!(
        request.url.expose().as_str(),
        "https://slack.com/api/chat.getPermalink?channel=C0123&message_ts=1512085950.000216&team_id=T0123ABCD"
    );
}

#[test]
fn a_link_is_asked_of_slack_s_web_api_alone_for_a_slack_message() {
    let hook = Target::slack_webhook(secret("https://hooks.slack.com/services/T/B/x")).unwrap();
    for (target, posted) in [
        (hook, message(Vendor::Slack, "1.2")),
        (discord(), message(Vendor::Discord, "123")),
    ] {
        assert_eq!(
            target.permalink(&posted).unwrap_err().reason(),
            Kind::Unsupported
        );
    }
    assert_eq!(
        slack()
            .permalink(&message(Vendor::Discord, "123"))
            .unwrap_err()
            .reason(),
        Kind::BadId
    );
}

#[test]
fn the_link_slack_answers_is_read() {
    let answer = response(
        200,
        &[],
        r#"{"ok":true,"channel":"C0123","permalink":"https://acme.slack.com/archives/C0123/p1512085950000216"}"#,
    );
    assert_eq!(
        slack().read_permalink(&answer).unwrap(),
        "https://acme.slack.com/archives/C0123/p1512085950000216"
    );
}

#[test]
fn an_answer_without_a_link_that_is_a_web_address_is_refused() {
    for body in [
        r#"{"ok":true,"channel":"C0123"}"#,
        r#"{"ok":true,"permalink":"javascript:alert(1)"}"#,
        r#"{"ok":true,"permalink":7}"#,
    ] {
        let error = slack()
            .read_permalink(&response(200, &[], body))
            .unwrap_err();
        assert_eq!(error.reason(), Kind::BadId, "{body}");
        assert_eq!(error.status(), Some(200));
    }
}

#[test]
fn a_message_that_is_not_there_is_slack_s_refusal() {
    let error = slack()
        .read_permalink(&response(
            200,
            &[],
            r#"{"ok":false,"error":"message_not_found"}"#,
        ))
        .unwrap_err();
    assert_eq!(error.reason(), Kind::Refused);
    assert_eq!(error.code(), Some("message_not_found"));
}

fn account(vendor: Vendor, id: &str) -> Account {
    Account::kept(vendor, id).unwrap()
}

#[test]
fn a_message_is_asked_for_by_its_id_where_its_vendor_keeps_it() {
    let in_thread = Posted::kept_in_thread(Vendor::Discord, "30", "20").unwrap();
    for (target, posted, url) in [
        (
            slack(),
            message(Vendor::Slack, "1.2"),
            "https://slack.com/api/conversations.history?channel=C0123&latest=1.2&inclusive=true&limit=1&include_all_metadata=true",
        ),
        (
            discord(),
            message(Vendor::Discord, "30"),
            "https://discord.com/api/v10/channels/222/messages/30",
        ),
        (
            discord(),
            in_thread,
            "https://discord.com/api/v10/channels/20/messages/30",
        ),
        (
            matrix(),
            message(Vendor::Matrix, "$e:m.example"),
            "https://m.example/_matrix/client/v3/rooms/%21room%3Am.example/event/%24e%3Am.example",
        ),
        (
            mastodon(),
            message(Vendor::Mastodon, "109"),
            "https://social.example/api/v1/statuses/109",
        ),
    ] {
        let request = target.message(&posted).unwrap();
        assert_eq!(request.method, Method::Get);
        assert_eq!(request.url.expose().as_str(), url);
        assert_eq!(request.most, Some(MOST_PAGE_BYTES));
    }
    let hook = Target::slack_webhook(secret("https://hooks.slack.com/services/T/B/x")).unwrap();
    assert_eq!(
        hook.message(&message(Vendor::Slack, "1.2"))
            .unwrap_err()
            .reason(),
        Kind::Unsupported
    );
    assert_eq!(
        discord()
            .message(&message(Vendor::Slack, "1.2"))
            .unwrap_err()
            .reason(),
        Kind::BadId
    );
}

#[test]
fn a_message_read_back_is_found_as_a_page_finds_it_and_none_where_it_is_not_there() {
    let bot = account(Vendor::Discord, "9");
    let posted = message(Vendor::Discord, "30");
    let read = |status: u16, body: &str| {
        discord().read_message(&bot, &posted, &response(status, &[], body))
    };
    let found = read(
        200,
        r#"{"id":"30","author":{"id":"9"},"pinned":true,"embeds":[{"url":"https://e.example/#lunarlight-r.m"}]}"#,
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        (
            found.posted().id(),
            found.marker(),
            found.route(),
            found.pinned()
        ),
        (Some("30"), Some("m"), Some("r"), Some(true))
    );
    for body in [
        r#"{"id":"30","author":{"id":"8"}}"#,
        r#"{"id":"31","author":{"id":"9"}}"#,
    ] {
        assert_eq!(read(200, body).unwrap(), None, "{body}");
    }
    assert_eq!(
        read(404, r#"{"message":"Unknown Message","code":10008}"#).unwrap(),
        None
    );
    let gone = read(404, r#"{"message":"Unknown Channel","code":10003}"#).unwrap_err();
    assert_eq!((gone.reason(), gone.code()), (Kind::Gone, Some("10003")));
    let unread = read(200, "[]").unwrap_err();
    assert_eq!(
        (unread.reason(), unread.status()),
        (Kind::Refused, Some(200))
    );
}

#[test]
fn a_message_is_gone_as_each_vendor_says_it_is() {
    let gone = |target: Target, id: &str, account_id: &str, status: u16, body: &str| {
        let vendor = target.vendor();
        target.read_message(
            &account(vendor, account_id),
            &message(vendor, id),
            &response(status, &[], body),
        )
    };
    assert_eq!(
        gone(
            matrix(),
            "$e:m.example",
            "@bot:m.example",
            404,
            r#"{"errcode":"M_NOT_FOUND","error":"Event not found."}"#
        )
        .unwrap(),
        None
    );
    assert_eq!(
        gone(matrix(), "$e:m.example", "@bot:m.example", 200, r#"{"type":"m.room.message","event_id":"$e:m.example","sender":"@bot:m.example","content":{}}"#).unwrap(),
        None
    );
    assert_eq!(
        gone(
            matrix(),
            "$e:m.example",
            "@bot:m.example",
            403,
            r#"{"errcode":"M_FORBIDDEN","error":"no"}"#
        )
        .unwrap_err()
        .reason(),
        Kind::AuthFailed
    );
    assert_eq!(
        gone(
            mastodon(),
            "109",
            "14715",
            404,
            r#"{"error":"Record not found"}"#
        )
        .unwrap(),
        None
    );
    assert_eq!(
        gone(
            slack(),
            "1.2",
            "B1",
            200,
            r#"{"ok":true,"messages":[{"bot_id":"B1","ts":"1.1"}]}"#
        )
        .unwrap(),
        None
    );
    assert_eq!(
        gone(slack(), "1.2", "B1", 200, r#"{"ok":true,"messages":[]}"#).unwrap(),
        None
    );
    let found = gone(
        slack(),
        "1.2",
        "B1",
        200,
        r#"{"ok":true,"messages":[{"bot_id":"B1","ts":"1.2"}]}"#,
    )
    .unwrap()
    .unwrap();
    assert_eq!(found.posted().id(), Some("1.2"));
    assert_eq!(
        gone(slack(), "1.2", "B1", 404, "").unwrap_err().reason(),
        Kind::Refused
    );
    assert_eq!(
        discord()
            .read_message(
                &account(Vendor::Slack, "B1"),
                &message(Vendor::Discord, "30"),
                &response(200, &[], "{}")
            )
            .unwrap_err()
            .reason(),
        Kind::BadId
    );
}

#[test]
fn a_thread_s_replies_are_asked_for_page_by_page() {
    let cursor = Cursor::new("a b");
    for (target, posted, urls) in [
        (
            slack(),
            message(Vendor::Slack, "1.2"),
            [
                "https://slack.com/api/conversations.replies?channel=C0123&ts=1.2&limit=100&include_all_metadata=true",
                "https://slack.com/api/conversations.replies?channel=C0123&ts=1.2&limit=100&include_all_metadata=true&cursor=a%20b",
            ],
        ),
        (
            discord(),
            message(Vendor::Discord, "30"),
            [
                "https://discord.com/api/v10/channels/30/messages?limit=100",
                "https://discord.com/api/v10/channels/30/messages?limit=100&before=a%20b",
            ],
        ),
    ] {
        let account = account(target.vendor(), "B1");
        for (cursor, url) in [None, Some(&cursor)].into_iter().zip(urls) {
            let request = target.replies(&account, &posted, cursor).unwrap();
            assert_eq!(request.url.expose().as_str(), url);
            assert_eq!(request.most, Some(MOST_PAGE_BYTES));
        }
    }
    for (target, id) in [(matrix(), "$e:m.example"), (mastodon(), "109")] {
        let vendor = target.vendor();
        assert_eq!(
            target
                .replies(&account(vendor, "a"), &message(vendor, id), None)
                .unwrap_err()
                .reason(),
            Kind::Unsupported
        );
        assert_eq!(
            target
                .read_replies(
                    &account(vendor, "a"),
                    &message(vendor, id),
                    &response(200, &[], "[]")
                )
                .unwrap_err()
                .reason(),
            Kind::Unsupported
        );
    }
}

#[test]
fn a_thread_s_replies_leave_its_first_message_out_and_reply_to_it() {
    let page = slack()
        .read_replies(
            &account(Vendor::Slack, "B1"),
            &message(Vendor::Slack, "1.2"),
            &response(
                200,
                &[],
                r#"{"ok":true,"messages":[{"bot_id":"B1","ts":"1.2","thread_ts":"1.2"},{"bot_id":"B1","ts":"1.3","thread_ts":"1.2"},{"bot_id":"B2","ts":"1.4","thread_ts":"1.2"}],"response_metadata":{"next_cursor":"n"}}"#,
            ),
        )
        .unwrap();
    let read: Vec<_> = page
        .found()
        .iter()
        .map(|found| (found.posted().id(), found.replies_to()))
        .collect();
    assert_eq!(read, [(Some("1.3"), Some("1.2"))]);
    assert_eq!(page.next().map(Cursor::as_str), Some("n"));
    let full: Vec<String> = (0..100)
        .map(|n| format!(r#"{{"id":"{}","author":{{"id":"9"}}}}"#, 200 - n))
        .collect();
    let page = discord()
        .read_replies(
            &account(Vendor::Discord, "9"),
            &message(Vendor::Discord, "200"),
            &response(200, &[], format!("[{}]", full.join(","))),
        )
        .unwrap();
    assert_eq!(page.found().len(), 99);
    assert!(
        page.found()
            .iter()
            .all(|found| found.replies_to() == Some("200"))
    );
    assert_eq!(page.next().map(Cursor::as_str), Some("101"));
    assert_eq!(
        discord()
            .read_replies(
                &account(Vendor::Discord, "9"),
                &message(Vendor::Discord, "200"),
                &response(200, &[], "{}"),
            )
            .unwrap_err()
            .reason(),
        Kind::Refused
    );
}

#[test]
fn a_message_or_its_replies_written_as_no_list_are_refused_not_read_as_none() {
    let slack_bot = account(Vendor::Slack, "B1");
    let discord_bot = account(Vendor::Discord, "9");
    let root = message(Vendor::Slack, "1.2");
    let refused = |error: Error| {
        assert_eq!((error.reason(), error.status()), (Kind::Refused, Some(200)));
    };
    let slack_message = json!({ "bot_id": "B1", "ts": "1.2", "thread_ts": "1.2" });
    let discord_message = json!({ "id": "31", "author": { "id": "9" } });
    for (messages, page) in no_lists(&slack_message)
        .into_iter()
        .zip(no_lists(&discord_message))
    {
        let slack_page = response(
            200,
            &[],
            json!({ "ok": true, "messages": messages }).to_string(),
        );
        refused(
            slack()
                .read_message(&slack_bot, &root, &slack_page)
                .unwrap_err(),
        );
        refused(
            slack()
                .read_replies(&slack_bot, &root, &slack_page)
                .unwrap_err(),
        );
        let discord_page = response(200, &[], page.to_string());
        let thread = message(Vendor::Discord, "30");
        refused(
            discord()
                .read_replies(&discord_bot, &thread, &discord_page)
                .unwrap_err(),
        );
    }
}
