use serde_json::json;

use super::*;
use crate::Limits;
use crate::answer::MOST_ANSWER_BYTES;
use crate::testing::{discord, mastodon, matrix, secret, sent, slack};
use crate::vendor::MOST_MATRIX_CONTENT_BYTES;

const MESSAGE: &str = "1566200000000000020";
const THREAD: &str = "1566200000000000030";
/// A line in Discord's markup that Markdown would escape once more.
const LINE: &str = "**Ann** approved <@80351110224678912>'s [release](https://example.org/r) \\*";

fn posted(id: &str) -> Posted {
    Posted::kept(Vendor::Discord, id).unwrap()
}

fn in_thread(id: &str, thread: &str) -> Posted {
    Posted::kept_in_thread(Vendor::Discord, id, thread).unwrap()
}

#[test]
fn a_written_line_is_posted_in_the_thread_as_it_is_and_pings_no_one() {
    let key = IdempotencyKey::new("line-1").unwrap();
    let opened = in_thread(MESSAGE, MESSAGE);
    let request = discord()
        .note_written(&opened, LINE, Noting::InThread, Some(&key))
        .unwrap();
    assert!(request.repeatable);
    assert_eq!(
        sent(&request),
        (
            Method::Post,
            format!("https://discord.com/api/v10/channels/{MESSAGE}/messages"),
            json!({
                "content": LINE,
                "allowed_mentions": { "parse": [] },
                "nonce": "line-1",
                "enforce_nonce": true,
            })
        )
    );
    assert_eq!(
        lunarlight_testkit::exchange::header(&request, "authorization").as_deref(),
        Some("Bot hidden")
    );
    // The same line read as Markdown is escaped, and says something else.
    let (_, _, noted) = sent(
        &discord()
            .note(&opened, LINE, Noting::InThread, None)
            .unwrap(),
    );
    assert_ne!(noted["content"], LINE);
    let inside = in_thread("1566200000000000031", THREAD);
    let unkeyed = discord()
        .note_written(&inside, LINE, Noting::InThread, None)
        .unwrap();
    assert!(!unkeyed.repeatable);
    let (_, url, body) = sent(&unkeyed);
    assert_eq!(
        url,
        format!("https://discord.com/api/v10/channels/{THREAD}/messages")
    );
    assert_eq!(body.get("nonce"), None);
    assert_eq!(body.get("message_reference"), None);
    let forum = Target::discord_forum(secret("hidden"), "222").unwrap();
    let (_, url, _) = sent(
        &forum
            .note_written(&posted(THREAD), LINE, Noting::InThread, None)
            .unwrap(),
    );
    assert_eq!(
        url,
        format!("https://discord.com/api/v10/channels/{THREAD}/messages")
    );
}

#[test]
fn a_written_line_replies_to_the_message_where_it_is() {
    let (_, url, body) = sent(
        &discord()
            .note_written(&posted(MESSAGE), LINE, Noting::Quoting, None)
            .unwrap(),
    );
    assert_eq!(url, "https://discord.com/api/v10/channels/222/messages");
    assert_eq!(
        body,
        json!({
            "content": LINE,
            "allowed_mentions": { "parse": [] },
            "message_reference": { "message_id": MESSAGE, "fail_if_not_exists": false },
        })
    );
    // A message posted into a thread is replied to there.
    let inside = in_thread("1566200000000000031", THREAD);
    let (_, url, body) = sent(
        &discord()
            .note_written(&inside, LINE, Noting::Quoting, None)
            .unwrap(),
    );
    assert_eq!(
        url,
        format!("https://discord.com/api/v10/channels/{THREAD}/messages")
    );
    assert_eq!(
        body["message_reference"]["message_id"],
        "1566200000000000031"
    );
    // One a thread was opened under is still in its channel.
    let opened = in_thread(MESSAGE, MESSAGE);
    let (_, url, _) = sent(
        &discord()
            .note_written(&opened, LINE, Noting::Quoting, None)
            .unwrap(),
    );
    assert_eq!(url, "https://discord.com/api/v10/channels/222/messages");
}

