use lunarlight_queue::{Aside, AsideKind, QueueName, SenderErrorKind};

use super::*;

fn id(text: &str) -> MessageId {
    MessageId::new(text).unwrap()
}

/// The queue of notes the tests send to.
fn mail() -> lunarlight_queue::Queue<Note> {
    let envelope = lunarlight_queue::Envelope::new("/notes", "example.note.sent").unwrap();
    lunarlight_queue::Queue::new(QueueName::new("mail").unwrap(), envelope)
}

fn planned(name: &str, bytes: usize) -> Planned {
    Planned {
        id: id(name),
        body: "x".repeat(bytes),
        delay: 0,
    }
}

/// Each batch, as the ids of its messages.
fn named(batches: &[Vec<Planned>]) -> Vec<Vec<&str>> {
    batches
        .iter()
        .map(|batch| batch.iter().map(|one| one.id.as_str()).collect())
        .collect()
}

#[test]
fn a_wait_is_its_whole_seconds_rounded_up_and_none_past_twelve_hours() {
    for (after, whole) in [
        (Duration::ZERO, Some(0)),
        (Duration::from_nanos(1), Some(1)),
        (Duration::from_millis(1_500), Some(2)),
        (Duration::from_secs(90), Some(90)),
        (Duration::from_hours(12), Some(43_200)),
        (Duration::new(43_199, 1), Some(43_200)),
        (Duration::new(43_200, 1), None),
        (Duration::from_secs(43_201), None),
        (Duration::from_secs(4_294_967_296), None),
        (Duration::MAX, None),
    ] {
        assert_eq!(seconds(after), whole, "{after:?}");
    }
}

#[test]
fn a_message_is_sent_in_its_envelope_held_back_its_whole_seconds() {
    let queue = mail();
    let outgoing = queue
        .outgoing(id("n-1"), &Note)
        .unwrap()
        .after(Duration::from_millis(2_500));
    let planned = Planned::sent(&outgoing).unwrap();
    assert_eq!(planned.id, id("n-1"));
    assert_eq!(planned.body, outgoing.envelope());
    assert!(planned.body.ends_with(r#""data":{}}"#), "{}", planned.body);
    assert_eq!(planned.delay, 3);
}

#[test]
fn a_delay_is_written_where_the_message_asks_for_one() {
    for (delay, written) in [
        (0, None),
        (1, Some(1)),
        (2, Some(2)),
        (43_200, Some(43_200)),
    ] {
        let planned = Planned {
            delay,
            ..planned("n-1", 1)
        };
        assert_eq!(planned.delay_seconds(), written, "{delay}");
    }
}

#[test]
fn a_message_held_back_past_twelve_hours_is_refused_by_its_id() {
    let queue = mail();
    let outgoing = queue
        .outgoing(id("n-1"), &Note)
        .unwrap()
        .after(Duration::from_secs(43_201));
    let refused = Planned::sent(&outgoing).unwrap_err();
    assert_eq!(refused.reason(), SenderErrorKind::Refused);
    assert_eq!(
        refused.said(),
        "the message n-1 is held back 43201s, longer than the 43200s Workers Queues hold one"
    );
}

#[test]
fn a_dead_letter_is_sent_at_once_in_its_own_envelope() {
    let letter = DeadLetter::new(
        QueueName::new("mail").unwrap(),
        id("n-1"),
        Some("{}".to_owned()),
        5,
        Aside::new(AsideKind::Spent, "down"),
    );
    let planned = Planned::letter(&letter);
    assert_eq!(planned.id, id("n-1"));
    assert_eq!(planned.body, letter.envelope());
    assert_eq!(planned.delay, 0);
}

#[test]
fn a_batch_holds_a_hundred_messages_at_most() {
    let many: Vec<Planned> = (0..201).map(|at| planned(&format!("n-{at}"), 1)).collect();
    let batches = batches(many).unwrap();
    let sizes: Vec<usize> = batches.iter().map(Vec::len).collect();
    assert_eq!(sizes, [100, 100, 1]);
    assert_eq!(batches[0][0].id.as_str(), "n-0");
    assert_eq!(batches[2][0].id.as_str(), "n-200");
}

#[test]
fn a_batch_holds_the_bytes_a_batch_takes_at_most() {
    let batches = batches(vec![
        planned("a", 128_000),
        planned("b", 128_000),
        planned("c", 1),
        planned("d", 127_999),
        planned("e", 128_000),
        planned("f", 1),
    ])
    .unwrap();
    assert_eq!(
        named(&batches),
        [vec!["a", "b"], vec!["c", "d", "e"], vec!["f"]]
    );
}

#[test]
fn nothing_is_a_batch_of_nothing() {
    assert_eq!(batches(Vec::new()).unwrap(), Vec::<Vec<Planned>>::new());
}

#[test]
fn a_message_larger_than_one_is_taken_refuses_the_sending_by_its_id() {
    let refused = batches(vec![
        planned("a", 10),
        planned("b", 128_001),
        planned("c", 128_002),
    ])
    .unwrap_err();
    assert_eq!(refused.reason(), SenderErrorKind::Refused);
    assert_eq!(
        refused.said(),
        "the message b is 128001 bytes, more than the 128000 a message of Workers Queues holds"
    );
    assert!(batches(vec![planned("a", 128_000)]).is_ok());
}

#[test]
fn its_debug_measures_its_body() {
    let shown = format!("{:?}", planned("n-1", 4));
    assert_eq!(
        shown,
        r#"Planned { id: MessageId("n-1"), body: 4 bytes, delay: 0 }"#
    );
}

/// A message of no fields.
struct Note;

impl lunarlight_queue::Message for Note {
    fn json<R>(&self, write: impl FnOnce(&lunarlight_json::New<'_>) -> R) -> R {
        write(&lunarlight_json::New::Object(Vec::new()))
    }

    fn read(_: lunarlight_json::Node<'_>) -> Result<Self, lunarlight_queue::Unfit> {
        Ok(Self)
    }
}
