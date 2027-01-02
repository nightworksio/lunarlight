use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use lunarlight_http::{Headers, Method, Response};
use lunarlight_queue::{Consumer, Received, WorkError};
use lunarlight_rand::Undrawn;
use lunarlight_testkit::{FakeKv, ScriptedHttp, StoppedClock, answered};

use super::*;
use crate::event::Source;
use crate::testing::{Chore, SQS, answer, asked, clock, sqs};

const MAIL: &str = "https://sqs.eu-west-1.amazonaws.com/123456789012/app-mail";
const DEAD: &str = "https://sqs.eu-west-1.amazonaws.com/123456789012/app-mail-dead-letters";

/// Each chore's work: `done` is done, `again` may pass if tried again, and
/// any other never will.
async fn work(received: Received<Chore>) -> Result<(), WorkError> {
    match received.message().0.as_str() {
        "done" => Ok(()),
        "again" => Err(WorkError::again("the service is down")),
        _ => Err(WorkError::never("there is no such chore")),
    }
}

fn queues() -> Queues {
    let consumer = Consumer::new(crate::testing::chores(), work, Undrawn);
    Queues::new().with(consumer).unwrap()
}

/// SQS's message `id`, the chore `chore` on its try `attempt`, from the
/// SQS queue `queue`.
fn record(id: &str, chore: &str, attempt: u32, queue: &str) -> Record {
    let arn = format!("arn:aws:sqs:eu-west-1:123456789012:{queue}");
    Record {
        message_id: format!("sqs-{id}"),
        receipt: format!("handle-{id}"),
        body: crate::testing::event(id, chore),
        attempt,
        source: Source::read(&arn).unwrap(),
        group: None,
    }
}

/// The same, sent in the group `group` of a FIFO queue.
fn grouped(record: Record, group: &str) -> Record {
    Record {
        group: Some(group.to_owned()),
        ..record
    }
}

fn deliveries(http: &Arc<ScriptedHttp>) -> Deliveries<Arc<ScriptedHttp>, StoppedClock> {
    Deliveries::new(queues(), sqs(Arc::clone(http)))
}

