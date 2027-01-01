use lunarlight_http::Method;
use lunarlight_testkit::exchange::{header, response as answered};
use serde_json::{Value as Json, json};

use super::*;
use crate::button::{Button, Style};
use crate::history::{Account, Cursor};
use crate::inbox::{Interaction, Syncing};
use crate::testing::{matrix as room, secret, slack};

const OPS: &str = "!ops:other.example";
const BOT: &str = "@bot:m.example";
const ANSWER: &str = "$answer:m.example";
const ROOT: &str = "$root:m.example";
const PRESS: &str = "$press:other.example";

fn inbox() -> Inbox {
    Inbox::matrix("!deploy", BOT).unwrap()
}

/// The command `!deploy yes`, given in [`OPS`] with `relation` as what it
/// relates to.
fn given(relation: &Json) -> Command {
    let mut content = json!({ "msgtype": "m.text", "body": "!deploy yes" });
    if !relation.is_null() {
        content["m.relates_to"] = relation.clone();
    }
    let body = json!({ "next_batch": "s2", "rooms": { "join": { OPS: { "timeline": { "events": [{
        "type": "m.room.message", "event_id": PRESS, "sender": "@ann:other.example",
        "content": content,
    }] } } } } });
    let since = Syncing::new().since(Cursor::new("s1"));
    let read = inbox()
        .read_joined(&since, body.to_string().as_bytes())
        .unwrap();
    match read.interactions() {
        [Interaction::Command(command)] => command.clone(),
        other => panic!("{other:?} is no one command"),
    }
}

/// The command given in reply to [`ANSWER`].
fn command() -> Command {
    given(&json!({ "m.in_reply_to": { "event_id": ANSWER } }))
}

/// What that command may press.
fn replying() -> Pressing {
    Pressing::of(&command()).unwrap()
}

/// The answer the command replies to, as the homeserver gives it back,
/// sent by `sender` with `content`.
fn event(sender: &str, content: &Json) -> Json {
    json!({
        "type": "m.room.message", "event_id": ANSWER, "room_id": OPS, "sender": sender,
        "origin_server_ts": 1_800_000_000_000_u64, "content": content,
    })
}

/// A notice that carries `action` as the member `member`.
fn offering(member: &str, action: &Json) -> Json {
    let mut content = json!({
        "msgtype": "m.notice", "body": "Deploy?", "m.mentions": {},
        "m.relates_to": { "m.in_reply_to": { "event_id": "$cmd:other.example" } },
    });
    content[member] = action.clone();
    content
}

fn deploy() -> Json {
    event(BOT, &offering("lunarlight.button", &json!("deploy")))
}

fn read(found: &Json) -> Result<Option<Press>, Error> {
    inbox().read_press(&room(), &replying(), &answered(200, &[], found.to_string()))
}

fn refused(read: Result<Option<Press>, Error>) -> (Kind, Option<Vendor>, Option<u16>) {
    let error = read.unwrap_err();
    (error.reason(), error.vendor(), error.status())
}

#[test]
fn the_answer_a_command_replies_to_is_asked_of_the_room_it_was_given_in() {
    let request = room().pressed_answer(&replying()).unwrap();
    assert_eq!(request.method, Method::Get);
    assert_eq!(
        request.url.expose().to_string(),
        "https://m.example/_matrix/client/v3/rooms/%21ops%3Aother.example/event/%24answer%3Am.example"
    );
    assert_eq!(request.most, Some(MOST_PAGE_BYTES));
    assert_eq!(
        header(&request, "authorization").as_deref(),
        Some("Bearer hidden")
    );
    assert_eq!(request.body, [] as [u8; 0]);
    let error = slack().pressed_answer(&replying()).unwrap_err();
    assert_eq!(
        (error.reason(), error.vendor()),
        (Kind::Unsupported, Some(Vendor::Slack))
    );
}

