use lunarlight_secret::SecretText;

use super::*;
use crate::{Headers, MediaReading, Response, UnansweredKind};

fn unreached() -> HttpError {
    let url = SecretText::plain("https://api.example/notes");
    HttpError::new(UnansweredKind::Unconnected, &url, "refused")
}

#[test]
fn an_error_of_the_request_s_own_holds_nothing_of_an_answer() {
    let none = ServiceAnswer::NONE;
    assert_eq!(none, ServiceAnswer::default());
    assert_eq!(
        (none.status(), none.code(), none.retry_after(), none.said()),
        (None, None, None, None)
    );
    assert_eq!((none.too_long(), none.most()), (None, None));
    assert_eq!(none.unanswered_by(), None);
    assert!(none.source().is_none());
}

#[test]
fn what_a_service_answered_is_read_back_as_it_was_kept() {
    let answered = ServiceAnswer::of(429)
        .coded(Some("rate_limited"))
        .waiting(Some(Duration::from_secs(30)))
        .saying(Some(Quoted::new("slow down")));
    assert_eq!(answered.status(), Some(429));
    assert_eq!(answered.code(), Some("rate_limited"));
    assert_eq!(answered.retry_after(), Some(Duration::from_secs(30)));
    assert_eq!(answered.said().map(Quoted::as_str), Some("slow down"));
    assert_eq!((answered.too_long(), answered.most()), (None, None));
    assert_eq!(answered.unanswered_by(), None);
    assert!(answered.source().is_none());

    let bare = ServiceAnswer::of(503);
    assert_eq!(
        (bare.status(), bare.code(), bare.retry_after(), bare.said()),
        (Some(503), None, None, None)
    );
}

#[test]
fn two_answers_that_hold_the_same_are_equal_however_they_were_made() {
    assert_eq!(
        ServiceAnswer::of(500).coded(None).saying(None),
        ServiceAnswer::of(500)
    );
    assert_eq!(
        ServiceAnswer::of(500).coded(Some("down")).coded(None),
        ServiceAnswer::of(500)
    );
    assert_eq!(
        ServiceAnswer::of(500)
            .waiting(Some(Duration::ZERO))
            .waiting(None),
        ServiceAnswer::of(500)
    );
    assert_ne!(
        ServiceAnswer::of(500).coded(Some("down")),
        ServiceAnswer::of(500)
    );
    assert_ne!(
        ServiceAnswer::of(500).waiting(Some(Duration::ZERO)),
        ServiceAnswer::of(500)
    );
    assert_ne!(ServiceAnswer::of(500), ServiceAnswer::of(502));
    // A part set later leaves the parts set before as they were.
    let both = ServiceAnswer::of(400)
        .coded(Some("bad"))
        .saying(Some(Quoted::new("no")));
    assert_eq!(
        (both.code(), both.said().map(Quoted::as_str)),
        (Some("bad"), Some("no"))
    );
}

#[test]
fn a_code_and_what_was_said_cannot_show_a_credential() {
    let token = ["ghp", "_0123456789abcdef", "ABCDEF0123456789abcd"].concat();
    let answered = ServiceAnswer::of(401)
        .coded(Some(&format!("token={token}")))
        .saying(Some(Quoted::new(format!("password={token}"))));
    let shown = format!("{answered:?}");
    assert!(!shown.contains(&token), "{shown}");
    assert!(!answered.code().unwrap().contains(&token));
    assert!(!answered.said().unwrap().as_str().contains(&token));
}

#[test]
fn nothing_answered_keeps_the_client_s_account() {
    let http = unreached();
    for answered in [
        ServiceAnswer::unanswered(http.clone()),
        ServiceAnswer::from(http.clone()),
    ] {
        assert_eq!(answered.unanswered_by(), Some(&http));
        assert_eq!(answered.status(), None);
        assert_eq!(
            answered.source().map(ToString::to_string),
            Some(http.to_string())
        );
        assert!(answered.source().unwrap().source().is_none());
    }
    let shown = format!("{:?}", ServiceAnswer::unanswered(http));
    assert!(shown.contains("Unconnected"), "{shown}");
}

#[test]
fn an_answer_too_long_names_the_limit_that_held() {
    let long = ServiceAnswer::from(TooLong::new(4096));
    assert_eq!(
        (long.status(), long.too_long(), long.most()),
        (None, Some(TooLong::new(4096)), Some(4096))
    );
    let unbound = ServiceAnswer::of(200).cut(TooLong::new(usize::MAX));
    assert_eq!(unbound.status(), Some(200));
    assert_eq!(unbound.too_long(), Some(TooLong::new(usize::MAX)));
    assert_eq!(unbound.most(), None);
}

#[test]
fn a_call_s_refusal_hands_over_its_status_its_words_and_its_limit() {
    let refused = Response::new(403, Headers::new(), r#"{"message":"Bad credentials"}"#)
        .json_body(MediaReading::Strict)
        .unwrap_err();
    let said = refused.said().cloned();
    assert!(said.is_some());
    let answered = ServiceAnswer::from(refused.clone());
    assert_eq!(answered.status(), Some(403));
    assert_eq!(answered.said(), said.as_ref());
    assert_eq!((answered.too_long(), answered.retry_after()), (None, None));
    assert_eq!(answered.unanswered_by(), None);
    // The refusal is the answer's source, whole, and nothing is beneath it.
    let source = answered.source().unwrap();
    assert_eq!(source.downcast_ref::<CallError>(), Some(&refused));
    assert!(source.source().is_none());
    // The same parts put together by hand have no refusal beneath them.
    let by_hand = ServiceAnswer::of(403).saying(said);
    assert!(by_hand.source().is_none());
    assert_ne!(answered, by_hand);
    assert_eq!(answered, ServiceAnswer::from(refused));

    let long = Response::new(200, Headers::new(), "{}")
        .within(1)
        .json_body(MediaReading::Strict)
        .unwrap_err();
    let limit = long.too_long();
    assert!(limit.is_some());
    let answered = ServiceAnswer::from(long.clone());
    assert_eq!(
        (answered.status(), answered.too_long(), answered.said()),
        (Some(200), limit, None)
    );
    assert_eq!(
        answered.source().unwrap().downcast_ref::<CallError>(),
        Some(&long)
    );
    // A part set afterwards leaves the refusal beneath as it was.
    let waiting = answered.waiting(Some(Duration::from_secs(1))).coded(None);
    assert_eq!(
        waiting.source().unwrap().downcast_ref::<CallError>(),
        Some(&long)
    );
}
