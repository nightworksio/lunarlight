use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use lunarlight_json::{New, Node, Step};
use lunarlight_queue::{
    Consumer, Envelope, Message, Queue, Received, STANDARD_TRIES, Tries, Unfit, WorkError,
};
use lunarlight_rand::Undrawn;
use lunarlight_testkit::{FakeKv, StoppedClock, answered};

use super::*;

/// A note of one text.
struct Note(String);

impl Message for Note {
    fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
        write(&New::Object(vec![("text", New::String(&self.0))]))
    }

    fn read(node: Node<'_>) -> Result<Self, Unfit> {
        let text = node.get(Step::Key("text")).and_then(|text| text.as_str());
        let text = text.ok_or_else(|| Unfit::new("it has no text"))?;
        Ok(Self(text.to_owned()))
    }
}

fn mail() -> QueueName {
    QueueName::new("mail").unwrap()
}

/// What the notes say of themselves as events.
fn notes() -> Envelope {
    Envelope::new("/notes", "example.note.sent").unwrap()
}

/// The queue `mail`, tried three times, whose handler answers as its note
/// says: `done`, `later` for a wait of 90 seconds, `days` for a wait of two
/// days, `never`, and `again` for the queue's own wait.
fn queues() -> Queues {
    let handler = |received: Received<Note>| async move {
        match received.message().0.as_str() {
            "done" => Ok(()),
            "later" => Err(WorkError::after("busy", Duration::from_secs(90))),
            "days" => Err(WorkError::after("closed", Duration::from_hours(48))),
            "never" => Err(WorkError::never("gone")),
            _ => Err(WorkError::again("down")),
        }
    };
    let queue = Queue::new(mail(), notes()).tries(Tries {
        attempts: 3,
        longest_named: Duration::from_hours(72),
        ..STANDARD_TRIES
    });
    Queues::new()
        .with(Consumer::new(queue, handler, Undrawn))
        .unwrap()
}

/// The consumers of [`queues`], without marks.
fn consuming(queues: &Queues) -> Consuming<'_> {
    Consuming { queues, once: None }
}

fn envelope(id: &str, text: &str) -> String {
    format!(
        r#"{{"specversion":"1.0","id":"{id}","source":"/notes","type":"example.note.sent","data":{{"text":"{text}"}}}}"#
    )
}

fn settle(consuming: &Consuming<'_>, queue: &str, body: Option<&str>, attempts: u32) -> Settled {
    answered(consuming.settle(queue, "0a1b2c", body, attempts)).unwrap()
}

/// The letter a message was set aside as.
fn letter(settled: Settled) -> DeadLetter {
    match settled {
        Settled::Aside(letter) => letter,
        other => panic!("not set aside: {other:?}"),
    }
}

#[test]
fn work_done_is_acknowledged() {
    let body = envelope("n-1", "done");
    assert_eq!(
        settle(&consuming(&queues()), "mail", Some(&body), 1),
        Settled::Ack
    );
}

#[test]
fn work_that_may_pass_is_retried_after_its_wait_in_whole_seconds() {
    let queues = queues();
    let consuming = consuming(&queues);
    let later = envelope("n-1", "later");
    assert_eq!(
        settle(&consuming, "mail", Some(&later), 1),
        Settled::Retry { delay: Some(90) }
    );
    let again = envelope("n-2", "again");
    assert_eq!(
        settle(&consuming, "mail", Some(&again), 2),
        Settled::Retry { delay: Some(60) }
    );
}

#[test]
fn a_wait_past_twelve_hours_is_set_aside_as_too_long() {
    let body = envelope("n-1", "days");
    let letter = letter(settle(&consuming(&queues()), "mail", Some(&body), 1));
    assert_eq!(letter.aside().kind(), AsideKind::TooLong);
    assert_eq!(
        letter.aside().reason(),
        "it is to wait 172800s, longer than the 43200s Workers Queues hold a message"
    );
    assert_eq!(letter.id().as_str(), "n-1");
    assert_eq!(letter.attempts(), 1);
}