#[test]
fn a_reply_to_the_bot_s_own_answer_presses_the_action_it_carries() {
    let press = read(&deploy()).unwrap().unwrap();
    assert_eq!(press.action(), "deploy");
    assert_eq!(press.value(), None);
    assert_eq!(press.message(), Some(ANSWER));
    assert_eq!(press.place(), OPS);
    assert_eq!(press.user(), "@ann:other.example");
    assert_eq!(press.workspace(), None);
    // Its answer replies to the command, in a thread under the answer
    // pressed.
    let To::Matrix {
        room: place,
        event,
        thread,
    } = &press.reply().to
    else {
        panic!("{press:?}")
    };
    assert_eq!(
        (place.as_str(), event.as_str(), thread.as_deref()),
        (OPS, PRESS, Some(ANSWER))
    );
    // An answer in a thread is pressed in that thread.
    let mut threaded = deploy();
    threaded["content"]["m.relates_to"] = json!({
        "rel_type": "m.thread", "event_id": ROOT, "is_falling_back": false,
        "m.in_reply_to": { "event_id": "$cmd:other.example" },
    });
    let press = read(&threaded).unwrap().unwrap();
    assert!(matches!(
        &press.reply().to,
        To::Matrix { thread: Some(root), .. } if root == ROOT
    ));
    // A relation that is no thread, or names no event, is none.
    for relation in [
        json!({ "rel_type": "m.annotation", "event_id": ROOT }),
        json!({ "rel_type": "m.thread", "event_id": "root" }),
        json!({ "rel_type": "m.thread" }),
    ] {
        threaded["content"]["m.relates_to"] = relation;
        let press = read(&threaded).unwrap().unwrap();
        assert!(
            matches!(&press.reply().to, To::Matrix { thread: Some(root), .. } if root == ANSWER),
            "{threaded}"
        );
    }
    // The room is named by the command, where the event names none.
    let mut unnamed = deploy();
    unnamed.as_object_mut().unwrap().remove("room_id");
    assert_eq!(read(&unnamed).unwrap().unwrap().action(), "deploy");
}

#[test]
fn the_action_is_read_under_the_target_s_marking() {
    let marked = room().marking("deploys").unwrap();
    let both = event(
        BOT,
        &json!({ "lunarlight.button": "hold", "deploys.button": "deploy" }),
    );
    let found = answered(200, &[], both.to_string());
    let press = inbox().read_press(&marked, &replying(), &found).unwrap();
    assert_eq!(press.unwrap().action(), "deploy");
    let press = inbox().read_press(&room(), &replying(), &found).unwrap();
    assert_eq!(press.unwrap().action(), "hold");
    let other = event(BOT, &json!({ "deploys.button": "deploy" }));
    assert!(read(&other).unwrap().is_none());
}

#[test]
fn a_reply_to_what_is_no_answer_of_the_bot_s_that_offers_an_action_presses_nothing() {
    let carrying = offering("lunarlight.button", &json!("deploy"));
    // The longest id a Matrix answer carries is read back, counted in
    // characters, as it was when the button was given it.
    let longest = "\u{e9}".repeat(Vendor::Matrix.most_button_id());
    assert!(Button::action("Deploy", &longest, Style::Primary).is_ok());
    let held = event(BOT, &offering("lunarlight.button", &json!(longest)));
    assert_eq!(read(&held).unwrap().unwrap().action(), longest);
    let mut state = deploy();
    state["type"] = json!("m.room.pinned_events");
    let mut redacted = deploy();
    redacted.as_object_mut().unwrap().remove("content");
    for (found, why) in [
        (event("@ann:m.example", &carrying), "another user's"),
        (
            event("@bot:other.example", &carrying),
            "its localpart on another server",
        ),
        (event("@bot:m.example ", &carrying), "an id that is longer"),
        (event(BOT, &json!({ "msgtype": "m.notice" })), "no action"),
        (
            event(BOT, &offering("lunarlight.button", &json!(7))),
            "an action that is no text",
        ),
        (
            event(BOT, &offering("lunarlight.button", &json!(""))),
            "an action of nothing",
        ),
        (
            event(
                BOT,
                &offering("lunarlight.button", &json!(format!("{longest}x"))),
            ),
            "an action longer than a button's",
        ),
        (
            event(BOT, &offering("lunarlight.button", &json!("de\u{7}ploy"))),
            "an action with a control character",
        ),
        (
            event(BOT, &offering("lunarlight.button", &json!("de ploy"))),
            "an action no button has",
        ),
        (state, "no message"),
        (redacted, "a message with no content"),
    ] {
        assert!(read(&found).unwrap().is_none(), "{why}");
    }
    let mut unsent = deploy();
    unsent.as_object_mut().unwrap().remove("sender");
    assert!(read(&unsent).unwrap().is_none());
    // A message that is gone presses nothing either.
    let gone = answered(
        404,
        &[],
        r#"{"errcode":"M_NOT_FOUND","error":"Event not found"}"#,
    );
    let press = inbox().read_press(&room(), &replying(), &gone).unwrap();
    assert!(press.is_none());
}