#[test]
fn what_no_discord_bot_says_so_is_refused() {
    let message = posted(MESSAGE);
    let refused = |target: &Target, message: &Posted, noting: Noting| {
        let error = target
            .note_written(message, LINE, noting, None)
            .unwrap_err();
        (error.reason(), error.vendor())
    };
    let discord_s = Some(Vendor::Discord);
    assert_eq!(
        refused(&discord(), &message, Noting::InThread),
        (Kind::Unthreaded, discord_s)
    );
    assert_eq!(
        refused(&discord(), &message, Noting::InThreadAndChannel),
        (Kind::Unsupported, discord_s)
    );
    let hook = Target::discord_webhook(secret("https://discord.com/api/webhooks/1/x")).unwrap();
    assert_eq!(
        refused(&hook, &message, Noting::Quoting),
        (Kind::Unsupported, discord_s)
    );
    let status = Posted::kept(Vendor::Mastodon, "103").unwrap();
    assert_eq!(
        refused(&mastodon(), &status, Noting::Quoting),
        (Kind::Unsupported, Some(Vendor::Mastodon))
    );
    // Discord shows no HTML, so a line with any is not one of its own.
    let marked = Written::new(LINE).with_html("<b>Ann</b>");
    let error = discord()
        .note_written(&in_thread(MESSAGE, MESSAGE), marked, Noting::InThread, None)
        .unwrap_err();
    assert_eq!(
        (error.reason(), error.vendor()),
        (Kind::Unsupported, discord_s)
    );
    let ts = Posted::kept(Vendor::Slack, TS).unwrap();
    assert_eq!(
        refused(&discord(), &ts, Noting::Quoting),
        (Kind::BadId, discord_s)
    );
}

#[test]
fn a_written_line_is_never_cut_and_one_too_long_is_refused_with_its_sizes() {
    let message = posted(MESSAGE);
    let said = |target: &Target, line: &str| {
        target
            .note_written(&message, line, Noting::Quoting, None)
            .map_err(|error| (error.reason(), error.sizes()))
    };
    let most = MOST_DISCORD_CONTENT_CHARS;
    let whole = "\u{e9}".repeat(most);
    let request = said(&discord(), &whole).unwrap();
    assert_eq!(sent(&request).2["content"], whole.as_str());
    let over = most.saturating_add(1);
    assert_eq!(
        said(&discord(), &"\u{e9}".repeat(over)).unwrap_err(),
        (Kind::TooNarrow, Some((over, most)))
    );
    // The target's own bound of a later message's text holds the line.
    let narrow = discord().limits(Limits::new().rest(4));
    assert_eq!(
        sent(&said(&narrow, "\u{e9}\u{e9}\u{e9}\u{e9}").unwrap()).2["content"],
        "\u{e9}\u{e9}\u{e9}\u{e9}"
    );
    assert_eq!(
        said(&narrow, "\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}").unwrap_err(),
        (Kind::TooNarrow, Some((5, 4)))
    );
    // And its own bound of a whole message holds the request.
    let bytes = said(&discord(), LINE).unwrap().body.len();
    let fitting = discord().limits(Limits::new().message(bytes));
    assert_eq!(said(&fitting, LINE).unwrap().body.len(), bytes);
    let under = bytes.saturating_sub(1);
    let tight = discord().limits(Limits::new().message(under));
    assert_eq!(
        said(&tight, LINE).unwrap_err(),
        (Kind::TooNarrow, Some((bytes, under)))
    );
}

const EVENT: &str = "$event:m.example";
const ROOT: &str = "$root:m.example";
const SEND: &str =
    "https://m.example/_matrix/client/v3/rooms/%21room%3Am.example/send/m.room.message/";

fn event() -> Posted {
    Posted::kept(Vendor::Matrix, EVENT).unwrap()
}

#[test]
fn a_written_line_is_a_text_with_the_html_it_is_given() {
    let plain = Written::from("Done");
    assert_eq!((plain.text(), plain.html()), ("Done", None));
    assert_eq!(Written::from(&"Done".to_owned()), plain);
    assert_eq!(plain, Written::new("Done"));
    let marked = plain.with_html("<b>Done</b>");
    assert_eq!(
        (marked.text(), marked.html()),
        ("Done", Some("<b>Done</b>"))
    );
    assert_ne!(plain, marked);
}

#[test]
fn a_matrix_line_is_sent_as_it_is_written_in_the_thread_of_its_message() {
    let line = "Ann *reran* it <@room>";
    let html = "Ann <em>reran</em> it &lt;@room&gt;";
    let key = IdempotencyKey::new("told 1/a").unwrap();
    let keyed = matrix()
        .note_written(
            &event(),
            Written::new(line).with_html(html),
            Noting::InThread,
            Some(&key),
        )
        .unwrap();
    assert_eq!(
        sent(&keyed),
        (
            Method::Put,
            format!("{SEND}told%201%2Fa"),
            json!({
                "msgtype": "m.notice",
                "body": line,
                "format": "org.matrix.custom.html",
                "formatted_body": html,
                "m.mentions": {},
                "m.relates_to": {
                    "rel_type": "m.thread",
                    "event_id": EVENT,
                    "is_falling_back": true,
                    "m.in_reply_to": { "event_id": EVENT },
                },
            })
        )
    );
    assert!(keyed.repeatable);
    assert_eq!(keyed.most, Some(MOST_ANSWER_BYTES));
    assert_eq!(
        lunarlight_testkit::exchange::header(&keyed, "authorization").as_deref(),
        Some("Bearer hidden")
    );
    assert_eq!(
        lunarlight_testkit::exchange::header(&keyed, "content-type").as_deref(),
        Some("application/json; charset=utf-8")
    );
}

