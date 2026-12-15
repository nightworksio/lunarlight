use lunarlight_http::Method;
use lunarlight_testkit::exchange::{header, response};

use super::*;
use crate::testing::{discord, secret, slack};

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