fn failures(ids: &[&str]) -> String {
    let items: Vec<String> = ids
        .iter()
        .map(|id| format!(r#"{{"itemIdentifier":"{id}"}}"#))
        .collect();
    format!(r#"{{"batchItemFailures":[{}]}}"#, items.join(","))
}

fn sent_all() -> Response {
    answer(r#"{"Successful":[{"Id":"0","MessageId":"s-1"}],"Failed":[]}"#)
}

#[test]
fn each_message_is_settled_in_sqs_as_its_verdict_says() {
    let http = Arc::new(
        ScriptedHttp::default()
            .answering(Method::Post, SQS, answer("{}"))
            .answering(Method::Post, SQS, sent_all())
            .answering(Method::Post, SQS, answer("{}")),
    );
    let batch = vec![
        record("m-1", "done", 1, "app-mail"),
        record("m-2", "again", 1, "app-mail"),
        record("m-3", "mop", 1, "app-mail"),
    ];
    let answer = answered(deliveries(&http).delivered(batch)).unwrap();
    assert_eq!(answer, failures(&["sqs-m-2"]));
    let asked = asked(&http);
    let actions: Vec<&str> = asked.iter().map(|(action, _)| action.as_str()).collect();
    assert_eq!(
        actions,
        [
            "AmazonSQS.ChangeMessageVisibility",
            "AmazonSQS.SendMessageBatch",
            "AmazonSQS.DeleteMessage",
        ]
    );
    assert_eq!(
        asked.first().unwrap().1,
        format!(r#"{{"QueueUrl":"{MAIL}","ReceiptHandle":"handle-m-2","VisibilityTimeout":30}}"#)
    );
    let letter = &asked.get(1).unwrap().1;
    assert!(
        letter.starts_with(&format!(r#"{{"QueueUrl":"{DEAD}","#)),
        "{letter}"
    );
    for said in [
        r#"\"id\":\"m-3\",\"source\":\"/chores\",\"type\":\"example.chore.asked\""#,
        r#"\"deadaside\":\"refused\",\"deadattempts\":1,\"deadqueue\":\"mail\""#,
        r#"\"deadreason\":\"there is no such chore\",\"data\":{\"chore\":\"mop\"}"#,
    ] {
        assert!(letter.contains(said), "{letter}");
    }
    assert_eq!(
        asked.get(2).unwrap().1,
        format!(r#"{{"QueueUrl":"{MAIL}","ReceiptHandle":"handle-m-3"}}"#)
    );
    http.finish().unwrap();
}

#[test]
fn a_message_past_its_last_try_is_set_aside_unhandled() {
    let http = Arc::new(
        ScriptedHttp::default()
            .answering(Method::Post, SQS, sent_all())
            .answering(Method::Post, SQS, answer("{}")),
    );
    let batch = vec![record("m-1", "done", 6, "app-mail")];
    let answer = answered(deliveries(&http).delivered(batch)).unwrap();
    assert_eq!(answer, failures(&[]));
    let sent = asked(&http);
    let letter = &sent.first().unwrap().1;
    assert!(
        letter.contains(r#"\"deadaside\":\"lapsed\",\"deadattempts\":6"#),
        "{letter}"
    );
    http.finish().unwrap();
}

#[test]
fn a_fifo_batch_after_its_first_failure_is_left_unhandled() {
    let fifo = "https://sqs.eu-west-1.amazonaws.com/123456789012/app-mail.fifo";
    let http = Arc::new(ScriptedHttp::default().answering(Method::Post, SQS, answer("{}")));
    let batch = vec![
        record("m-1", "done", 1, "app-mail.fifo"),
        record("m-2", "again", 2, "app-mail.fifo"),
        record("m-3", "mop", 1, "app-mail.fifo"),
        record("m-4", "done", 1, "app-mail.fifo"),
    ];
    let answer = answered(deliveries(&http).delivered(batch)).unwrap();
    assert_eq!(answer, failures(&["sqs-m-2", "sqs-m-3", "sqs-m-4"]));
    assert_eq!(
        asked(&http),
        [(
            "AmazonSQS.ChangeMessageVisibility".to_owned(),
            format!(
                r#"{{"QueueUrl":"{fifo}","ReceiptHandle":"handle-m-2","VisibilityTimeout":60}}"#
            )
        )]
    );
    http.finish().unwrap();
    let http = Arc::new(ScriptedHttp::default());
    let batch = vec![
        record("m-1", "done", 1, "app-mail.fifo"),
        record("m-2", "done", 1, "app-mail.fifo"),
    ];
    let answer = answered(deliveries(&http).delivered(batch)).unwrap();
    assert_eq!(answer, failures(&[]));
    http.finish().unwrap();
}

#[test]
fn a_fifo_batch_fails_the_later_messages_of_a_failed_message_s_group_alone() {
    let fifo = "https://sqs.eu-west-1.amazonaws.com/123456789012/app-mail.fifo";
    let http = Arc::new(ScriptedHttp::default().answering(Method::Post, SQS, answer("{}")));
    let batch = vec![
        grouped(record("m-1", "done", 1, "app-mail.fifo"), "a"),
        grouped(record("m-2", "again", 2, "app-mail.fifo"), "b"),
        grouped(record("m-3", "done", 1, "app-mail.fifo"), "c"),
        grouped(record("m-4", "done", 1, "app-mail.fifo"), "b"),
        grouped(record("m-5", "done", 1, "app-mail.fifo"), "a"),
    ];
    let answer = answered(deliveries(&http).delivered(batch)).unwrap();
    assert_eq!(answer, failures(&["sqs-m-2", "sqs-m-4"]));
    assert_eq!(
        asked(&http),
        [(
            "AmazonSQS.ChangeMessageVisibility".to_owned(),
            format!(
                r#"{{"QueueUrl":"{fifo}","ReceiptHandle":"handle-m-2","VisibilityTimeout":60}}"#
            )
        )]
    );
    http.finish().unwrap();
}

#[test]
fn a_message_of_no_queue_here_is_left_as_it_is() {
    let http = Arc::new(ScriptedHttp::default());
    let batch = vec![
        record("m-1", "done", 1, "app-post"),
        record("m-2", "done", 1, "other-mail"),
    ];
    let answer = answered(deliveries(&http).delivered(batch)).unwrap();
    assert_eq!(answer, failures(&["sqs-m-1", "sqs-m-2"]));
    // Nor is one it cannot read set aside where no consumer would read it.
    let mut unread = record("m-3", "done", 1, "app-post");
    unread.body = "no event".to_owned();
    let answer = answered(deliveries(&http).delivered(vec![unread])).unwrap();
    assert_eq!(answer, failures(&["sqs-m-3"]));
    http.finish().unwrap();
}

#[test]
fn a_body_that_is_no_event_is_set_aside_under_sqs_id_of_it() {
    let http = Arc::new(
        ScriptedHttp::default()
            .answering(Method::Post, SQS, sent_all())
            .answering(Method::Post, SQS, answer("{}")),
    );
    let mut unread = record("m-1", "done", 1, "app-mail");
    unread.body = "not \"json\"".to_owned();
    let mut unnamed = record("m-2", "done", 1, "app-mail");
    unnamed.body = "not json".to_owned();
    unnamed.message_id = "an id".to_owned();
    let answer = answered(deliveries(&http).delivered(vec![unread, unnamed])).unwrap();
    assert_eq!(answer, failures(&["an id"]));
    let asked = asked(&http);
    let letter = &asked.first().unwrap().1;
    for said in [
        r#"\"id\":\"sqs-m-1\",\"source\":\"mail\""#,
        r#"\"deadaside\":\"unreadable\",\"deadattempts\":1"#,
        r#"\"data\":\"not \\\"json\\\"\""#,
    ] {
        assert!(letter.contains(said), "{letter}");
    }
    assert_eq!(
        asked.get(1).map(|(action, _)| action.as_str()),
        Some("AmazonSQS.DeleteMessage")
    );
    http.finish().unwrap();
}

#[test]
fn a_message_that_could_not_be_set_aside_is_delivered_again() {
    let refused = Response::new(500, Headers::new(), "");
    let http = Arc::new(ScriptedHttp::default().answering(Method::Post, SQS, refused));
    let batch = vec![record("m-1", "mop", 1, "app-mail")];
    let answer = answered(deliveries(&http).delivered(batch)).unwrap();
    assert_eq!(answer, failures(&["sqs-m-1"]));
    http.finish().unwrap();
}

#[test]
fn a_message_set_aside_is_let_go_of_where_its_deletion_fails() {
    let http = Arc::new(
        ScriptedHttp::default()
            .answering(Method::Post, SQS, sent_all())
            .unreached(Method::Post, SQS),
    );
    let batch = vec![record("m-1", "mop", 1, "app-mail")];
    let answer = answered(deliveries(&http).delivered(batch)).unwrap();
    assert_eq!(answer, failures(&[]));
    http.finish().unwrap();
}

#[test]
fn a_message_tried_again_is_named_as_failed_where_its_wait_was_not_kept() {
    let http = Arc::new(ScriptedHttp::default().unreached(Method::Post, SQS));
    let batch = vec![record("m-1", "again", 1, "app-mail")];
    let answer = answered(deliveries(&http).delivered(batch)).unwrap();
    assert_eq!(answer, failures(&["sqs-m-1"]));
    http.finish().unwrap();
}

#[test]
fn a_message_done_before_is_not_done_again_where_marks_are_kept() {
    let handled = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&handled);
    let count = move |_: Received<Chore>| {
        counted.fetch_add(1, Ordering::SeqCst);
        async { Ok::<(), WorkError>(()) }
    };
    let consumer = Consumer::new(crate::testing::chores(), count, Undrawn);
    let queues = Queues::new().with(consumer).unwrap();
    let http = Arc::new(ScriptedHttp::default());
    let once = Once::new(FakeKv::default(), clock(), vec!["done".to_owned()]);
    let deliveries = Deliveries::new(queues, sqs(Arc::clone(&http))).once(once);
    let batch = vec![
        record("m-1", "done", 1, "app-mail"),
        record("m-1", "done", 2, "app-mail"),
    ];
    let answer = answered(deliveries.delivered(batch)).unwrap();
    assert_eq!(answer, failures(&[]));
    assert_eq!(handled.load(Ordering::SeqCst), 1);
    http.finish().unwrap();
    let shown = format!("{deliveries:?}");
    assert!(shown.contains("once: true"), "{shown}");
    assert!(shown.contains("[QueueName(\"mail\")]"), "{shown}");
}

#[test]
fn deliveries_are_handed_over_whatever_their_types() {
    let http = Arc::new(ScriptedHttp::default());
    let boxed: Box<dyn Delivering> = Box::new(deliveries(&http));
    let batch = vec![record("m-1", "done", 1, "app-mail")];
    assert_eq!(answered(boxed.delivered(batch)).unwrap(), failures(&[]));
    assert!(format!("{:?}", deliveries(&http)).contains("once: false"));
    http.finish().unwrap();
}
