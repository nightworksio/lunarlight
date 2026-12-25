use std::sync::Arc;

use lunarlight_clock::Clock as _;
use lunarlight_mail::{Mailbox, MessageId, Recipients};

use super::*;
use crate::testing::{ADA, FROM, Kept, clock, run};

/// A message of a few words, and what it is written as.
fn outgoing() -> Outgoing {
    let to = vec![Mailbox::parse(ADA).unwrap()];
    let recipients = Recipients::new(to, Vec::new(), Vec::new()).unwrap();
    let id = MessageId::new("7", "notes.example").unwrap();
    let message = Message::new(Mailbox::parse(FROM).unwrap(), recipients, id, clock().now())
        .subject("Hello")
        .text("Words.");
    let written = message.written(usize::MAX).unwrap();
    Outgoing::new(message, written)
}

#[test]
fn a_message_on_its_way_out_is_held_in_both_of_its_forms() {
    let outgoing = outgoing();
    let text = outgoing.written().text().to_owned();
    assert!(text.contains("\r\nSubject: Hello\r\n"), "{text}");
    assert!(text.ends_with("\r\n\r\nWords.\r\n"), "{text}");
    assert_eq!(outgoing.written().envelope().to()[0].to_string(), ADA);
    // The message writes itself as it was written.
    let again = outgoing.message().written(usize::MAX).unwrap();
    assert_eq!(again.text(), text);
    let message = outgoing.clone().into_message();
    assert_eq!(message.written(usize::MAX).unwrap().text(), text);
    let (written, envelope) = outgoing.into_written().into_parts();
    assert_eq!(written, text);
    assert_eq!(envelope.from().to_string(), "hello@notes.example");
}

#[test]
fn a_message_on_its_way_out_shows_its_length_and_nothing_of_it() {
    let outgoing = outgoing();
    let bytes = outgoing.written().text().len();
    assert_ne!(bytes, 0);
    assert_eq!(
        format!("{outgoing:?}"),
        format!("Outgoing {{ bytes: {bytes}, .. }}")
    );
}

#[test]
fn a_mail_that_was_taken_names_what_took_it_and_its_id_for_it() {
    let carried = Carried::new("kept");
    assert_eq!(carried.by(), "kept");
    assert_eq!(carried.id(), None);
    let known = carried.clone().identified("b7bc2f4a");
    assert_eq!(known.by(), "kept");
    assert_eq!(known.id(), Some("b7bc2f4a"));
    assert_ne!(known, carried);
}

#[test]
fn a_transport_is_one_behind_a_reference_a_box_and_a_trait_object() {
    let kept = Arc::new(Kept::taking());
    let taken = Ok(Carried::new("kept"));
    let borrowed: &Kept = &kept;
    assert_eq!(run(borrowed.carry(outgoing())), taken);
    let chosen: Box<dyn DynTransport> = Box::new(Arc::clone(&kept));
    assert_eq!(run(chosen.carry(outgoing())), taken);
    assert_eq!(run(chosen.carry_boxed(outgoing())), taken);
    let written = kept.written();
    assert_eq!(written.len(), 3);
    assert_eq!(written[0], outgoing().written().text());
    let refusing = Kept::answering(Err(MailError::undelivered(true)));
    assert_eq!(
        run(refusing.carry(outgoing())),
        Err(MailError::undelivered(true))
    );
}
