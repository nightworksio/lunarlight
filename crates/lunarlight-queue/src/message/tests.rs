use super::*;
use crate::testing::{Note, event, id, mail};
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
    assert_eq!(
        lunarlight_said::Says::said(&unfit).json(),
        r#"{"id":"queue.unreadable","arguments":{"reason":null}}"#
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
        lunarlight_said::Says::said(&unfit).json(),
        r#"{"id":"queue.unfit","arguments":{"reason":null}}"#
    );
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

fn spent(reason: &str) -> Aside {
    Aside::new(AsideKind::Spent, reason)
}

#[test]
fn a_dead_letter_is_its_event_with_why_it_was_set_aside_and_shows_no_message() {
    let aside = spent("its last try, 5 of 5, failed: down");
    let body = event("d-1", r#"{"text":"secret","count":1}"#);
    let letter = DeadLetter::new(mail(), id("d-1"), Some(body.clone()), 5, aside.clone());
    assert_eq!(letter.queue(), &mail());
    assert_eq!(letter.id(), &id("d-1"));
    assert_eq!(letter.body(), Some(body.as_str()));
    assert_eq!(letter.attempts(), 5);
    assert_eq!(letter.aside(), &aside);
    let written = letter.envelope();
    assert_eq!(
        written,
        concat!(
            r#"{"specversion":"1.0","id":"d-1","source":"/notes","type":"example.note.sent","#,
            r#""deadaside":"spent","deadattempts":5,"deadqueue":"mail","#,
            r#""deadreason":"its last try, 5 of 5, failed: down","#,
            r#""data":{"text":"secret","count":1}}"#,
        )
    );
    // A letter set aside in its turn says why it was, and once.
    let again = DeadLetter::new(
        QueueName::new("dead").unwrap(),
        id("d-1"),
        Some(written),
        u32::MAX,
        Aside::new(AsideKind::Refused, "gone"),
    );
    assert_eq!(
        again.envelope(),
        concat!(
            r#"{"specversion":"1.0","id":"d-1","source":"/notes","type":"example.note.sent","#,
            r#""deadaside":"refused","deadattempts":2147483647,"deadqueue":"dead","#,
            r#""deadreason":"gone","data":{"text":"secret","count":1}}"#,
        )
    );
    let shown = format!("{letter:?}");
    assert!(!shown.contains("secret"), "{shown}");
    assert!(shown.contains(&format!("{} bytes", body.len())), "{shown}");
}

#[test]
fn a_body_that_is_no_event_is_the_data_of_an_event_of_its_own() {
    let aside = || Aside::new(AsideKind::Unreadable, "the document is not JSON");
    let body = Some("not \"json\"".to_owned());
    let quoted = DeadLetter::new(mail(), id("u-1"), body, 1, aside());
    assert_eq!(
        quoted.envelope(),
        concat!(
            r#"{"specversion":"1.0","id":"u-1","source":"mail","#,
            r#""type":"io.nightworks.lunarlight.queue.unread","#,
            r#""deadaside":"unreadable","deadattempts":1,"deadqueue":"mail","#,
            r#""deadreason":"the document is not JSON","data":"not \"json\""}"#,
        )
    );
    let bytes = DeadLetter::new(mail(), id("u-2"), None, 2, aside());
    assert_eq!(bytes.body(), None);
    assert!(format!("{bytes:?}").contains("0 bytes"), "{bytes:?}");
    let read = opened(&bytes.envelope()).unwrap();
    assert_eq!(read.event_type(), UNREAD);
    assert_eq!(read.data().unwrap().as_bytes(), b"null");
}

#[test]
fn a_reason_is_written_without_what_no_attribute_holds() {
    let reason = "a\nb\u{7f}c\u{fdcf}\u{fdd0}d\u{fdef}\u{fdf0}e\u{fffd}\u{fffe}f\u{1ffff}g";
    let whole = "a b c\u{fdcf} d \u{fdf0}e\u{fffd} f g";
    assert_eq!(attributable(reason), whole);
    let letter = DeadLetter::new(mail(), id("r-1"), Some(event("r-1", "1")), 1, spent(reason));
    let read = opened(&letter.envelope()).unwrap();
    assert_eq!(read.extension(DEAD_REASON), Some(&Value::from(whole)));
}
