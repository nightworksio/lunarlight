use lunarlight_testkit::exchange::response;
use serde_json::{Value as Json, json};

use super::*;
use crate::testing::{discord, matrix, no_lists, slack};

fn account(vendor: Vendor, id: &str) -> Account {
    Account::kept(vendor, id).unwrap()
}

#[test]
fn a_channel_s_pins_are_asked_for_page_by_page() {
    let url = |target: &Target, cursor: Option<&str>| {
        target
            .pinned_messages(cursor.map(Cursor::new).as_ref())
            .map(|request| request.url.expose().as_str().to_owned())
    };
    assert_eq!(
        url(&discord(), None).unwrap(),
        "https://discord.com/api/v10/channels/222/messages/pins?limit=50"
    );
    assert_eq!(
        url(&discord(), Some("2026-10-31T12:00:02+00:00")).unwrap(),
        "https://discord.com/api/v10/channels/222/messages/pins?limit=50&before=2026-10-31T12%3A00%3A02%2B00%3A00"
    );
    assert_eq!(
        url(&slack(), None).unwrap(),
        "https://slack.com/api/pins.list?channel=C0123"
    );
    assert_eq!(
        slack().pinned_messages(None).unwrap().most,
        Some(MOST_PAGE_BYTES)
    );
    for (target, cursor) in [(slack(), Some("x")), (matrix(), None)] {
        assert_eq!(
            url(&target, cursor).unwrap_err().reason(),
            Kind::Unsupported
        );
    }
}

#[test]
fn a_page_of_discord_s_pins_finds_the_bot_s_own_and_goes_on_before_the_last() {
    let pin = |id: &str, author: &str, at: &str| json!({ "pinned_at": at, "message": { "id": id, "author": { "id": author } } });
    let body = |more: bool| {
        json!({
            "items": [pin("30", "9", "2026-11-01T00:00:00+00:00"), pin("29", "8", "2026-10-31T00:00:00+00:00")],
            "has_more": more,
        })
        .to_string()
    };
    let bot = account(Vendor::Discord, "9");
    let page = discord()
        .read_pinned_messages(&bot, &response(200, &[], body(true)))
        .unwrap();
    let read: Vec<_> = page
        .found()
        .iter()
        .map(|found| (found.posted().id(), found.pinned()))
        .collect();
    assert_eq!(read, [(Some("30"), Some(true))]);
    assert_eq!(
        page.next().map(Cursor::as_str),
        Some("2026-10-31T00:00:00+00:00")
    );
    let last = discord()
        .read_pinned_messages(&bot, &response(200, &[], body(false)))
        .unwrap();
    assert_eq!(last.next(), None);
    assert_eq!(
        discord()
            .read_pinned_messages(&bot, &response(200, &[], "[]"))
            .unwrap_err()
            .reason(),
        Kind::Refused
    );
}

#[test]
fn slack_s_pins_are_the_bot_s_own_messages_pinned_in_the_channel() {
    let body = json!({
        "ok": true,
        "items": [
            { "type": "message", "channel": "C0123", "message": { "bot_id": "B1", "ts": "1.2" } },
            { "type": "message", "message": { "bot_id": "B1", "ts": "1.3" } },
            { "type": "message", "channel": "C9", "message": { "bot_id": "B1", "ts": "1.4" } },
            { "type": "message", "channel": "C0123", "message": { "bot_id": "B2", "ts": "1.5" } },
            { "type": "file", "channel": "C0123", "file": { "id": "F1" } },
        ],
    })
    .to_string();
    let page = slack()
        .read_pinned_messages(&account(Vendor::Slack, "B1"), &response(200, &[], body))
        .unwrap();
    let read: Vec<_> = page
        .found()
        .iter()
        .map(|found| (found.posted().id(), found.pinned()))
        .collect();
    assert_eq!(read, [(Some("1.2"), Some(true)), (Some("1.3"), Some(true))]);
    assert_eq!(page.next(), None);
}

