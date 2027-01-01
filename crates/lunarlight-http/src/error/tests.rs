use lunarlight_secret::Secret;

use super::*;
use crate::testing::a_credential;

fn plain() -> SecretText {
    SecretText::plain("https://api.example/v1/items")
}

#[test]
fn each_way_to_go_unanswered_reads_as_a_sentence() {
    let said = |how| HttpError::new(how, &plain(), "said so").to_string();
    let url = "https://api.example/v1/items";
    assert_eq!(
        said(UnansweredKind::Unsendable),
        format!("{url} cannot be sent as it is written: said so")
    );
    assert_eq!(
        said(UnansweredKind::Refused),
        format!("{url} may not be reached: said so")
    );
    assert_eq!(
        said(UnansweredKind::Unconnected),
        format!("{url} could not be reached: said so")
    );
    assert_eq!(
        said(UnansweredKind::Broken),
        format!("{url} broke off before it answered: said so")
    );
    assert_eq!(
        said(UnansweredKind::TimedOut),
        format!("{url} did not answer in time: said so")
    );
    for how in UnansweredKind::ALL {
        let error = HttpError::new(how, &plain(), "said so");
        assert_eq!(
            lunarlight_said::Says::said(&error).json(),
            format!(
                r#"{{"id":"http.unanswered.{}","arguments":{{"url":null,"reason":null}}}}"#,
                how.name()
            )
        );
    }
}

#[test]
fn each_kind_has_a_name_of_its_own_and_says_whether_anything_was_sent_or_connected() {
    let kinds = [
        (UnansweredKind::Unsendable, "unsendable", true, true, false),
        (UnansweredKind::Refused, "refused", true, true, false),
        (
            UnansweredKind::Unconnected,
            "unconnected",
            true,
            false,
            false,
        ),
        (UnansweredKind::Broken, "broken", false, false, true),
        (UnansweredKind::TimedOut, "timed_out", false, false, true),
    ];
    for (unanswered, kind, unsent, refused, connected) in kinds {
        assert_eq!(unanswered.name(), kind);
        assert_eq!(UnansweredKind::named(kind), Some(unanswered));
        assert_eq!(unanswered.unsent(), unsent, "{kind}");
        assert_eq!(unanswered.refused_before_sending(), refused, "{kind}");
        assert_eq!(unanswered.connected(), connected, "{kind}");
        let error = HttpError::new(unanswered, &plain(), "why");
        assert_eq!(error.connected(), connected, "{kind}");
    }
    assert_eq!(
        UnansweredKind::ALL.map(UnansweredKind::name),
        kinds.map(|(_, kind, ..)| kind)
    );
    assert_eq!(UnansweredKind::named("Refused"), None);
}

#[test]
fn an_error_keeps_what_the_client_said_and_how_often_it_was_tried() {
    let error = HttpError::new(
        UnansweredKind::Unconnected,
        &plain(),
        "connection refused (os error 61)",
    );
    assert_eq!(error.unanswered(), UnansweredKind::Unconnected);
    assert_eq!(error.kind(), "unconnected");
    assert_eq!(error.url(), "https://api.example/v1/items");
    assert_eq!(error.reason(), "connection refused (os error 61)");
    assert_eq!(error.attempts(), 1);
    assert_eq!(error.after(3).attempts(), 3);
}

#[test]
fn a_connection_not_made_says_why_and_no_other_failure_does() {
    let kinds = [
        (UnconnectedKind::TimedOut, "timed_out"),
        (UnconnectedKind::Untrusted, "untrusted"),
        (UnconnectedKind::Other, "other"),
    ];
    for (why, name) in kinds {
        let error = HttpError::unconnecting(&plain(), why, "said so").after(2);
        assert_eq!(error.unconnected(), Some(why));
        assert_eq!(error.unanswered(), UnansweredKind::Unconnected);
        assert_eq!((error.reason(), error.attempts()), ("said so", 2));
        assert_eq!(
            error.to_string(),
            "https://api.example/v1/items could not be reached: said so"
        );
        assert_eq!(why.name(), name);
        assert_eq!(UnconnectedKind::named(name), Some(why));
    }
    assert_eq!(UnconnectedKind::ALL, kinds.map(|(why, _)| why));
    assert_eq!(UnconnectedKind::named("TimedOut"), None);
    // An error whose client does not tell why says so, and one that is not
    // of connecting holds no reason for it.
    for unanswered in UnansweredKind::ALL {
        let error = HttpError::new(unanswered, &plain(), "said so");
        let expected =
            (unanswered == UnansweredKind::Unconnected).then_some(UnconnectedKind::Other);
        assert_eq!(error.unconnected(), expected, "{}", unanswered.name());
    }
}