#[test]
fn a_matrix_line_with_no_html_is_its_body_alone_and_a_reply_is_answered_under_its_root() {
    let reply = Posted::kept_in_thread(Vendor::Matrix, EVENT, ROOT).unwrap();
    let (_, _, threaded) = sent(
        &matrix()
            .note_written(&reply, "Done", Noting::InThread, None)
            .unwrap(),
    );
    assert_eq!(
        threaded,
        json!({
            "msgtype": "m.notice",
            "body": "Done",
            "m.mentions": {},
            "m.relates_to": {
                "rel_type": "m.thread",
                "event_id": ROOT,
                "is_falling_back": true,
                "m.in_reply_to": { "event_id": EVENT },
            },
        })
    );
    let (_, _, quoting) = sent(
        &matrix()
            .note_written(&reply, "Done", Noting::Quoting, None)
            .unwrap(),
    );
    assert_eq!(
        quoting["m.relates_to"],
        json!({ "m.in_reply_to": { "event_id": EVENT } })
    );
}

#[test]
fn a_matrix_line_under_no_key_is_sent_under_one_drawn_from_its_message_and_its_content() {
    let drawn = |message: &Posted, line: Written<'_>, noting: Noting| {
        let request = matrix().note_written(message, line, noting, None).unwrap();
        assert!(request.repeatable);
        let url = request.url.expose().to_string();
        url.strip_prefix(SEND).unwrap_or(&url).to_owned()
    };
    let done = Written::new("Done");
    let first = drawn(&event(), done, Noting::InThread);
    assert_eq!(first.len(), 32, "{first}");
    assert!(
        first.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "{first}"
    );
    assert_eq!(first, drawn(&event(), done, Noting::InThread));
    let other = Posted::kept(Vendor::Matrix, ROOT).unwrap();
    for (what, differing) in [
        (
            "the line",
            drawn(&event(), Written::new("Undone"), Noting::InThread),
        ),
        (
            "its html",
            drawn(&event(), done.with_html("<b>Done</b>"), Noting::InThread),
        ),
        ("the way", drawn(&event(), done, Noting::Quoting)),
        ("the message", drawn(&other, done, Noting::InThread)),
    ] {
        assert_ne!(first, differing, "{what}");
    }
    // A note of the same words is another transaction: a homeserver that
    // took the one never answers the other with it.
    let noted = matrix()
        .note(&event(), "Done", Noting::InThread, None)
        .unwrap();
    assert_ne!(noted.url.expose().to_string(), format!("{SEND}{first}"));
}

#[test]
fn a_matrix_line_is_held_to_what_a_message_may_be() {
    let content = |target: &Target, line: &str| {
        target
            .note_written(&event(), line, Noting::InThread, None)
            .map(|request| request.body.len())
            .map_err(|error| (error.reason(), error.sizes()))
    };
    let most = MOST_MATRIX_CONTENT_BYTES;
    let empty = content(&matrix(), "").unwrap();
    let room = most - empty;
    assert_eq!(content(&matrix(), &"x".repeat(room)), Ok(most));
    assert_eq!(
        content(&matrix(), &"x".repeat(room + 1)),
        Err((Kind::TooNarrow, Some((most + 1, most))))
    );
    // The target's own bound is the one held, where it sets one.
    let done = content(&matrix(), "Done").unwrap();
    let fitting = matrix().limits(Limits::new().message(done));
    assert_eq!(content(&fitting, "Done"), Ok(done));
    let tight = matrix().limits(Limits::new().message(done - 1));
    assert_eq!(
        content(&tight, "Done"),
        Err((Kind::TooNarrow, Some((done, done - 1))))
    );
    let wide = matrix().limits(Limits::new().message(most + 1));
    assert_eq!(content(&wide, &"x".repeat(room + 1)), Ok(most + 1));
}

