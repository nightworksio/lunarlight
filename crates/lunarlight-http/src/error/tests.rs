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
fn a_secret_in_the_url_reaches_neither_the_url_nor_the_reason() {
    let url = SecretText::plain("https://api.example/bot")
        .then_secret(Secret::named("BOT_TOKEN", a_credential()))
        .then("/send");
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
        .then_secret(Secret::new(a_credential()))
        .then("/")
        .then_secret(Secret::new(longer.clone()))
        .then_secret(Secret::new(""));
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