#[test]
fn work_that_never_will_pass_is_set_aside_with_its_message_and_its_reason() {
    let body = envelope("n-1", "never");
    let letter = letter(settle(&consuming(&queues()), "mail", Some(&body), 2));
    assert_eq!(letter.queue(), &mail());
    assert_eq!(letter.id().as_str(), "n-1");
    assert_eq!(letter.body(), Some(body.as_str()));
    assert_eq!(letter.attempts(), 2);
    assert_eq!(letter.aside().kind(), AsideKind::Refused);
    assert_eq!(letter.aside().reason(), "gone");
}

#[test]
fn the_last_try_that_fails_is_set_aside_as_spent() {
    let body = envelope("n-1", "again");
    let letter = letter(settle(&consuming(&queues()), "mail", Some(&body), 3));
    assert_eq!(letter.aside().kind(), AsideKind::Spent);
}

#[test]
fn a_queue_no_consumer_reads_here_is_handed_back() {
    let body = envelope("n-1", "done");
    let handed_back = Settled::Retry { delay: None };
    assert_eq!(
        settle(&consuming(&queues()), "post", Some(&body), 1),
        handed_back
    );
    assert_eq!(
        settle(&consuming(&queues()), "Not A Name", Some(&body), 1),
        handed_back
    );
    // Nor is one it cannot read set aside where no consumer would read it.
    for body in [Some("plain words"), None] {
        let settled = settle(&consuming(&queues()), "post", body, 1);
        assert_eq!(settled, handed_back, "{body:?}");
    }
}

