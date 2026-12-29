use lunarlight_http::Method;
use lunarlight_testkit::exchange::header;
use serde_json::json;

use super::*;
use crate::answer::MOST_ANSWER_BYTES;
use crate::inbox::MOST_SLACK_ANSWERS;
use crate::testing::{bodies, matrix as room, secret, slack};
use crate::{ANSWER_PARTS, Limits, MOST_ANSWER_PARTS, Style};

const ROOM: &str = "!asked:m.example";
const EVENT: &str = "$cmd:m.example";
const ROOT: &str = "$root:m.example";
const SEND: &str =
    "https://m.example/_matrix/client/v3/rooms/%21asked%3Am.example/send/m.room.message/";

fn reply(thread: Option<&str>) -> Reply {
    Reply::kept(ROOM, EVENT, thread).unwrap()
}

fn urls(requests: &[Request]) -> Vec<String> {
    requests
        .iter()
        .map(|request| request.url.expose().to_string())
        .collect()
}

fn refused(result: Result<Vec<Request>, Error>) -> (Kind, Option<(usize, usize)>) {
    let error = result.unwrap_err();
    assert_eq!(error.vendor(), Some(Vendor::Matrix));
    (error.reason(), error.sizes())
}

#[test]
fn a_reply_kept_is_made_of_a_room_an_event_and_the_thread_it_was_given_in() {
    let kept = reply(Some(ROOT));
    assert_eq!(kept.vendor(), Vendor::Matrix);
    let To::Matrix {
        room,
        event,
        thread,
    } = &kept.to
    else {
        unreachable!("{kept:?}")
    };
    assert_eq!(
        (room.as_str(), event.as_str(), thread.as_deref()),
        (ROOM, EVENT, Some(ROOT))
    );
    assert!(matches!(&reply(None).to, To::Matrix { thread: None, .. }));
    let refused = |room: &str, event: &str, thread: Option<&str>| {
        let error = Reply::kept(room, event, thread).unwrap_err();
        (error.reason(), error.vendor())
    };
    let matrix = Some(Vendor::Matrix);
    for place in ["", "!", "#asked:m.example", "asked:m.example", "!a b:m"] {
        assert_eq!(
            refused(place, EVENT, None),
            (Kind::BadPlace, matrix),
            "{place}"
        );
    }
    assert_eq!(refused(ROOM, "", None), (Kind::BadId, matrix));
    assert_eq!(refused(ROOM, EVENT, Some("")), (Kind::BadId, matrix));
    // A room that is none is said before an event that is none.
    assert_eq!(refused("asked", "", None), (Kind::BadPlace, matrix));
}

#[test]
fn an_answer_written_is_sent_part_by_part_as_it_is_written() {
    let parts = [
        Written::new("*Ready* <@room>").with_html("<em>Ready</em> &lt;@room&gt;"),
        Written::new("Done"),
    ];
    let requests = room()
        .answer_written(&reply(None), &parts, Seen::Asker)
        .unwrap();
    let thread = json!({
        "rel_type": "m.thread", "event_id": EVENT, "is_falling_back": true,
        "m.in_reply_to": { "event_id": EVENT },
    });
    assert_eq!(
        bodies(&requests),
        [
            json!({
                "msgtype": "m.notice",
                "body": "*Ready* <@room>",
                "format": "org.matrix.custom.html",
                "formatted_body": "<em>Ready</em> &lt;@room&gt;",
                "m.mentions": {},
                "m.relates_to": thread,
            }),
            json!({
                "msgtype": "m.notice",
                "body": "Done",
                "m.mentions": {},
                "m.relates_to": thread,
            }),
        ]
    );
    for request in &requests {
        assert_eq!(request.method, Method::Put);
        assert!(request.repeatable);
        assert_eq!(request.most, Some(MOST_ANSWER_BYTES));
        assert_eq!(
            header(request, "authorization").as_deref(),
            Some("Bearer hidden")
        );
        assert_eq!(
            header(request, "content-type").as_deref(),
            Some("application/json; charset=utf-8")
        );
    }
    // Each goes to the room the command was given in, not the target's
    // own, under the transaction id an answer in Markdown has at its
    // index, whatever it says.
    let sent = urls(&requests);
    assert!(sent.iter().all(|url| url.starts_with(SEND)), "{sent:?}");
    assert_ne!(sent[0], sent[1]);
    let marked = room()
        .answer(&reply(None), "Ready", Seen::Everyone)
        .unwrap();
    assert_eq!(urls(&marked), [sent[0].clone()]);
    let other = Reply::kept(ROOM, ROOT, None).unwrap();
    let another = room().answer_written(&other, &parts, Seen::Asker).unwrap();
    assert_ne!(urls(&another)[0], sent[0]);
}

