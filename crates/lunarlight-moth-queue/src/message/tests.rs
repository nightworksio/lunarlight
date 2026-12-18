use super::*;
use crate::testing::{Note, id, mail, note};
use crate::tries::AsideKind;

#[test]
fn a_message_is_written_as_compact_json_and_read_back() {
    let sent = Note {
        text: "Hello, \"you\"\n".to_owned(),
        count: 3,
    };
    let json = written(&sent);
    assert_eq!(json, r#"{"text":"Hello, \"you\"\n","count":3}"#);
    assert_eq!(read::<Note>(&json), Ok(sent));
}

#[test]
fn what_is_no_json_or_no_such_message_is_unreadable_and_says_why() {
    let broken = read::<Note>("{\"text\":").unwrap_err();
    assert_eq!(broken.kind(), "unreadable");
    assert_ne!(broken.reason(), "");
    let twice = read::<Note>(r#"{"text":"a","text":"b","count":1}"#).unwrap_err();
    assert!(
        twice
            .reason()
            .ends_with("an object has a key more than once")
    );
    let unfit = read::<Note>(r#"{"count":1}"#).unwrap_err();
    assert_eq!(
        unfit.to_string(),
        "the value is not a message its queue takes: it has no text"
    );
    assert_eq!(unfit.reason(), unfit.to_string());
    let counted = read::<Note>(r#"{"text":"a","count":"1"}"#).unwrap_err();
    assert!(counted.reason().ends_with("it has no count"));
}

#[test]
fn an_unfit_value_keeps_its_reason_without_a_credential() {
    let unfit = Unfit::new("postgres://app:hunter2@db/app password=hunter2 is not a note");
    assert_eq!(unfit.kind(), "unfit");
    assert_eq!(
        unfit.reason(),
        "postgres://[REDACTED]@db/app password=[REDACTED] is not a note"
    );
    assert_eq!(
        unfit.to_string(),
        format!(
            "the value is not a message its queue takes: {}",
            unfit.reason()
        )
    );
}

#[test]
fn an_envelope_holds_the_id_and_the_message_and_opens_to_them() {
    let json = written(&note("hi"));
    let text = envelope(&id("delivery-7"), &json);
    assert_eq!(
        text,
        r#"{"id":"delivery-7","message":{"text":"hi","count":1}}"#
    );
    assert_eq!(opened(&text), Ok((id("delivery-7"), json)));
}

#[test]
fn an_envelope_with_more_members_opens_to_what_it_names() {
    let text = r#"{ "sent": 1, "message": [1, 2], "id": "x" }"#;
    assert_eq!(opened(text), Ok((id("x"), "[1, 2]".to_owned())));
}

#[test]
fn what_is_no_envelope_is_refused_with_why() {
    let why = |text: &str| opened(text).unwrap_err().reason().to_owned();
    assert_eq!(why(r#"{"message":{}}"#), "the envelope has no id");
    assert_eq!(why(r#"{"id":7,"message":{}}"#), "the envelope has no id");
    assert_eq!(why(r#"["x",{}]"#), "the envelope has no id");
    assert_eq!(why(r#"{"id":"x"}"#), "the envelope has no message");
    let twice = "an object has a key more than once";
    assert!(why(r#"{"id":"x","id":"y","message":{}}"#).ends_with(twice));
    let inner = why(r#"{"id":"x","message":{"a":1,"a":2}}"#);
    assert!(
        inner.ends_with(twice),
        "the message's own members too: {inner}"
    );
    assert_eq!(
        why(r#"{"id":"a b","message":{}}"#),
        "a message's id may not hold the byte at 1"
    );
    assert_ne!(why("not json"), "");
}

#[test]
fn a_dead_letter_is_one_body_and_shows_no_message() {
    let aside = Aside::new(AsideKind::Spent, "its last try, 5 of 5, failed: down");
    let letter = DeadLetter::new(
        mail(),
        id("d-1"),
        r#"{"text":"secret","count":1}"#.to_owned(),
        5,
        aside.clone(),
    );
    assert_eq!(letter.queue(), &mail());
    assert_eq!(letter.id(), &id("d-1"));
    assert_eq!(letter.json(), r#"{"text":"secret","count":1}"#);
    assert_eq!(letter.attempts(), 5);
    assert_eq!(letter.aside(), &aside);
    assert_eq!(
        letter.envelope(),
        r#"{"queue":"mail","id":"d-1","message":{"text":"secret","count":1},"attempts":5,"aside":"spent","reason":"its last try, 5 of 5, failed: down"}"#
    );
    let shown = format!("{letter:?}");
    assert!(!shown.contains("secret"), "{shown}");
    assert!(shown.contains("27 bytes"), "{shown}");
}

#[test]
fn a_body_that_could_not_be_read_is_kept_in_its_letter_as_a_string_or_null() {
    let aside = || Aside::new(AsideKind::Unreadable, "the envelope has no id");
    let quoted = DeadLetter::unread(mail(), id("u-1"), Some("not \"json\""), 1, aside());
    assert_eq!(quoted.json(), r#""not \"json\"""#);
    assert!(quoted.envelope().contains(r#""message":"not \"json\"""#));
    let bytes = DeadLetter::unread(mail(), id("u-2"), None, 2, aside());
    assert_eq!(bytes.json(), "null");
    assert_eq!(bytes.attempts(), 2);
    assert!(bytes.envelope().contains(r#""message":null"#));
}