#[test]
fn a_body_that_is_no_event_is_set_aside_unread_under_the_platform_id() {
    let queues = queues();
    let consuming = consuming(&queues);
    for body in [Some("plain words"), Some(r#"{"message":{}}"#), None] {
        let letter = letter(settle(&consuming, "mail", body, 2));
        assert_eq!(letter.id().as_str(), "0a1b2c", "{body:?}");
        assert_eq!(letter.body(), body);
        assert_eq!(letter.attempts(), 2, "{body:?}");
        assert_eq!(letter.aside().kind(), AsideKind::Unreadable, "{body:?}");
    }
    let letter = letter(settle(&consuming, "mail", None, 1));
    assert_eq!(letter.aside().reason(), "its body is no text");
}

#[test]
fn a_message_unread_under_a_platform_id_that_is_no_id_is_handed_back() {
    let queues = queues();
    let consumer = consuming(&queues);
    let settling = consumer.settle("mail", "has space", Some("words"), 1);
    assert_eq!(answered(settling).unwrap(), Settled::Retry { delay: None });
}

#[test]
fn with_marks_a_message_done_is_acknowledged_and_not_handled_again() {
    static HANDLED: AtomicU32 = AtomicU32::new(0);
    let handler = |_: Received<Note>| async {
        HANDLED.fetch_add(1, Ordering::SeqCst);
        Ok(())
    };
    let queue = Queue::new(mail(), notes());
    let marks = Once::new(
        FakeKv::default(),
        StoppedClock::default(),
        vec!["once".to_owned()],
    );
    let queues = Queues::new()
        .with(Consumer::new(queue, handler, Undrawn))
        .unwrap();
    let consuming = Consuming {
        queues: &queues,
        once: Some(&marks),
    };
    let body = envelope("n-1", "done");
    for attempt in 1..=2 {
        assert_eq!(
            settle(&consuming, "mail", Some(&body), attempt),
            Settled::Ack
        );
    }
    assert_eq!(HANDLED.load(Ordering::SeqCst), 1);
}

#[test]
fn its_debug_shows_a_letter_as_a_dead_letter_shows_itself() {
    assert_eq!(format!("{:?}", Settled::Ack), "Ack");
    assert_eq!(
        format!("{:?}", Settled::Retry { delay: Some(3) }),
        "Retry { delay: Some(3) }"
    );
    let body = envelope("n-1", "never");
    let shown = format!(
        "{:?}",
        settle(&consuming(&queues()), "mail", Some(&body), 1)
    );
    assert!(shown.starts_with("Aside(DeadLetter {"), "{shown}");
    assert!(!shown.contains("never\""), "{shown}");
}

/// A message set aside as a letter of `bytes` bytes of message.
fn aside(id: &str, bytes: usize) -> Settled {
    Settled::Aside(DeadLetter::new(
        mail(),
        MessageId::new(id).unwrap(),
        Some("x".repeat(bytes)),
        1,
        Aside::new(AsideKind::Refused, "gone"),
    ))
}

#[test]
fn the_letters_of_a_batch_are_sent_in_batches_that_say_where_each_message_is() {
    let settled = vec![
        Settled::Ack,
        aside("a", 1),
        Settled::Retry { delay: None },
        aside("b", 127_800),
        aside("c", 127_800),
        aside("d", 1),
    ];
    let letters = letters(&settled);
    assert_eq!(
        letters.unsent,
        Vec::<(usize, lunarlight_queue::SenderError)>::new()
    );
    let letters = letters.batches;
    let at: Vec<&[usize]> = letters.iter().map(|(at, _)| at.as_slice()).collect();
    assert_eq!(at, [&[1, 3][..], &[4, 5][..]]);
    let ids: Vec<Vec<&str>> = letters
        .iter()
        .map(|(_, batch)| batch.iter().map(|one| one.id.as_str()).collect())
        .collect();
    assert_eq!(ids, [vec!["a", "b"], vec!["c", "d"]]);
    let Settled::Aside(first) = &settled[1] else {
        panic!("set aside")
    };
    assert_eq!(letters[0].1[0].body, first.envelope());
    assert_eq!(letters[0].1[0].delay, 0);
}

#[test]
fn a_batch_with_nothing_set_aside_has_no_letters() {
    let settled = [Settled::Ack, Settled::Retry { delay: Some(3) }];
    let letters = letters(&settled);
    assert_eq!(
        letters.batches,
        Vec::<(Vec<usize>, Vec<crate::pure::plan::Planned>)>::new()
    );
    assert_eq!(
        letters.unsent,
        Vec::<(usize, lunarlight_queue::SenderError)>::new()
    );
}

#[test]
fn a_letter_larger_than_a_message_holds_is_unsent_and_the_others_are_sent() {
    let settled = vec![aside("a", 1), aside("b", 128_000), aside("c", 1)];
    let letters = letters(&settled);
    let [(at, refused)] = letters.unsent.as_slice() else {
        panic!("one letter is unsent: {:?}", letters.unsent);
    };
    assert_eq!(*at, 1);
    assert_eq!(refused.reason(), lunarlight_queue::SenderErrorKind::Refused);
    assert!(
        refused.said().starts_with("the message b is "),
        "{}",
        refused.said()
    );
    let [(at, batch)] = letters.batches.as_slice() else {
        panic!("one batch is sent: {:?}", letters.batches);
    };
    assert_eq!(at, &[0, 2]);
    let ids: Vec<&str> = batch.iter().map(|one| one.id.as_str()).collect();
    assert_eq!(ids, ["a", "c"]);
}

#[test]
fn the_first_error_of_a_run_is_kept_and_the_run_goes_on() {
    let mut first = First::new();
    let mut ran = 0;
    for done in [Ok(()), Err("acked"), Ok(()), Err("retried")] {
        ran += 1;
        first.keep(done);
    }
    assert_eq!(ran, 4);
    assert_eq!(first.into_result(), Err("acked"));
    assert_eq!(First::<&str>::new().into_result(), Ok(()));
}

#[test]
fn a_run_throws_what_the_platform_threw_only_where_it_could_not_be_reached() {
    let threw = || {
        let mut first = First::new();
        first.keep(Err("the platform threw"));
        first
    };
    let own = || "the run's own stop";
    let unreached = StopError::unreached("no answer");
    assert_eq!(thrown_by(&unreached, threw(), own), "the platform threw");
    assert_eq!(
        thrown_by(&unreached, First::new(), own),
        "the run's own stop"
    );
    let failed = StopError::failed("the order was refused");
    assert_eq!(thrown_by(&failed, threw(), own), "the run's own stop");
}
