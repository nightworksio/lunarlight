use std::sync::Mutex;

use super::*;
use crate::testing::{event, id, mail, mail_queue, note, notes, now};

/// A sender that keeps what it was sent, or refuses it.
#[derive(Default)]
struct Kept {
    sent: Mutex<Vec<(QueueName, Vec<Outgoing>)>>,
    refusing: bool,
}

impl Sender for Kept {
    fn send(
        &self,
        queue: &QueueName,
        messages: Vec<Outgoing>,
    ) -> impl Future<Output = Result<(), SenderError>> + Send {
        std::future::ready(if self.refusing {
            Err(SenderError::refused("the message is too large"))
        } else {
            self.sent.lock().unwrap().push((queue.clone(), messages));
            Ok(())
        })
    }
}

#[test]
fn a_queue_is_its_name_and_its_tries() {
    let queue = mail_queue();
    assert_eq!(queue.name(), &mail());
    assert_eq!(queue.envelope(), &notes());
    assert_eq!(queue.held_to(), Tries::STANDARD);
    let once = queue.clone().tries(Tries::ONCE);
    assert_eq!(once.held_to(), Tries::ONCE);
    assert_eq!(once.envelope(), &notes());
    assert_eq!(queue.held_to(), Tries::STANDARD);
    let shown = format!("{once:?}");
    assert!(shown.contains("mail"), "{shown}");
}

#[test]
fn a_message_goes_out_as_an_event_under_its_id() {
    let outgoing = mail_queue().outgoing(id("n-1"), &note("hi")).unwrap();
    assert_eq!(outgoing.id(), &id("n-1"));
    assert_eq!(outgoing.event().id(), "n-1");
    assert_eq!(outgoing.delay(), Duration::ZERO);
    let later = outgoing.clone().after(Duration::from_secs(90));
    assert_eq!(later.delay(), Duration::from_secs(90));
    assert_eq!(later.envelope(), outgoing.envelope());
    let data = r#"{"text":"hi","count":1}"#;
    assert_eq!(outgoing.envelope(), event("n-1", data));
    // What the envelope costs, as `envelope` says it.
    let named = "n-1/notesexample.note.sent".len();
    assert_eq!(outgoing.envelope().len(), 59 + named + data.len());
}

#[test]
fn a_message_no_consumer_would_read_is_refused_unsent() {
    let queue = mail_queue();
    let written = r#"{"text":"","count":1}"#.len();
    let most = "x".repeat(crate::MOST_MESSAGE_BYTES - written);
    let longest = queue.outgoing(id("n-1"), &note(&most)).unwrap();
    assert!(crate::event::opened(&longest.envelope()).is_ok());
    let refused = queue.outgoing(id("n-1"), &note(&format!("{most}x")));
    let refused = refused.unwrap_err();
    assert_eq!(refused.kind(), "refused");
    assert_eq!(refused.said(), "data: the event is longer than is read");
    let sender = Kept::default();
    let unsent = now(queue.send(&sender, id("n-1"), &note(&format!("{most}x"))));
    assert_eq!(unsent, Err(refused));
    assert_eq!(
        *sender.sent.lock().unwrap(),
        Vec::<(QueueName, Vec<Outgoing>)>::new()
    );
}

const PARENT: &str = "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01";

#[test]
fn a_message_carries_the_span_it_is_sent_from() {
    let context = SpanContext::received([("traceparent", PARENT), ("tracestate", "a=1")]).unwrap();
    let sent = mail_queue().outgoing(id("n-1"), &note("hi")).unwrap();
    assert_eq!(sent.clone().traced(None), sent);
    let traced = sent.clone().traced(Some(&context));
    assert_eq!(traced.event().trace(), Some(context.clone()));
    assert_eq!(traced.id(), sent.id());
    let bare = sent
        .clone()
        .traced(Some(&context.with_state(TraceState::new())));
    assert_eq!(bare.envelope().len(), sent.envelope().len() + 72);
}

#[test]
fn a_tracestate_past_512_bytes_is_left_out_whole() {
    let carried = |last: usize| {
        let state = format!("a={},b={}", "x".repeat(256), "y".repeat(last));
        let headers = [("traceparent", PARENT), ("tracestate", state.as_str())];
        let context = SpanContext::received(headers).unwrap();
        let sent = mail_queue().outgoing(id("n-1"), &note("hi")).unwrap();
        let trace = sent.traced(Some(&context)).event().trace().unwrap();
        assert_eq!(trace.traceparent(), PARENT);
        trace.state().to_string().len()
    };
    assert_eq!(carried(251), 512);
    assert_eq!(carried(252), 0);
}

#[test]
fn an_outgoing_message_shows_its_length_and_not_what_it_says() {
    let outgoing = mail_queue().outgoing(id("n-1"), &note("hunter2")).unwrap();
    let shown = format!("{outgoing:?}");
    assert!(!shown.contains("hunter2"), "{shown}");
    assert!(shown.contains("28 bytes"), "{shown}");
    assert!(shown.contains("n-1"), "{shown}");
}

#[test]
fn a_queue_sends_through_any_sender() {
    let sender = Kept::default();
    let queue = mail_queue();
    now(queue.send(&sender, id("n-1"), &note("hi"))).unwrap();
    let chosen: Box<dyn DynSender> = Box::new(Kept::default());
    now(queue.send(&*chosen, id("n-2"), &note("there"))).unwrap();
    let sent = sender.sent.lock().unwrap();
    assert_eq!(sent.len(), 1);
    let (to, messages) = &sent[0];
    assert_eq!(to, &mail());
    assert_eq!(messages, &[queue.outgoing(id("n-1"), &note("hi")).unwrap()]);
}

#[test]
fn a_refusal_is_the_senders() {
    let sender = Kept {
        refusing: true,
        ..Kept::default()
    };
    let refused = now(mail_queue().send(&sender, id("n-1"), &note("hi"))).unwrap_err();
    assert_eq!(refused.reason(), SenderErrorKind::Refused);
    assert_eq!(refused.kind(), "refused");
    assert_eq!(refused.said(), "the message is too large");
    assert_eq!(
        refused.to_string(),
        "the messages were not sent: the message is too large"
    );
}

#[test]
fn a_store_that_failed_is_a_queue_that_failed_alike() {
    let away = SenderError::from(StoreError::unavailable("no answer in 5s"));
    assert_eq!(away.reason(), SenderErrorKind::Unavailable);
    assert_eq!(away.kind(), "unavailable");
    let refused = SenderError::from(StoreError::refused("UNIQUE constraint failed"));
    assert_eq!(refused.kind(), "refused");
    let unaddressed = SenderError::from(StoreError::unaddressed("no address"));
    assert_eq!(unaddressed.kind(), "refused");
    assert_eq!(SenderErrorKind::Unavailable.name(), "unavailable");
    assert_eq!(SenderErrorKind::Refused.name(), "refused");
}

#[test]
fn a_queues_own_words_are_kept_without_a_credential() {
    let said = "connect failed: postgres://app:hunter2@db/app password=hunter2";
    let error = SenderError::unavailable(said);
    assert!(!error.said().contains("hunter2"));
    assert!(!error.to_string().contains("hunter2"));
    assert!(!format!("{error:?}").contains("hunter2"));
}