#[test]
fn a_forum_s_pinned_posts_are_the_bot_s_threads_discord_marks_as_pinned() {
    let forum = Target::discord(crate::testing::secret("hidden"), "500").unwrap();
    assert_eq!(
        forum.pinned_posts("600").unwrap().url.expose().as_str(),
        "https://discord.com/api/v10/guilds/600/threads/active"
    );
    assert_eq!(
        forum.pinned_posts("a server").unwrap_err().reason(),
        Kind::BadId
    );
    assert_eq!(
        slack().pinned_posts("600").unwrap_err().reason(),
        Kind::Unsupported
    );
    let thread = |id: &str, parent: &str, owner: &str, flags: Option<u64>| {
        let mut thread = json!({
            "id": id, "parent_id": parent, "owner_id": owner,
            "thread_metadata": { "archived": false, "locked": true },
        });
        if let Some(flags) = flags {
            thread["flags"] = json!(flags);
        }
        thread
    };
    let body = json!({
        "threads": [
            thread("41", "500", "9", Some(2)),
            thread("42", "500", "9", Some(18)),
            thread("43", "500", "9", Some(16)),
            thread("44", "500", "9", None),
            thread("45", "500", "8", Some(2)),
            thread("46", "501", "9", Some(2)),
        ],
        "members": [],
    })
    .to_string();
    let posts = forum
        .read_pinned_posts(&account(Vendor::Discord, "9"), &response(200, &[], body))
        .unwrap();
    let read: Vec<_> = posts
        .iter()
        .map(|found| {
            (
                found.posted().id(),
                found.posted().thread(),
                found.pinned(),
                found.thread().map(|thread| (thread.id(), thread.locked())),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            (Some("41"), Some("41"), Some(true), Some(("41", true))),
            (Some("42"), Some("42"), Some(true), Some(("42", true))),
        ]
    );
    assert_eq!(
        slack()
            .read_pinned_posts(&account(Vendor::Slack, "B1"), &response(200, &[], "{}"))
            .unwrap_err()
            .reason(),
        Kind::Unsupported
    );
}

#[test]
fn a_target_that_reads_back_and_lists_no_pins_reads_none() {
    let room = account(Vendor::Matrix, "@bot:m.example");
    let answer = response(200, &[], json!({ "pinned": [] }).to_string());
    let error = matrix().read_pinned_messages(&room, &answer).unwrap_err();
    assert_eq!(error.reason(), Kind::Unsupported);
    let status = account(Vendor::Mastodon, "14715");
    let error = crate::testing::mastodon()
        .read_pinned_messages(&status, &response(200, &[], "[]"))
        .unwrap_err();
    assert_eq!(error.reason(), Kind::Unsupported);
}

#[test]
fn pins_or_posts_written_as_no_list_are_refused_not_read_as_none() {
    let slack_pin = json!({ "type": "message", "message": { "bot_id": "B1", "ts": "1.2" } });
    let discord_pin = json!({ "pinned_at": "2026-11-01T00:00:00+00:00", "message": { "id": "30", "author": { "id": "9" } } });
    let post = json!({ "id": "41", "parent_id": "222", "owner_id": "9", "flags": 2 });
    let refused = |error: Error| {
        assert_eq!((error.reason(), error.status()), (Kind::Refused, Some(200)));
    };
    let slack_bot = account(Vendor::Slack, "B1");
    let discord_bot = account(Vendor::Discord, "9");
    for ((slack_pins, discord_pins), posts) in no_lists(&slack_pin)
        .into_iter()
        .zip(no_lists(&discord_pin))
        .zip(no_lists(&post))
    {
        let answer = |body: Json| response(200, &[], body.to_string());
        let pins = answer(json!({ "ok": true, "items": slack_pins }));
        refused(slack().read_pinned_messages(&slack_bot, &pins).unwrap_err());
        let pins = answer(json!({ "items": discord_pins, "has_more": false }));
        refused(
            discord()
                .read_pinned_messages(&discord_bot, &pins)
                .unwrap_err(),
        );
        let posts = answer(json!({ "threads": posts, "members": [] }));
        refused(
            discord()
                .read_pinned_posts(&discord_bot, &posts)
                .unwrap_err(),
        );
    }
}