#[test]
fn a_matrix_room_is_told_a_line_about_its_own_message_in_a_way_it_has() {
    let refused = |message: &Posted, noting: Noting| {
        let error = matrix()
            .note_written(message, "Done", noting, None)
            .unwrap_err();
        (error.reason(), error.vendor())
    };
    assert_eq!(
        refused(&event(), Noting::InThreadAndChannel),
        (Kind::Unsupported, Some(Vendor::Matrix))
    );
    assert_eq!(
        refused(&posted("333"), Noting::InThread),
        (Kind::BadId, Some(Vendor::Matrix))
    );
    // A target that says no line says so before it looks at whose the
    // message is.
    let error = mastodon()
        .note_written(&event(), "Done", Noting::InThread, None)
        .unwrap_err();
    assert_eq!(error.reason(), Kind::Unsupported);
}

const TS: &str = "1503435956.000247";

fn ts() -> Posted {
    Posted::kept(Vendor::Slack, TS).unwrap()
}

#[test]
fn a_slack_line_is_a_reply_as_it_is_written_and_goes_to_the_channel_where_it_is_asked_to() {
    let line = "*ann* reran <https://example.org/r|the build> &amp; it passed";
    let key = IdempotencyKey::new("line-1").unwrap();
    let mut said = json!({
        "channel": "C0123",
        "thread_ts": TS,
        "text": line,
        "unfurl_links": false,
        "unfurl_media": false,
    });
    let url = "https://slack.com/api/chat.postMessage".to_owned();
    // Slack takes no key, so a line under one is not sent again.
    for key in [None, Some(&key)] {
        let request = slack()
            .note_written(&ts(), line, Noting::InThread, key)
            .unwrap();
        assert!(!request.repeatable);
        assert_eq!(request.most, Some(MOST_ANSWER_BYTES));
        assert_eq!(sent(&request), (Method::Post, url.clone(), said.clone()));
    }
    let both = slack()
        .in_team("T0123")
        .unwrap()
        .note_written(&ts(), line, Noting::InThreadAndChannel, None)
        .unwrap();
    said["reply_broadcast"] = json!(true);
    said["team_id"] = json!("T0123");
    assert_eq!(sent(&both), (Method::Post, url, said));
    assert_eq!(
        lunarlight_testkit::exchange::header(&both, "authorization").as_deref(),
        Some("Bearer xoxb-hidden")
    );
    // A line about a reply is said in the reply's own thread.
    let reply = Posted::kept_in_thread(Vendor::Slack, "1503435957.000100", TS).unwrap();
    let request = slack()
        .note_written(&reply, line, Noting::InThread, None)
        .unwrap();
    assert_eq!(sent(&request).2["thread_ts"], TS);
}

#[test]
fn a_slack_line_is_held_to_one_message_and_to_the_ways_slack_has() {
    let refused = |target: &Target, message: &Posted, line: Written<'_>, noting: Noting| {
        let error = target
            .note_written(message, line, noting, None)
            .unwrap_err();
        assert_eq!(error.vendor(), Some(Vendor::Slack));
        (error.reason(), error.sizes())
    };
    let done = Written::new("Done");
    let hook = Target::slack_webhook(secret("https://hooks.slack.com/x")).unwrap();
    let marked = done.with_html("<b>Done</b>");
    for (target, line, noting) in [
        (&slack(), done, Noting::Quoting),
        (&slack(), marked, Noting::InThread),
        (&hook, done, Noting::InThread),
    ] {
        assert_eq!(
            refused(target, &ts(), line, noting),
            (Kind::Unsupported, None)
        );
    }
    assert_eq!(
        refused(&slack(), &event(), done, Noting::InThread),
        (Kind::BadId, None)
    );
    let most = MOST_SLACK_TEXT_CHARS;
    let whole = "\u{e9}".repeat(most);
    let request = slack()
        .note_written(&ts(), &whole, Noting::InThread, None)
        .unwrap();
    assert_eq!(sent(&request).2["text"], whole.as_str());
    let over = format!("{whole}\u{e9}");
    assert_eq!(
        refused(&slack(), &ts(), Written::new(&over), Noting::InThread),
        (Kind::TooNarrow, Some((most + 1, most)))
    );
    // The target's own bounds, of the text and of the whole message.
    let narrow = slack().limits(Limits::new().rest(3));
    assert_eq!(
        refused(&narrow, &ts(), done, Noting::InThread),
        (Kind::TooNarrow, Some((4, 3)))
    );
    let bytes = slack()
        .note_written(&ts(), done, Noting::InThread, None)
        .unwrap()
        .body
        .len();
    let fitting = slack().limits(Limits::new().message(bytes));
    assert!(
        fitting
            .note_written(&ts(), done, Noting::InThread, None)
            .is_ok()
    );
    let tight = slack().limits(Limits::new().message(bytes - 1));
    assert_eq!(
        refused(&tight, &ts(), done, Noting::InThread),
        (Kind::TooNarrow, Some((bytes, bytes - 1)))
    );
}