#[test]
fn a_secret_in_the_url_reaches_neither_the_url_nor_the_reason() {
    let url = SecretText::plain("https://api.example/bot")
        .and_secret(Secret::named("BOT_TOKEN", a_credential()))
        .and("/send");
    let quoted = format!("error sending request for {}", *url.expose());
    let error = HttpError::new(UnansweredKind::Broken, &url, quoted);
    assert_eq!(error.url(), "https://api.example/bot[REDACTED]/send");
    assert_eq!(
        error.reason(),
        "error sending request for https://api.example/bot[REDACTED]/send"
    );
    assert!(!format!("{error:?} {error}").contains(&a_credential()));
}

#[test]
fn a_secret_holding_another_is_taken_out_whole() {
    let longer = format!("{}-longer", a_credential());
    let url = SecretText::plain("https://api.example/")
        .and_secret(Secret::new(a_credential()))
        .and("/")
        .and_secret(Secret::new(longer.clone()))
        .and_secret(Secret::new(""));
    let error = HttpError::new(
        UnansweredKind::Broken,
        &url,
        format!("no route to {longer}"),
    );
    assert_eq!(error.reason(), "no route to [REDACTED]");
}

#[test]
fn a_credential_written_into_a_plain_url_is_withheld_too() {
    let url = format!("https://api.example/items?r={}", a_credential());
    let error = HttpError::new(
        UnansweredKind::TimedOut,
        &SecretText::plain(url.as_str()),
        format!("no answer from {url}"),
    );
    assert_eq!(error.url(), "https://api.example/items?[REDACTED]");
    assert_eq!(
        error.reason(),
        "no answer from https://api.example/items?[REDACTED]"
    );
}

#[test]
fn a_request_that_would_misdirect_a_secret_is_refused_and_keeps_why() {
    let value = a_credential();
    let secret: Secret<String> = Secret::named("API_KEY", value.clone());
    let secret = secret.only_to(["api.example"]).unwrap();
    let refusal = secret.misdirected(Some("evil.example"), true).unwrap();
    let url = SecretText::plain("https://evil.example/v1?key=").and_secret(secret);
    let error = HttpError::misdirecting(&url, refusal.clone());
    assert_eq!(error.unanswered(), UnansweredKind::Refused);
    assert_eq!(error.kind(), "refused");
    assert_eq!(error.misdirected(), Some(&refusal));
    assert_eq!(error.reason(), refusal.to_string());
    assert_eq!(error.attempts(), 1);
    assert_eq!(
        error.to_string(),
        "https://evil.example/v1?[REDACTED] may not be reached: a secret bound to hosts goes \
         to no other, and evil.example is not one of them, in the secret API_KEY"
    );
    for shown in [
        error.to_string(),
        format!("{error:?}"),
        format!("{error:#?}"),
    ] {
        assert!(!shown.contains(&value), "{shown}");
    }
    // Every other failure holds none, and counting its attempts keeps it.
    assert_eq!(
        HttpError::new(UnansweredKind::Refused, &plain(), "said so").misdirected(),
        None
    );
    assert_eq!(error.after(3).misdirected(), Some(&refusal));
}

#[test]
fn an_error_is_small_enough_to_be_a_part_of_every_crate_s_own() {
    // The error of a crate that sends a request holds this one, and a
    // result hands its error back by value, so what a failure seldom
    // holds is behind a pointer. Seven pointers of 64 bits is the most.
    assert!(
        std::mem::size_of::<HttpError>() <= 56,
        "{}",
        std::mem::size_of::<HttpError>()
    );
}
