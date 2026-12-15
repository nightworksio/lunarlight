//! A Discord message read with the thread it is in.

use lunarlight_testkit::exchange::response as answer;

use super::*;

/// A Discord forum, by a bot's token.
fn bot() -> Target {
    Target::discord(secret("t"), "1566184281406177531").unwrap()
}

#[test]
fn a_bot_s_forum_post_is_read_as_its_message_in_the_thread_it_opened() {
    let posted = bot()
        .read(&answer(
            201,
            &[],
            r#"{"id":"1566200000000000020","type":11,"parent_id":"1566184281406177531","message":{"id":"1566200000000000020","channel_id":"1566200000000000020"}}"#,
        ))
        .unwrap();
    assert_eq!(posted.id(), Some("1566200000000000020"));
    assert_eq!(posted.thread(), Some("1566200000000000020"));
}

#[test]
fn a_bot_s_message_is_in_a_thread_where_its_channel_is_not_the_bot_s() {
    let posted = bot()
        .read(&answer(
            200,
            &[],
            r#"{"id":"1566200000000000021","channel_id":"1566200000000000020"}"#,
        ))
        .unwrap();
    assert_eq!(posted.thread(), Some("1566200000000000020"));
    let posted = bot()
        .read(&answer(
            200,
            &[],
            r#"{"id":"1566200000000000021","channel_id":"1566184281406177531"}"#,
        ))
        .unwrap();
    assert_eq!(posted.thread(), None);
    let posted = bot()
        .read(&answer(200, &[], r#"{"id":"1566200000000000021"}"#))
        .unwrap();
    assert_eq!(posted.thread(), None);
}

#[test]
fn a_forum_answer_whose_message_names_no_id_keeps_no_id() {
    let posted = bot()
        .read(&answer(
            201,
            &[],
            r#"{"id":"1566200000000000020","message":{"content":""}}"#,
        ))
        .unwrap();
    assert_eq!(posted.id(), None);
    assert_eq!(posted.thread(), Some("1566200000000000020"));
}

#[test]
fn a_webhook_s_message_is_in_a_thread_it_opened_or_its_url_names() {
    let hook = Target::discord_webhook(secret("https://discord.com/api/webhooks/1/x")).unwrap();
    let opened = hook
        .read(&answer(
            200,
            &[],
            r#"{"id":"1566200000000000020","channel_id":"1566200000000000020"}"#,
        ))
        .unwrap();
    assert_eq!(opened.thread(), Some("1566200000000000020"));
    let plain = hook
        .read(&answer(
            200,
            &[],
            r#"{"id":"1566200000000000021","channel_id":"1566184281406177531"}"#,
        ))
        .unwrap();
    assert_eq!(plain.thread(), None);
    let in_thread = Target::discord_webhook(secret(
        "https://discord.com/api/webhooks/1/x?thread_id=1566200000000000020",
    ))
    .unwrap();
    let later = in_thread
        .read(&answer(
            200,
            &[],
            r#"{"id":"1566200000000000021","channel_id":"1566200000000000020"}"#,
        ))
        .unwrap();
    assert_eq!(later.thread(), Some("1566200000000000020"));
}

#[test]
fn a_thread_not_written_as_a_snowflake_is_not_kept() {
    let posted = bot()
        .read(&answer(
            200,
            &[],
            r#"{"id":"1566200000000000021","channel_id":"../1"}"#,
        ))
        .unwrap();
    assert_eq!(posted.id(), Some("1566200000000000021"));
    assert_eq!(posted.thread(), None);
}

#[test]
fn another_vendor_s_message_is_in_no_thread() {
    let posted = Target::slack(secret("t"), "C1")
        .unwrap()
        .read(&answer(
            200,
            &[],
            r#"{"ok":true,"ts":"1503435956.000247","channel_id":"C2"}"#,
        ))
        .unwrap();
    assert_eq!(posted.thread(), None);
}

#[test]
fn a_message_is_kept_in_its_thread_where_both_are_discord_ids() {
    let kept = Posted::kept_in_thread(
        Vendor::Discord,
        "1566200000000000021",
        "1566200000000000020",
    )
    .unwrap();
    assert_eq!(
        (kept.vendor(), kept.id(), kept.thread()),
        (
            Vendor::Discord,
            Some("1566200000000000021"),
            Some("1566200000000000020")
        )
    );
    assert_eq!(Posted::kept(Vendor::Discord, "1").unwrap().thread(), None);
    for (vendor, id, thread) in [
        (Vendor::Discord, "1", "x"),
        (Vendor::Discord, "x", "1"),
        (Vendor::Discord, "1", ""),
        (Vendor::Slack, "1503435956.000247", "1"),
        (Vendor::Matrix, "$e", "1"),
        (Vendor::Mastodon, "109372843234", "109372843233"),
    ] {
        assert_eq!(
            Posted::kept_in_thread(vendor, id, thread)
                .unwrap_err()
                .reason(),
            Kind::BadId
        );
    }
}

#[test]
fn a_slack_or_matrix_reply_is_kept_in_the_thread_of_its_root() {
    for (vendor, id, root) in [
        (Vendor::Slack, "1503435957.000300", "1503435956.000247"),
        (Vendor::Matrix, "$reply:m.example", "$root:m.example"),
    ] {
        let kept = Posted::kept_in_thread(vendor, id, root).unwrap();
        assert_eq!((kept.id(), kept.thread()), (Some(id), Some(root)));
    }
}
