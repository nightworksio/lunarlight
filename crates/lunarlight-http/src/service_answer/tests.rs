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

#[test]
fn the_limit_is_worded_where_one_held_and_left_out_where_none_did() {
    for (answered, expected) in [
        (ServiceAnswer::NONE, ""),
        (ServiceAnswer::of(503), ""),
        (ServiceAnswer::from(TooLong::new(1)), ", which is 1 byte"),
        (
            ServiceAnswer::of(200).cut(TooLong::new(4096)),
            ", which is 4096 bytes",
        ),
        (ServiceAnswer::from(TooLong::new(usize::MAX)), ""),
    ] {
        assert_eq!(answered.clause().to_string(), expected);
    }
}

/// A reason, then the answer as a client's message opens with it.
struct Opening<'a>(&'a ServiceAnswer);

impl fmt::Display for Opening<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt_after(&"refused", f)
    }
}

#[test]
fn a_message_opens_with_the_reason_then_the_limit_and_the_status() {
    let http = unreached();
    let cases = [
        (ServiceAnswer::NONE, "refused".to_owned()),
        (ServiceAnswer::of(429), "refused (429)".to_owned()),
        (
            ServiceAnswer::from(TooLong::new(4096)),
            "refused, which is 4096 bytes".to_owned(),
        ),
        (
            ServiceAnswer::of(200).cut(TooLong::new(1)),
            "refused, which is 1 byte (200)".to_owned(),
        ),
        (
            ServiceAnswer::of(200).cut(TooLong::new(usize::MAX)),
            "refused (200)".to_owned(),
        ),
        // The words and the wait are each client's to place.
        (
            ServiceAnswer::of(503)
                .waiting(Some(Duration::from_secs(9)))
                .saying(Some(Quoted::new("down"))),
            "refused (503)".to_owned(),
        ),
        (
            ServiceAnswer::unanswered(http.clone()),
            format!("refused: {http}"),
        ),
    ];
    for (answered, expected) in cases {
        assert_eq!(Opening(&answered).to_string(), expected);
        let refused = Message::plain("acme.refused", "refused");
        assert_eq!(answered.around(&refused).english(), expected);
    }
}

