//! A Slack post that landed, read however long the answer to it is, with
//! the channel it names.

use lunarlight_testkit::exchange::response as answer;

use super::*;

/// Slack's answer to a post, repeating a message whose text is `text`.
fn repeating(text: &str) -> String {
    format!(
        r#"{{"ok":true,"channel":"C0123456789","ts":"1503435956.000247","message":{{"text":"{text}"}}}}"#
    )
}

#[test]
fn a_slack_post_that_landed_is_read_however_long_the_message_it_repeats_is() {
    let [hook, slack, ..] = targets();
    let bare = repeating("").len();
    let whole = "a".repeat(MOST_ANSWER_BYTES.saturating_sub(bare));
    let posted = slack.read(&answer(200, &[], repeating(&whole))).unwrap();
    assert_eq!(posted.id(), Some("1503435956.000247"));
    assert_eq!(posted.channel(), Some("C0123456789"));
    // One byte more is not read, and is a post that landed all the same,
    // whether the client handed it over or read less of it.
    let over = answer(200, &[], repeating(&format!("{whole}a")));
    let mut unread = answer(200, &[], "");
    unread.body = None;
    for landed in [&over, &unread] {
        let posted = slack.read(landed).unwrap();
        assert_eq!((posted.id(), posted.channel()), (None, None));
    }
    // A refusal says so by its status, however long it is.
    unread.status = 500;
    assert_eq!(refused(&slack, &unread).0, Kind::Down);
    // An answer that is read and says nothing of a post is no post.
    for said in ["", "{}", r#"{"ok":"true"}"#] {
        let refusal = refused(&slack, &answer(200, &[], said));
        assert_eq!(refusal, (Kind::Refused, None, None), "{said}");
    }
    // A webhook's answer names no channel.
    let posted = hook.read(&answer(200, &[], repeating("a"))).unwrap();
    assert_eq!(posted.channel(), None);
}

#[test]
fn a_slack_post_is_read_whose_message_nests_its_blocks() {
    let [_, slack, ..] = targets();
    let nested = format!("{}1{}", r#"{"a":["#.repeat(20), "]}".repeat(20));
    let said = format!(r#"{{"ok":true,"ts":"1.2","message":{nested}}}"#);
    assert_eq!(
        slack.read(&answer(200, &[], said)).unwrap().id(),
        Some("1.2")
    );
}

#[test]
fn a_slack_post_names_its_channel_where_the_answer_names_one_by_its_id() {
    let [_, slack, _, discord, ..] = targets();
    let read = |target: &Target, channel: &str| {
        let said = format!(r#"{{"ok":true,"ts":"1.2","channel":"{channel}"}}"#);
        let posted = target.read(&answer(200, &[], said)).unwrap();
        posted.channel().map(ToOwned::to_owned)
    };
    for channel in ["C0123456789", "D0123456789", "G0123456789"] {
        assert_eq!(read(&slack, channel).as_deref(), Some(channel));
    }
    for channel in ["", "releases", "U0123456789", "C1"] {
        assert_eq!(read(&slack, channel), None, "{channel}");
    }
    assert_eq!(read(&discord, "C0123456789"), None);
    assert_eq!(Posted::kept(Vendor::Slack, "1.2").unwrap().channel(), None);
}