#[test]
fn an_answer_written_is_in_the_command_s_thread_or_one_opened_under_it() {
    let related = |thread: Option<&str>, seen: Seen| {
        let requests = room()
            .answer_written(&reply(thread), &[Written::new("Done")], seen)
            .unwrap();
        bodies(&requests)[0]["m.relates_to"].clone()
    };
    let inside = json!({
        "rel_type": "m.thread", "event_id": ROOT, "is_falling_back": false,
        "m.in_reply_to": { "event_id": EVENT },
    });
    assert_eq!(related(Some(ROOT), Seen::Asker), inside);
    assert_eq!(related(Some(ROOT), Seen::Everyone), inside);
    assert_eq!(
        related(None, Seen::Everyone),
        json!({ "m.in_reply_to": { "event_id": EVENT } })
    );
}

#[test]
fn an_answer_written_carries_its_one_action_on_each_part() {
    let target = room().marking("deploys").unwrap();
    let parts = [Written::new("Ready"), Written::new("Deploy?")];
    let action = Button::action("Deploy", "deploy", Style::Primary).unwrap();
    let requests = target
        .answer_written_with(
            &reply(None),
            &parts,
            Seen::Asker,
            std::slice::from_ref(&action),
        )
        .unwrap();
    for body in bodies(&requests) {
        assert_eq!(body["deploys.button"], "deploy", "{body}");
    }
    let plain = target
        .answer_written(&reply(None), &parts, Seen::Asker)
        .unwrap();
    assert_eq!(bodies(&plain)[1].get("deploys.button"), None);
    // A part is sent as it is written, so a link is its own to write.
    let link = Button::link("Notes", "https://example.org/notes").unwrap();
    let with = |buttons: &[Button]| {
        refused(target.answer_written_with(&reply(None), &parts, Seen::Asker, buttons))
    };
    assert_eq!(with(std::slice::from_ref(&link)), (Kind::Unsupported, None));
    assert_eq!(with(&[action.clone(), link]), (Kind::Unsupported, None));
    let second = Button::action("Hold", "hold", Style::Secondary).unwrap();
    assert_eq!(
        with(&[action.clone(), second]),
        (Kind::TooManyButtons, Some((2, 1)))
    );
    let sure = crate::Confirm::new("Deploy?", "It goes live.", "Deploy", "Cancel").unwrap();
    let asking = action.clone().confirm(sure).unwrap();
    assert_eq!(with(&[asking]), (Kind::Unsupported, None));
    let valued = action.value(r#"{"env":"staging"}"#).unwrap();
    assert_eq!(with(&[valued]), (Kind::Unsupported, None));
}

#[test]
fn an_answer_written_is_held_to_the_parts_and_the_bytes_an_answer_may_be() {
    let done = Written::new("Done");
    let answer = |target: &Target, parts: &[Written<'_>]| {
        target.answer_written(&reply(None), parts, Seen::Asker)
    };
    assert_eq!(answer(&room(), &[]).unwrap().len(), 0);
    assert_eq!(
        answer(&room(), &[done; ANSWER_PARTS]).unwrap().len(),
        ANSWER_PARTS
    );
    assert_eq!(
        refused(answer(&room(), &[done; ANSWER_PARTS + 1])),
        (Kind::TooManyParts, Some((ANSWER_PARTS + 1, ANSWER_PARTS)))
    );
    let most = MOST_MATRIX_CONTENT_BYTES;
    let empty = answer(&room(), &[Written::new("")]).unwrap()[0].body.len();
    let whole = "x".repeat(most - empty);
    let sent = answer(&room(), &[done, Written::new(&whole)]).unwrap();
    assert_eq!(sent[1].body.len(), most);
    let over = "x".repeat(most - empty + 1);
    assert_eq!(
        refused(answer(&room(), &[done, Written::new(&over)])),
        (Kind::TooNarrow, Some((most + 1, most)))
    );
    // The HTML beside a part is counted with it.
    let html = "x".repeat(most);
    assert_eq!(
        refused(answer(&room(), &[done.with_html(&html)])).0,
        Kind::TooNarrow
    );
    // The target's own bound is the one held, where it sets one, and the
    // action a part carries is counted with it.
    let bytes = answer(&room(), &[done]).unwrap()[0].body.len();
    let fitting = room().limits(Limits::new().message(bytes));
    assert_eq!(answer(&fitting, &[done]).unwrap()[0].body.len(), bytes);
    let tight = room().limits(Limits::new().message(bytes - 1));
    assert_eq!(
        refused(answer(&tight, &[done])),
        (Kind::TooNarrow, Some((bytes, bytes - 1)))
    );
    let action = Button::action("Deploy", "deploy", Style::Primary).unwrap();
    let carried = fitting.answer_written_with(&reply(None), &[done], Seen::Asker, &[action]);
    assert_eq!(refused(carried).0, Kind::TooNarrow);
    let wide = room().limits(Limits::new().message(most + 1));
    assert_eq!(
        answer(&wide, &[Written::new(&over)]).unwrap()[0].body.len(),
        most + 1
    );
}

#[test]
fn only_a_matrix_room_answers_a_matrix_reply_as_it_is_written() {
    let done = [Written::new("Done")];
    let error = slack()
        .answer_written(&reply(None), &done, Seen::Asker)
        .unwrap_err();
    assert_eq!(
        (error.reason(), error.vendor()),
        (Kind::Unsupported, Some(Vendor::Slack))
    );
    assert_eq!(
        refused(room().answer_written(&hooked(), &done, Seen::Asker)),
        (Kind::Unsupported, None)
    );
    // What is refused of the answer is said before a button is looked at.
    let actions = [
        Button::action("Deploy", "deploy", Style::Primary).unwrap(),
        Button::action("Hold", "hold", Style::Secondary).unwrap(),
    ];
    let error = slack()
        .answer_written_with(&reply(None), &[], Seen::Asker, &actions)
        .unwrap_err();
    assert_eq!(error.reason(), Kind::Unsupported);
}

const RESPONSE: &str = "https://hooks.slack.com/actions/T0/1/x";

fn hooked() -> Reply {
    Reply {
        to: To::Slack {
            url: secret(RESPONSE),
        },
    }
}

#[test]
fn a_slack_answer_written_goes_through_the_response_url_as_it_is_written() {
    let parts = [
        Written::new("*Ready* <https://example.org/r|2.0> &amp; signed"),
        Written::new("Deploy it?"),
    ];
    let requests = slack()
        .answer_written(&hooked(), &parts, Seen::Everyone)
        .unwrap();
    assert_eq!(urls(&requests), [RESPONSE, RESPONSE]);
    let said = |text: &str| json!({ "response_type": "in_channel", "replace_original": false, "text": text });
    assert_eq!(
        bodies(&requests),
        [said(parts[0].text()), said(parts[1].text())]
    );
    for request in &requests {
        assert_eq!(request.method, Method::Post);
        assert_eq!(header(request, "authorization"), None);
    }
    // The buttons are under the last message, and the asker alone sees it.
    let buttons = [
        Button::action("Deploy", "deploy", Style::Primary)
            .unwrap()
            .plain_value("2.0")
            .unwrap(),
        Button::link("Notes", "https://example.org/notes").unwrap(),
    ];
    let requests = slack()
        .answer_written_with(&hooked(), &parts, Seen::Asker, &buttons)
        .unwrap();
    let sent = bodies(&requests);
    assert_eq!(sent[0]["response_type"], "ephemeral");
    assert_eq!(sent[0].get("blocks"), None);
    assert_eq!(sent[1]["blocks"][0]["text"]["text"], "Deploy it?");
    assert_eq!(sent[1]["blocks"][1]["elements"][0]["value"], "2.0");
    assert_eq!(
        sent[1]["blocks"][1]["elements"][1]["url"],
        "https://example.org/notes"
    );
}

#[test]
fn a_slack_answer_written_is_held_to_what_slack_takes() {
    let with = |parts: &[Written<'_>], buttons: &[Button]| {
        slack()
            .answer_written_with(&hooked(), parts, Seen::Asker, buttons)
            .map(|requests| requests.len())
            .map_err(|error| {
                assert_eq!(error.vendor(), Some(Vendor::Slack));
                (error.reason(), error.sizes())
            })
    };
    let done = Written::new("Done");
    assert_eq!(with(&[], &[]), Ok(0));
    assert_eq!(with(&[done; ANSWER_PARTS], &[]), Ok(ANSWER_PARTS));
    assert_eq!(
        with(&[done; ANSWER_PARTS + 1], &[]),
        Err((Kind::TooManyParts, Some((ANSWER_PARTS + 1, ANSWER_PARTS))))
    );
    let most = MOST_SLACK_SECTION_CHARS;
    let whole = "\u{e9}".repeat(most);
    assert_eq!(with(&[Written::new(&whole)], &[]), Ok(1));
    let over = format!("{whole}\u{e9}");
    assert_eq!(
        with(&[done, Written::new(&over)], &[]),
        Err((Kind::TooNarrow, Some((most + 1, most))))
    );
    assert_eq!(
        with(&[done, done.with_html("<b>Done</b>")], &[]),
        Err((Kind::Unsupported, None))
    );
    let deploy = Button::action("Deploy", "deploy", Style::Primary).unwrap();
    assert_eq!(
        with(&[done], &[deploy.clone(), deploy]),
        Err((Kind::BadButton, None))
    );
}

#[test]
fn an_answer_is_of_as_many_parts_as_the_limits_allow_and_no_more_on_slack() {
    let done = [Written::new("Done"); MOST_ANSWER_PARTS + 1];
    let held = |target: Target, reply: &Reply, set: usize, parts: usize| {
        target
            .limits(Limits::new().answer_parts(set))
            .answer_written(reply, &done[..parts], Seen::Asker)
            .map(|requests| requests.len())
            .map_err(|error| (error.reason(), error.sizes()))
    };
    let refused = |count: usize, most: usize| Err((Kind::TooManyParts, Some((count, most))));
    let matrix = |set: usize, parts: usize| held(room(), &reply(None), set, parts);
    assert_eq!(matrix(8, 8), Ok(8));
    assert_eq!(matrix(8, 9), refused(9, 8));
    assert_eq!(matrix(0, 1), refused(1, 0));
    // What the caller sets has a most of its own.
    let most = MOST_ANSWER_PARTS;
    assert_eq!(Limits::new().answer_parts(most).most_answer_parts(), most);
    assert_eq!(matrix(usize::MAX, most), Ok(most));
    assert_eq!(matrix(usize::MAX, most + 1), refused(most + 1, most));
    // A response URL takes five, whatever is set, and fewer where fewer are.
    let five = MOST_SLACK_ANSWERS;
    assert_eq!(held(slack(), &hooked(), most, five), Ok(five));
    assert_eq!(
        held(slack(), &hooked(), most, five + 1),
        refused(five + 1, five)
    );
    assert_eq!(held(slack(), &hooked(), 2, 3), refused(3, 2));
}

#[test]
fn an_answer_in_markdown_is_cut_into_as_many_parts_as_the_limits_allow() {
    let long = "word ".repeat(200);
    let narrow = Limits::new().message(400);
    let cut = |limits: Limits| {
        room()
            .limits(limits)
            .answer(&reply(None), &long, Seen::Asker)
    };
    let (kind, sizes) = refused(cut(narrow));
    let (count, most) = sizes.unwrap();
    assert_eq!((kind, most), (Kind::TooManyParts, ANSWER_PARTS));
    assert!(
        count > ANSWER_PARTS && count <= MOST_ANSWER_PARTS,
        "{count}"
    );
    assert_eq!(cut(narrow.answer_parts(count)).unwrap().len(), count);
}