#[test]
fn an_answer_around_a_reason_keeps_the_reasons_id_within_its_own() {
    let refused = Message::plain("acme.refused", "refused");
    let json = |answered: ServiceAnswer| Says::said(&answered.around(&refused)).json();
    let own = r#"{"id":"acme.refused","arguments":{}}"#;
    assert_eq!(json(ServiceAnswer::NONE), own);
    let limit = format!(r#"{{"id":"http.answer.limit","arguments":{{"fault":{own},"most":1}}}}"#);
    let cut = ServiceAnswer::of(200).cut(TooLong::new(1));
    assert_eq!(
        json(cut),
        format!(r#"{{"id":"http.answer.status","arguments":{{"fault":{limit},"status":200}}}}"#)
    );
    let unanswered = json(ServiceAnswer::unanswered(unreached()));
    assert!(unanswered.starts_with(r#"{"id":"http.answer.unanswered","arguments":{"fault":"#));
    assert!(unanswered.contains(r#""unanswered":{"id":"http.unanswered.unconnected""#));
}

#[test]
fn what_the_service_said_is_quoted_last_and_private() {
    let refused = Message::plain("acme.refused", "refused");
    let own = r#"{"id":"acme.refused","arguments":{}}"#;
    for silent in [
        ServiceAnswer::NONE,
        ServiceAnswer::of(403),
        ServiceAnswer::of(403).saying(Some(Quoted::new(""))),
    ] {
        let said = silent.quoted_after(&refused);
        assert_eq!(said.english(), "refused");
        assert_eq!(Says::said(&said).json(), own);
    }
    let answered = ServiceAnswer::of(403).saying(Some(Quoted::new("no scope")));
    let said = answered.quoted_after(&refused);
    assert_eq!(said.english(), "refused: no scope");
    assert_eq!(
        Says::said(&said).json(),
        format!(r#"{{"id":"http.answer.said","arguments":{{"fault":{own},"said":null}}}}"#)
    );
}

#[test]
fn what_every_client_explains_alike_is_three_sentences() {
    let unused = "Nothing the service answered was used.";
    assert_eq!(
        ServiceAnswer::explained_unasked().to_string(),
        "Nothing was asked of the service."
    );
    assert_eq!(ServiceAnswer::explained_unused().to_string(), unused);
    for ((what, means, todo), expected) in [
        (
            ServiceAnswer::explained_unanswered(),
            [
                "The service did not answer.",
                "The request may or may not have reached it.",
                "Check that the service can be reached from here, then try again.",
            ],
        ),
        (
            ServiceAnswer::explained_waiting(),
            [
                "The service asks to be left alone for a while.",
                unused,
                "Wait as long as it asked, then ask again.",
            ],
        ),
        (
            ServiceAnswer::explained_unread(),
            [
                "The service's answer cannot be read.",
                unused,
                "Try again later, and report the service if it answers the same.",
            ],
        ),
    ] {
        assert_eq!([what, means, todo].map(|one| one.to_string()), expected);
    }
}

/// An error of a client, as one holds its answer.
struct Held {
    answered: ServiceAnswer,
}

crate::answers!(Held.answered:
    status,
    /// A word of the client's own.
    code,
    retry_after,
    said,
    most,
    unanswered_by,
);

#[test]
fn an_error_s_methods_answer_each_part_from_its_answer() {
    let http = unreached();
    let cases = [
        ServiceAnswer::NONE,
        ServiceAnswer::of(429)
            .coded(Some("rate_limited"))
            .waiting(Some(Duration::from_secs(30)))
            .saying(Some(Quoted::new("slow down"))),
        ServiceAnswer::of(200).cut(TooLong::new(4096)),
        ServiceAnswer::unanswered(http),
    ];
    let mut answered_some = [false; 6];
    for answered in cases {
        let held = Held {
            answered: answered.clone(),
        };
        assert_eq!(held.status(), answered.status());
        assert_eq!(held.code(), answered.code());
        assert_eq!(held.retry_after(), answered.retry_after());
        assert_eq!(held.said(), answered.said());
        assert_eq!(held.most(), answered.most());
        assert_eq!(held.unanswered_by(), answered.unanswered_by());
        let parts = [
            held.status().is_some(),
            held.code().is_some(),
            held.retry_after().is_some(),
            held.said().is_some(),
            held.most().is_some(),
            held.unanswered_by().is_some(),
        ];
        for (some, part) in answered_some.iter_mut().zip(parts) {
            *some |= part;
        }
    }
    // Each part was answered with something at least once.
    assert_eq!(answered_some, [true; 6]);
}

/// Why a client's error was made, as one names its kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Why {
    Refused,
    TooLong,
    Unanswered(UnansweredKind),
}

/// An error of a client that is made of an answer.
#[derive(Debug, PartialEq, Eq)]
struct Made {
    why: Why,
    answered: ServiceAnswer,
}

impl Made {
    const fn new(why: Why) -> Self {
        Self {
            why,
            answered: ServiceAnswer::NONE,
        }
    }
}

crate::answers!(Made.answered where
    unanswered => Why::Unanswered,
    too_long => Why::TooLong,
    answered,
);

#[test]
fn an_error_is_made_of_a_client_s_account_by_its_kind() {
    let http = unreached();
    let expected = Made {
        why: Why::Unanswered(UnansweredKind::Unconnected),
        answered: ServiceAnswer::unanswered(http.clone()),
    };
    assert_eq!(Made::unanswered(http.clone()), expected);
    assert_eq!(Made::from(http), expected);
}

#[test]
fn an_error_is_made_of_an_answer_too_long_by_its_kind() {
    assert_eq!(
        Made::from(TooLong::new(4096)),
        Made {
            why: Why::TooLong,
            answered: ServiceAnswer::from(TooLong::new(4096)),
        }
    );
}

#[test]
fn an_error_holds_what_the_service_answered_and_stays_of_its_kind() {
    let said = Quoted::new("slow down");
    let made = Made::new(Why::Refused).answered(
        429,
        Some("rate_limited"),
        Some(Duration::from_secs(30)),
        Some(said.clone()),
    );
    assert_eq!(
        made,
        Made {
            why: Why::Refused,
            answered: ServiceAnswer::of(429)
                .coded(Some("rate_limited"))
                .waiting(Some(Duration::from_secs(30)))
                .saying(Some(said)),
        }
    );
    // What was answered before is what the answer replaces.
    assert_eq!(
        made.answered(503, None, None, None),
        Made {
            why: Why::Refused,
            answered: ServiceAnswer::of(503),
        }
    );
}