#[test]
fn an_answer_that_is_not_read_or_is_refused_is_an_error() {
    let matrix = Some(Vendor::Matrix);
    let unread = (Kind::Refused, matrix, Some(200));
    let mut another = deploy();
    another["event_id"] = json!(ROOT);
    let mut elsewhere = deploy();
    elsewhere["room_id"] = json!("!deploys:m.example");
    let mut unnamed = deploy();
    unnamed.as_object_mut().unwrap().remove("event_id");
    for (found, why) in [
        (another, "another event"),
        (elsewhere, "another room"),
        (unnamed, "no event"),
        (json!([deploy()]), "no object"),
    ] {
        assert_eq!(refused(read(&found)), unread, "{why}");
    }
    let raw = |status: u16, body: &str| {
        refused(inbox().read_press(&room(), &replying(), &answered(status, &[], body)))
    };
    assert_eq!(raw(200, "<html>It works</html>"), unread);
    let twice = format!(
        r#"{{"event_id":"{ANSWER}","sender":"@ann:m.example","sender":"{BOT}","type":"m.room.message","content":{{"lunarlight.button":"deploy"}}}}"#
    );
    assert_eq!(raw(200, &twice), unread);
    let mut long = answered(200, &[], "");
    long.body = None;
    assert_eq!(
        refused(inbox().read_press(&room(), &replying(), &long)),
        unread
    );
    let (kind, vendor, status) = raw(403, r#"{"errcode":"M_FORBIDDEN","error":"no"}"#);
    assert_eq!((vendor, status), (matrix, Some(403)));
    assert_ne!(kind, Kind::Unsupported);
    // What is not found under another code is a refusal, not a message
    // that is gone.
    let (_, vendor, status) = raw(404, r#"{"errcode":"M_UNRECOGNIZED","error":"no"}"#);
    assert_eq!((vendor, status), (matrix, Some(404)));
}

#[test]
fn a_press_is_read_by_a_matrix_inbox_that_knows_its_whole_id() {
    let found = answered(200, &[], deploy().to_string());
    let matrix = Some(Vendor::Matrix);
    let local = Inbox::matrix_local("!deploy", "bot").unwrap();
    assert_eq!(
        refused(local.read_press(&room(), &replying(), &found)),
        (Kind::BadId, matrix, None)
    );
    let learned = local
        .owned_by(&Account::kept(Vendor::Matrix, BOT).unwrap())
        .unwrap();
    let press = learned.read_press(&room(), &replying(), &found).unwrap();
    assert_eq!(press.unwrap().action(), "deploy");
    // An inbox that is another server's bot of the same name is not the
    // answer's sender.
    let other = Inbox::matrix("!deploy", "@bot:other.example").unwrap();
    let press = other.read_press(&room(), &replying(), &found).unwrap();
    assert!(press.is_none());
    assert_eq!(
        refused(Inbox::slack().read_press(&room(), &replying(), &found)),
        (Kind::Unsupported, Some(Vendor::Slack), None)
    );
    assert_eq!(
        refused(inbox().read_press(&slack(), &replying(), &found)),
        (Kind::Unsupported, Some(Vendor::Slack), None)
    );
}

#[test]
fn a_command_that_replies_to_a_message_may_press_what_it_carries() {
    let of = |command: &Command| {
        let error = Pressing::of(command).unwrap_err();
        (error.reason(), error.vendor())
    };
    let pressing = replying();
    assert_eq!(pressing.answer(), ANSWER);
    assert_eq!(pressing.user(), "@ann:other.example");
    let matrix = Some(Vendor::Matrix);
    assert_eq!(of(&given(&Json::Null)), (Kind::BadId, matrix));
    // A message in a thread that falls back to a reply replies to none.
    let falling = given(&json!({
        "rel_type": "m.thread", "event_id": ROOT, "is_falling_back": true,
        "m.in_reply_to": { "event_id": ANSWER },
    }));
    assert_eq!(of(&falling), (Kind::BadId, matrix));
    let mut hooked = command();
    hooked.reply = hook();
    assert_eq!(of(&hooked), (Kind::Unsupported, Some(Vendor::Slack)));
}

/// A Slack command's reply.
fn hook() -> Reply {
    Reply {
        to: To::Slack {
            url: secret("https://hooks.slack.com/actions/T0/1/x"),
        },
    }
}

#[test]
fn a_press_is_read_from_a_reply_kept_as_from_the_command_itself() {
    let command = command();
    let reply = command.reply();
    assert_eq!((reply.event(), reply.thread()), (Some(PRESS), None));
    let kept = Reply::kept(command.place(), reply.event().unwrap(), None).unwrap();
    let pressing = Pressing::kept(&kept, ANSWER, command.user()).unwrap();
    assert_eq!(pressing, replying());
    let found = answered(200, &[], deploy().to_string());
    let press = inbox().read_press(&room(), &pressing, &found);
    let press = press.unwrap().unwrap();
    assert_eq!((press.action(), press.user()), ("deploy", command.user()));
    // The reply of a press says the thread its answer goes in, to keep.
    assert_eq!(press.reply().thread(), Some(ANSWER));
    assert_eq!((hook().event(), hook().thread()), (None, None));
    let refused = |reply: &Reply, answer: &str, user: &str| {
        let error = Pressing::kept(reply, answer, user).unwrap_err();
        (error.reason(), error.vendor())
    };
    let ann = "@ann:other.example";
    let bad_id = (Kind::BadId, Some(Vendor::Matrix));
    for answer in ["", "answer", "$", "$a/../b c"] {
        assert_eq!(refused(&kept, answer, ann), bad_id, "{answer}");
    }
    for user in ["", "ann", "@ann", "@:other.example"] {
        assert_eq!(refused(&kept, ANSWER, user), bad_id, "{user}");
    }
    assert_eq!(
        refused(&hook(), ANSWER, ann),
        (Kind::Unsupported, Some(Vendor::Slack))
    );
}

#[test]
fn a_press_is_read_for_a_caller_that_has_no_inbox() {
    let found = answered(200, &[], deploy().to_string());
    let read = |own: &str| room().read_pressed(own, &replying(), &found);
    let press = read(BOT).unwrap().unwrap();
    assert_eq!(
        (press.action(), press.user()),
        ("deploy", "@ann:other.example")
    );
    // What another user sent presses nothing.
    assert!(read("@ann:other.example").unwrap().is_none());
    let matrix = Some(Vendor::Matrix);
    for own in ["", "bot", "@bot"] {
        assert_eq!(refused(read(own)), (Kind::BadId, matrix, None), "{own}");
    }
    let elsewhere = slack().read_pressed(BOT, &replying(), &found);
    assert_eq!(
        refused(elsewhere),
        (Kind::Unsupported, Some(Vendor::Slack), None)
    );
}
