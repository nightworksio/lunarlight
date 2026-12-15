//! The answer to a command, as each service takes it.

use serde_json::{Value as Json, json};

use super::{command, secret};
use crate::Target;
use crate::inbox::{Seen, matrix};

/// The first message of the answer to a Matrix command given as `content`,
/// seen as `seen` says, as the homeserver is sent it.
fn matrix_answer(content: &Json, seen: Seen) -> Json {
    let body = json!({ "events": [{
        "type": "m.room.message", "room_id": "!room:example.org", "event_id": "$cmd",
        "sender": "@ann:example.org", "content": content
    }]});
    let asked = command(
        matrix::read("!deploy", "@bot:example.org", body.to_string().as_bytes())
            .unwrap()
            .into_iter()
            .next(),
    );
    let target =
        Target::matrix("https://m.example", secret("hidden"), "!room:example.org").unwrap();
    let requests = target.answer(asked.reply(), "Ready", seen).unwrap();
    serde_json::from_slice(&requests[0].body).unwrap()
}

#[test]
fn a_matrix_answer_to_the_asker_alone_opens_a_thread_under_the_command() {
    let given = json!({ "msgtype": "m.text", "body": "!deploy" });
    assert_eq!(
        matrix_answer(&given, Seen::Asker)["m.relates_to"],
        json!({
            "rel_type": "m.thread", "event_id": "$cmd", "is_falling_back": true,
            "m.in_reply_to": { "event_id": "$cmd" }
        })
    );
    assert_eq!(
        matrix_answer(&given, Seen::Everyone)["m.relates_to"],
        json!({ "m.in_reply_to": { "event_id": "$cmd" } })
    );
    let threaded = json!({
        "msgtype": "m.text", "body": "!deploy",
        "m.relates_to": { "rel_type": "m.thread", "event_id": "$root" }
    });
    for seen in [Seen::Asker, Seen::Everyone] {
        assert_eq!(
            matrix_answer(&threaded, seen)["m.relates_to"],
            json!({
                "rel_type": "m.thread", "event_id": "$root", "is_falling_back": false,
                "m.in_reply_to": { "event_id": "$cmd" }
            }),
            "{seen:?}"
        );
    }
}
