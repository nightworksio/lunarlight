use lunarlight_mail::Kind;

use super::*;
use crate::testing::{ADA, reason};

#[test]
fn a_mail_holds_what_it_was_composed_of() {
    let mail = Mail::new("Ada <ada@example.test>", "Hello", "A few words.").unwrap();
    assert_eq!(mail.to, [Mailbox::parse("Ada <ada@example.test>").unwrap()]);
    assert_eq!(mail.subject, "Hello");
    assert_eq!(mail.text, "A few words.");
    assert_eq!(mail.html, None);
    assert_eq!(mail.reply_to, None);
    assert_eq!(MOST_MESSAGE_BYTES, 1_048_576);
}

#[test]
fn a_mail_takes_more_recipients_an_html_part_and_where_replies_go() {
    let mail = Mail::new(ADA, "Hello", "Words.")
        .unwrap()
        .also("grace@example.test")
        .unwrap()
        .html("<p>Words.</p>")
        .reply_to("help@notes.example")
        .unwrap();
    let addressed: Vec<String> = mail.to.iter().map(Mailbox::written).collect();
    assert_eq!(addressed, [ADA, "grace@example.test"]);
    assert_eq!(mail.html.as_deref(), Some("<p>Words.</p>"));
    assert_eq!(
        mail.reply_to.as_ref().map(Mailbox::written).as_deref(),
        Some("help@notes.example")
    );
    assert_eq!(mail.subject, "Hello");
    assert_eq!(mail.text, "Words.");
}

#[test]
fn an_address_beyond_ascii_is_taken_as_a_person_types_it() {
    let mail = Mail::new("jos\u{e9}@example.test", "Hello", "Words.").unwrap();
    assert_eq!(mail.to[0].written(), "jos\u{e9}@example.test");
}

#[test]
fn an_address_that_would_add_a_field_or_a_recipient_is_refused() {
    let mail = || Mail::new(ADA, "Hello", "Words.").unwrap();
    assert_eq!(reason(Mail::new("", "Hello", "Words.")), Kind::Empty);
    assert_eq!(
        reason(Mail::new(
            "ada@example.test\r\nBcc: eve@example.test",
            "s",
            "t"
        )),
        Kind::Control
    );
    assert_eq!(
        reason(Mail::new("ada@example.test, eve@example.test", "s", "t")),
        Kind::Unaddressed
    );
    assert_eq!(reason(Mail::new("ada", "s", "t")), Kind::Unaddressed);
    assert_eq!(reason(mail().also("eve@example.test\nx")), Kind::Control);
    assert_eq!(reason(mail().also("eve")), Kind::Unaddressed);
    assert_eq!(reason(mail().reply_to("eve@")), Kind::BadDomain);
    assert_eq!(
        reason(mail().reply_to("a b@example.test")),
        Kind::Unaddressed
    );
}

#[test]
fn a_mail_shows_how_much_it_holds_and_none_of_it() {
    let mail = Mail::new(ADA, "Sign in", "Follow https://notes.example/in?token=t0p")
        .unwrap()
        .html("<a href=\"https://notes.example/in?token=t0p\">in</a>");
    let shown = format!("{mail:?}");
    assert_eq!(
        shown,
        "Mail { recipients: 1, reply_to: false, subject_bytes: 7, text_bytes: 41, html_bytes: Some(51) }"
    );
    let plain = format!("{:?}", Mail::new(ADA, "", "").unwrap());
    assert_eq!(
        plain,
        "Mail { recipients: 1, reply_to: false, subject_bytes: 0, text_bytes: 0, html_bytes: None }"
    );
    let answered = Mail::new(ADA, "", "").unwrap();
    let answered = answered.reply_to("help@notes.example").unwrap();
    let shown = format!("{answered:?}");
    assert!(shown.contains("reply_to: true"), "{shown}");
    assert!(!shown.contains("notes.example"), "{shown}");
}
