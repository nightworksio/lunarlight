use jiff::Timestamp;
use lunarlight_http::{Headers, Response, UnansweredKind};
use lunarlight_secret::Secret;

use super::*;
use crate::vendors::{Kind, Provider};
use crate::{Attachment, Mailbox, MessageId, Recipients};

fn key() -> Secret<String> {
    Secret::named("PROVIDER_KEY", "k3y-value".to_owned())
}

fn letter(to: &str, bcc: &[&str]) -> Message {
    let mailbox = |text: &str| Mailbox::parse_utf8(text).unwrap();
    let recipients = Recipients::new(
        vec![mailbox(to)],
        vec![],
        bcc.iter().map(|one| mailbox(one)).collect(),
    )
    .unwrap();
    Message::new(
        mailbox("Releases <releases@example.org>"),
        recipients,
        MessageId::new("1a2b3c", "example.org").unwrap(),
        "2026-12-09T10:00:00Z".parse::<Timestamp>().unwrap(),
    )
    .subject("Version 2.0 is out")
    .text("Read all about it.")
}

fn message() -> Message {
    letter("ops@example.org", &[])
}

fn apis() -> Vec<Api> {
    vec![
        Api::postmark(key()).unwrap(),
        Api::resend(key()).unwrap(),
        Api::mailgun("mg.example.org", &key()).unwrap(),
    ]
}

fn response(status: u16, body: &str) -> Response {
    let headers = Headers::received([("Content-Type", "application/json")]);
    Response::new(status, headers, body.as_bytes().to_vec())
}

