use std::time::Duration;

use lunarlight_http::{Method, UnansweredKind};
use lunarlight_mail::vendors::Kind;
use lunarlight_testkit::ScriptedHttp;

use super::*;
use crate::testing::{answer, key, mail, mailer, run};

const POSTMARK: &str = "https://api.postmarkapp.com/email";
const RESEND: &str = "https://api.resend.com/emails";

/// Postmark first, then Resend.
fn two() -> Vec<Api> {
    vec![Api::postmark(key()).unwrap(), Api::resend(key()).unwrap()]
}

/// What sending the tests' mail through `apis` over `http` came to.
fn sent(apis: Apis<&ScriptedHttp>) -> Result<Carried, MailError> {
    run(mailer(apis).send(mail()))
}

/// Why sending the tests' mail through `apis` failed.
fn unsent(apis: Apis<&ScriptedHttp>) -> MailError {
    let error = sent(apis).unwrap_err();
    assert_eq!(error.reason(), MailErrorKind::Undelivered);
    assert_eq!(error.engine(), None);
    error
}

/// The kind of each provider's refusal `error` holds, in turn.
fn kinds(error: &MailError) -> Vec<Kind> {
    let refusals = error.providers().iter();
    refusals
        .map(lunarlight_mail::vendors::Error::reason)
        .collect()
}

#[test]
fn a_mail_the_first_provider_takes_is_known_by_its_id_there() {
    let taken = answer(200, r#"{"MessageID":"b7bc2f4a"}"#, None);
    let http = ScriptedHttp::default().answering(Method::Post, POSTMARK, taken);
    let carried = sent(Apis::new(two(), &http).unwrap());
    assert_eq!(carried, Ok(Carried::new("postmark").identified("b7bc2f4a")));
    assert_eq!(http.finish(), Ok(()));
    let asked = http.sent();
    assert_eq!(asked.len(), 1);
    let body = String::from_utf8(asked[0].body.clone()).unwrap();
    assert!(body.contains("ada@example.test"), "{body}");
    assert!(body.contains("It waits for you."), "{body}");
    let shown = format!("{:?}", asked[0]);
    assert!(!shown.contains("server-token"), "{shown}");
}

#[test]
fn a_provider_that_gives_no_id_took_the_mail_all_the_same() {
    let http = ScriptedHttp::default().answering(Method::Post, POSTMARK, answer(200, "{}", None));
    let carried = sent(Apis::new(two(), &http).unwrap()).unwrap();
    assert_eq!(carried.by(), "postmark");
    assert_eq!(carried.id(), None);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn the_next_provider_is_asked_where_one_is_down() {
    let taken = answer(200, r#"{"id":"4ef9a417"}"#, None);
    let http = ScriptedHttp::default()
        .answering(Method::Post, POSTMARK, answer(500, "{}", None))
        .answering(Method::Post, RESEND, taken);
    let carried = sent(Apis::new(two(), &http).unwrap());
    assert_eq!(carried, Ok(Carried::new("resend").identified("4ef9a417")));
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_mail_no_provider_took_says_why_each_did_not_and_when_to_ask_again() {
    let http = ScriptedHttp::default()
        .answering(Method::Post, POSTMARK, answer(429, "{}", Some("30")))
        .answering(Method::Post, RESEND, answer(503, "{}", None));
    let error = unsent(Apis::new(two(), &http).unwrap());
    assert_eq!(http.finish(), Ok(()));
    assert_eq!(kinds(&error), [Kind::RateLimited, Kind::ProviderDown]);
    assert!(error.transient());
    assert_eq!(error.retry_after(), Some(Duration::from_secs(30)));
    assert!(!error.perhaps_sent());
    let failure = error.failure();
    assert_eq!(failure.kind(), "after");
    assert_eq!(failure.named(), Some(Duration::from_secs(30)));
}

#[test]
fn a_refused_recipient_ends_the_turn_and_is_named_by_no_error() {
    let inactive = r#"{"ErrorCode":406,"Message":"Inactive recipient ada@example.test"}"#;
    let http =
        ScriptedHttp::default().answering(Method::Post, POSTMARK, answer(422, inactive, None));
    let error = unsent(Apis::new(two(), &http).unwrap());
    assert_eq!(http.finish(), Ok(()));
    assert_eq!(kinds(&error), [Kind::RejectedRecipient]);
    assert!(!error.transient());
    assert_eq!(error.failure().kind(), "never");
    assert_eq!(
        error.to_string(),
        "the mail was not sent; Postmark: the provider refused a recipient (422 406)"
    );
    let shown = format!("{error:?}");
    assert!(!shown.contains("ada@example.test"), "{shown}");
    assert!(!shown.contains("Inactive"), "{shown}");
}

#[test]
fn a_request_left_unanswered_is_sent_on_unless_the_mail_goes_at_most_once() {
    let scripted =
        || ScriptedHttp::default().failing(Method::Post, POSTMARK, UnansweredKind::TimedOut);
    let taken = answer(200, r#"{"id":"4ef9a417"}"#, None);
    let http = scripted().answering(Method::Post, RESEND, taken);
    let carried = sent(Apis::new(two(), &http).unwrap());
    assert_eq!(carried.map(|carried| carried.by()), Ok("resend"));
    assert_eq!(http.finish(), Ok(()));

    let http = scripted();
    let error = unsent(Apis::new(two(), &http).unwrap().at_most_once());
    assert_eq!(http.finish(), Ok(()));
    assert_eq!(kinds(&error), [Kind::Unanswered]);
    assert!(error.perhaps_sent());
    assert!(error.transient());
    assert_eq!(error.retry_after(), None);
    assert_eq!(error.failure().kind(), "again");
}

#[test]
fn a_provider_never_reached_took_nothing_so_the_next_is_asked_even_at_most_once() {
    let taken = answer(200, r#"{"id":"4ef9a417"}"#, None);
    let http = ScriptedHttp::default()
        .unreached(Method::Post, POSTMARK)
        .answering(Method::Post, RESEND, taken);
    let carried = sent(Apis::new(two(), &http).unwrap().at_most_once());
    assert_eq!(carried.map(|carried| carried.by()), Ok("resend"));
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_list_of_no_provider_and_one_whose_requests_are_signed_are_refused() {
    let http = ScriptedHttp::default();
    let none = Apis::new(Vec::new(), &http).unwrap_err();
    assert_eq!(none.reason(), MailErrorKind::NoProvider);
    let ses = Api::ses("https://email.eu-west-1.amazonaws.com").unwrap();
    let mut signed = two();
    signed.push(ses);
    let refused = Apis::new(signed, &http).unwrap_err();
    assert_eq!(refused.reason(), MailErrorKind::Unsigned);
    assert_eq!(Apis::new(two(), &http).map(|apis| apis.once), Ok(false));
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn the_transport_shows_its_providers_and_neither_a_key_nor_its_client() {
    let http = ScriptedHttp::default();
    let apis = Apis::new(two(), &http).unwrap();
    assert_eq!(
        format!("{apis:?}"),
        "Apis { providers: [\"postmark\", \"resend\"], once: false, .. }"
    );
    let once = format!("{:?}", apis.at_most_once());
    assert!(once.contains("once: true"), "{once}");
    assert!(!once.contains("server-token"), "{once}");
    assert_eq!(http.finish(), Ok(()));
}
