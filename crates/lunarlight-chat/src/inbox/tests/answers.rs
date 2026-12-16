//! The answer to a command, as each service takes it, and the buttons
//! it carries.

use serde_json::{Value as Json, json};

use super::{SERVICE, activity, command, public, secret};
use crate::inbox::{Seen, matrix, teams};
use crate::{Button, Cloud, Kind, Limits, MOST_BUTTONS, Style, Target};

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

/// The command a Matrix member gives, `!deploy`, in reply to which an
/// answer is sent.
fn matrix_command() -> crate::Command {
    let body = json!({ "events": [{
        "type": "m.room.message", "room_id": "!room:example.org", "event_id": "$cmd",
        "sender": "@ann:example.org", "content": { "msgtype": "m.text", "body": "!deploy" }
    }]});
    command(
        matrix::read("!deploy", "@bot:example.org", body.to_string().as_bytes())
            .unwrap()
            .into_iter()
            .next(),
    )
}

/// The bodies of the requests that answer, as each is sent.
fn bodies(requests: &[lunarlight_http::Request]) -> Vec<Json> {
    requests
        .iter()
        .map(|request| serde_json::from_slice(&request.body).unwrap())
        .collect()
}

#[test]
fn a_matrix_answer_names_its_action_on_each_message_and_its_links_last() {
    let asked = matrix_command();
    let target = Target::matrix("https://m.example", secret("hidden"), "!room:example.org")
        .unwrap()
        .marking("deploys")
        .unwrap()
        .limits(Limits::new().message(700));
    let buttons = [
        Button::action("Deploy", "deploy", Style::Primary).unwrap(),
        Button::link("Release *notes*", "https://example.org/notes").unwrap(),
    ];
    let markdown = format!(
        "{}\n\n{}",
        "alpha ".repeat(40).trim_end(),
        "omega ".repeat(40).trim_end()
    );
    let requests = target
        .answer_with(asked.reply(), &markdown, Seen::Asker, &buttons)
        .unwrap();
    let sent = bodies(&requests);
    assert!(sent.len() > 1, "{sent:?}");
    for body in &sent {
        assert_eq!(body["deploys.button"], "deploy");
        assert!(requests.iter().all(|request| request.body.len() <= 700));
    }
    let last = sent.last().unwrap();
    assert!(
        last["formatted_body"]
            .as_str()
            .unwrap()
            .contains(r#"Release *notes* (<a href="https://example.org/notes">"#),
        "{last}"
    );
    assert!(!sent[0]["body"].as_str().unwrap().contains("notes"));
    let plain = target.answer(asked.reply(), "Ready", Seen::Asker).unwrap();
    assert_eq!(bodies(&plain)[0].get("deploys.button"), None);
}

#[test]
fn a_matrix_answer_carries_one_action_and_no_value() {
    let asked = matrix_command();
    let target =
        Target::matrix("https://m.example", secret("hidden"), "!room:example.org").unwrap();
    let answer = |buttons: &[Button]| {
        target
            .answer_with(asked.reply(), "Ready", Seen::Asker, buttons)
            .map(|requests| bodies(&requests))
    };
    let deploy = Button::action("Deploy", "deploy", Style::Primary).unwrap();
    let stop = Button::action("Stop", "stop", Style::Danger).unwrap();
    let error = answer(&[deploy.clone(), stop]).unwrap_err();
    assert_eq!(error.reason(), Kind::TooManyButtons);
    assert_eq!(error.sizes(), Some((2, 1)));
    let valued = deploy.clone().value(r#"{"env":"production"}"#).unwrap();
    assert_eq!(answer(&[valued]).unwrap_err().reason(), Kind::Unsupported);
    let link = Button::link("Notes", "https://example.org/notes").unwrap();
    let links = vec![link; MOST_BUTTONS + 1];
    let error = answer(&links).unwrap_err();
    assert_eq!(error.sizes(), Some((MOST_BUTTONS + 1, MOST_BUTTONS)));
    assert!(answer(&links[..MOST_BUTTONS]).is_ok());
    assert_eq!(answer(&[deploy]).unwrap()[0]["lunarlight.button"], "deploy");
}

#[test]
fn a_teams_answer_carries_its_buttons_on_its_last_message_alone() {
    let asked = command(Some(
        teams::read(&public(), Some(SERVICE), activity().to_string().as_bytes()).unwrap(),
    ));
    let bot = Target::teams_bot(
        Cloud::Public.service(),
        secret("hidden"),
        "19:abc@thread.tacv2",
    )
    .unwrap()
    .limits(Limits::new().message(1_600));
    let buttons = [Button::action("Deploy", "deploy", Style::Primary).unwrap()];
    let markdown = format!(
        "{}\n\n{}",
        "alpha ".repeat(40).trim_end(),
        "omega ".repeat(40).trim_end()
    );
    let requests = bot
        .answer_with(asked.reply(), &markdown, Seen::Asker, &buttons)
        .unwrap();
    let sent = bodies(&requests);
    assert_eq!(sent.len(), 2);
    let card = |body: &Json| body["attachments"][0]["content"].clone();
    assert_eq!(card(&sent[0]).get("actions"), None);
    assert_eq!(card(&sent[0])["version"], "1.0");
    assert_eq!(card(&sent[1])["actions"][0]["verb"], "deploy");
    assert_eq!(card(&sent[1])["version"], "1.5");
    // Each part is measured as though it carried the buttons.
    for request in &requests {
        let body = std::str::from_utf8(&request.body).unwrap();
        assert!(body.encode_utf16().count() * 2 <= 1_600);
    }
    let error = bot
        .answer_with(
            asked.reply(),
            "Ready",
            Seen::Asker,
            &vec![buttons[0].clone(); 2],
        )
        .unwrap_err();
    assert_eq!(error.reason(), Kind::BadButton);
}

#[test]
fn a_lenient_target_answers_with_a_text_however_it_reads() {
    let asked = matrix_command();
    let room =
        || Target::matrix("https://m.example", secret("hidden"), "!room:example.org").unwrap();
    let small = || Limits::new().markdown(lunarlight_markdown::Limits::default().bytes(8));
    let error = room()
        .limits(small())
        .answer(asked.reply(), "**Ready** now", Seen::Everyone)
        .unwrap_err();
    assert_eq!(error.reason(), Kind::Markdown);
    let requests = room()
        .limits(small().lenient())
        .answer(asked.reply(), "**Ready** now", Seen::Everyone)
        .unwrap();
    let body = &bodies(&requests)[0]["body"];
    assert!(body.as_str().unwrap().contains("Ready") && body.as_str().unwrap().contains('*'));
}