fn taken(id: &str) -> Response {
    response(200, &format!(r#"{{"id":"{id}","MessageID":"{id}"}}"#))
}

/// The turn carried out with `answers`, one for each request it hands out
/// in order: the provider each request was for, and the outcome.
fn turned(
    turn: InTurn<'_>,
    answers: Vec<Result<Response, UnansweredKind>>,
) -> (Vec<Provider>, Outcome) {
    let mut answers = answers.into_iter();
    let mut asked = Vec::new();
    let mut next = turn.first();
    loop {
        next = match next {
            Next::Send(request, waiting) => {
                assert_eq!(
                    request.url.expose().as_str().split('/').nth(2),
                    waiting.api().base().split('/').nth(2)
                );
                asked.push(waiting.api().provider());
                match answers.next().expect("an answer for each request") {
                    Ok(response) => waiting.answered(&response),
                    Err(how) => waiting.unanswered(how),
                }
            }
            Next::Done(outcome) => {
                assert_eq!(answers.next(), None, "every answer is used");
                return (asked, outcome);
            }
        };
    }
}

fn kinds(outcome: &Outcome) -> Vec<(Provider, Kind)> {
    outcome
        .refusals()
        .iter()
        .map(|refused| (refused.provider(), refused.reason()))
        .collect()
}

#[test]
fn the_first_provider_that_takes_the_message_ends_the_turn() {
    let (apis, message, extras) = (apis(), message(), Extras::new());
    let (asked, outcome) = turned(
        InTurn::new(&apis, &message, &extras),
        vec![Ok(taken("p-1"))],
    );
    assert_eq!(asked, [Provider::Postmark]);
    let sent = outcome.sent().unwrap();
    assert_eq!(
        (sent.provider(), sent.id()),
        (Provider::Postmark, Some("p-1"))
    );
    assert_eq!(outcome.refusals(), []);
    assert!(!outcome.perhaps_sent());
}

#[test]
fn a_refusal_of_the_provider_s_own_asks_the_next() {
    for (status, body, kind) in [
        (503, "{}", Kind::ProviderDown),
        (429, "{}", Kind::RateLimited),
        (401, "{}", Kind::AuthFailed),
        (408, "{}", Kind::Transient),
        (413, "{}", Kind::TooLarge),
        (
            422,
            r#"{"ErrorCode":300,"Message":"Invalid email request"}"#,
            Kind::Refused,
        ),
        (
            422,
            r#"{"ErrorCode":400,"Message":"Sender signature not found"}"#,
            Kind::Refused,
        ),
    ] {
        let (apis, message, extras) = (apis(), message(), Extras::new());
        let (asked, outcome) = turned(
            InTurn::new(&apis, &message, &extras),
            vec![Ok(response(status, body)), Ok(taken("r-1"))],
        );
        assert_eq!(asked, [Provider::Postmark, Provider::Resend], "{status}");
        assert_eq!(outcome.sent().map(Sent::provider), Some(Provider::Resend));
        assert_eq!(kinds(&outcome), [(Provider::Postmark, kind)]);
        assert_eq!(outcome.refusals()[0].status(), Some(status));
    }
}

#[test]
fn a_refused_recipient_ends_the_turn_and_no_other_provider_is_asked() {
    let (apis, message, extras) = (apis(), message(), Extras::new());
    let inactive = r#"{"ErrorCode":406,"Message":"You tried to send to a recipient that has been marked as inactive."}"#;
    let (asked, outcome) = turned(
        InTurn::new(&apis, &message, &extras),
        vec![Ok(response(422, inactive))],
    );
    assert_eq!(asked, [Provider::Postmark]);
    assert_eq!(outcome.sent(), None);
    assert_eq!(
        kinds(&outcome),
        [(Provider::Postmark, Kind::RejectedRecipient)]
    );
    assert!(!outcome.perhaps_sent());
}

#[test]
fn a_provider_that_cannot_carry_the_message_is_passed_over_unasked() {
    let apis = vec![
        Api::graph_me(key()).unwrap(),
        Api::postmark(key()).unwrap(),
        Api::mailgun("mg.example.org", &key()).unwrap(),
    ];
    let blind = letter("jöran@example.org", &["hidden@example.org"]);
    let extras = Extras::new();
    let (asked, outcome) = turned(InTurn::new(&apis, &blind, &extras), vec![Ok(taken("m-1"))]);
    assert_eq!(asked, [Provider::Mailgun]);
    assert_eq!(outcome.sent().and_then(Sent::id), Some("m-1"));
    assert_eq!(
        kinds(&outcome),
        [
            (Provider::Graph, Kind::AsciiOnly),
            (Provider::Postmark, Kind::AsciiOnly),
        ]
    );
    let tagged = Extras::new().tag("release").tag("2.0");
    let message = message();
    let (asked, outcome) = turned(
        InTurn::new(&apis, &message, &tagged),
        vec![Ok(taken("m-2"))],
    );
    assert_eq!(asked, [Provider::Mailgun]);
    assert_eq!(
        kinds(&outcome),
        [
            (Provider::Graph, Kind::Unsupported),
            (Provider::Postmark, Kind::BadTag),
        ]
    );
}

#[test]
fn an_inline_part_with_no_html_ends_the_turn_before_anything_is_sent() {
    let logo = Attachment::new("logo.png", "image/png", vec![1])
        .unwrap()
        .inline("logo@example.org")
        .unwrap();
    let message = message().attach(logo).unwrap();
    let (apis, extras) = (apis(), Extras::new());
    let (asked, outcome) = turned(InTurn::new(&apis, &message, &extras), vec![]);
    assert_eq!(asked, []);
    assert_eq!(
        kinds(&outcome),
        [(Provider::Postmark, Kind::InlineWithoutHtml)]
    );
}

#[test]
fn a_request_that_never_left_asks_the_next() {
    for how in [
        UnansweredKind::Unsendable,
        UnansweredKind::Refused,
        UnansweredKind::Unconnected,
    ] {
        let (apis, message, extras) = (apis(), message(), Extras::new());
        let (asked, outcome) = turned(
            InTurn::new(&apis, &message, &extras),
            vec![Err(how), Ok(taken("r-1"))],
        );
        assert_eq!(asked, [Provider::Postmark, Provider::Resend]);
        assert_eq!(outcome.sent().map(Sent::provider), Some(Provider::Resend));
        assert_eq!(outcome.refusals()[0].unanswered(), Some(how));
        assert_eq!(kinds(&outcome), [(Provider::Postmark, Kind::Unanswered)]);
    }
}

#[test]
fn a_request_that_may_have_been_taken_ends_the_turn_unless_twice_is_risked() {
    for how in [UnansweredKind::Broken, UnansweredKind::TimedOut] {
        let (apis, message, extras) = (apis(), message(), Extras::new());
        let (asked, outcome) = turned(InTurn::new(&apis, &message, &extras), vec![Err(how)]);
        assert_eq!(asked, [Provider::Postmark]);
        assert_eq!(outcome.sent(), None);
        assert!(outcome.perhaps_sent());
        assert_eq!(outcome.refusals()[0].unanswered(), Some(how));
        let risked = InTurn::new(&apis, &message, &extras).risking_twice();
        let (asked, outcome) = turned(risked, vec![Err(how), Ok(taken("r-1"))]);
        assert_eq!(asked, [Provider::Postmark, Provider::Resend]);
        assert_eq!(outcome.sent().map(Sent::provider), Some(Provider::Resend));
        assert!(!outcome.perhaps_sent());
        let (_, outcome) = turned(
            InTurn::new(&apis, &message, &extras).risking_twice(),
            vec![Err(how), Ok(response(503, "{}")), Ok(response(503, "{}"))],
        );
        assert!(outcome.perhaps_sent());
        assert_eq!(outcome.refusals().len(), 3);
    }
}

#[test]
fn where_every_provider_refuses_each_refusal_is_kept_in_turn() {
    let (apis, message, extras) = (apis(), message(), Extras::new());
    let (asked, outcome) = turned(
        InTurn::new(&apis, &message, &extras),
        vec![
            Ok(response(503, "{}")),
            Ok(response(429, "{}")),
            Err(UnansweredKind::Unconnected),
        ],
    );
    assert_eq!(
        asked,
        [Provider::Postmark, Provider::Resend, Provider::Mailgun]
    );
    assert_eq!(outcome.sent(), None);
    assert_eq!(
        kinds(&outcome),
        [
            (Provider::Postmark, Kind::ProviderDown),
            (Provider::Resend, Kind::RateLimited),
            (Provider::Mailgun, Kind::Unanswered),
        ]
    );
    assert!(!outcome.perhaps_sent());
}

#[test]
fn with_no_provider_the_turn_is_over_before_it_starts() {
    let (message, extras) = (message(), Extras::new());
    let (asked, outcome) = turned(InTurn::new(&[], &message, &extras), vec![]);
    assert_eq!(asked, []);
    assert_eq!((outcome.sent(), outcome.refusals().len()), (None, 0));
    assert!(!outcome.perhaps_sent());
}

#[test]
fn a_waiting_turn_names_its_api_and_the_refusals_before_it() {
    let apis = vec![
        Api::postmark(key()).unwrap(),
        Api::ses("https://email.eu-west-1.amazonaws.com").unwrap(),
    ];
    let (message, extras) = (message(), Extras::new());
    let Next::Send(_, waiting) = InTurn::new(&apis, &message, &extras).first() else {
        panic!("a request for the first provider");
    };
    assert_eq!(waiting.refusals(), []);
    let Next::Send(request, waiting) = waiting.answered(&response(500, "{}")) else {
        panic!("a request for the second provider");
    };
    assert_eq!(
        waiting.api().base(),
        "https://email.eu-west-1.amazonaws.com"
    );
    assert_eq!(request.headers.get("authorization"), None);
    assert_eq!(waiting.refusals().len(), 1);
    assert!(!format!("{waiting:?}").contains("k3y-value"));
}
