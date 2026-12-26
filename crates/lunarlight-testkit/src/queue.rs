//! A queue that keeps what it is sent.

use lunarlight_queue::{Outgoing, QueueName, Sender, SenderError};

use crate::awaited::awaited;
use crate::held::Held;

/// A [`Sender`] that delivers nothing: it keeps each message it is sent,
/// with its queue, for the test to read, and can be told to fail.
///
/// It keeps every message, two of one id among them, as a host whose queue
/// cannot tell them apart does.
#[derive(Debug, Default)]
pub struct FakeSender {
    held: Held<Sending>,
}

#[derive(Default)]
struct Sending {
    sent: Vec<(QueueName, Outgoing)>,
    fails: Option<SenderError>,
}

impl FakeSender {
    /// Fails the next sending with `error`, none of its messages kept.
    pub fn fail_next(&self, error: SenderError) {
        self.held.lock().fails = Some(error);
    }

    /// Every message it was sent and the queue it was sent to, in order.
    #[must_use]
    pub fn sent(&self) -> Vec<(QueueName, Outgoing)> {
        self.held.lock().sent.clone()
    }

    fn send_now(&self, queue: &QueueName, messages: Vec<Outgoing>) -> Result<(), SenderError> {
        let mut held = self.held.lock();
        if let Some(error) = held.fails.take() {
            return Err(error);
        }
        let sent = messages.into_iter().map(|one| (queue.clone(), one));
        held.sent.extend(sent);
        Ok(())
    }
}

impl Sender for FakeSender {
    async fn send(&self, queue: &QueueName, messages: Vec<Outgoing>) -> Result<(), SenderError> {
        awaited(|| self.send_now(queue, messages)).await
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_json::{New, Node, Options};
    use lunarlight_queue::{Envelope, Message, MessageId, Queue, Unfit};

    use super::*;
    use crate::testing::finished;

    /// A message that holds a credential, which no fake shows.
    struct Reset;

    impl Message for Reset {
        fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
            write(&New::String("hunter2"))
        }

        fn read(_: Node<'_>) -> Result<Self, Unfit> {
            Ok(Self)
        }
    }

    fn queue(name: &str) -> Queue<Reset> {
        let envelope = Envelope::new("/resets", "example.reset.asked").unwrap();
        Queue::new(QueueName::new(name).unwrap(), envelope)
    }

    fn id(text: &str) -> MessageId {
        MessageId::new(text).unwrap()
    }

    #[test]
    fn each_message_is_kept_with_its_queue_in_the_order_it_was_sent() {
        let sender = FakeSender::default();
        let (mail, pages) = (queue("mail"), queue("pages"));
        for (queue, one) in [(&mail, "a"), (&pages, "b"), (&mail, "a")] {
            assert_eq!(finished(queue.send(&sender, id(one), &Reset)), Ok(()));
        }
        let sent = sender.sent();
        let sent: Vec<(&str, &str)> = sent
            .iter()
            .map(|(queue, outgoing)| (queue.as_str(), outgoing.id().as_str()))
            .collect();
        assert_eq!(sent, [("mail", "a"), ("pages", "b"), ("mail", "a")]);
    }

    #[test]
    fn a_sending_told_to_fail_keeps_nothing_and_the_next_is_taken() {
        let sender = FakeSender::default();
        sender.fail_next(SenderError::unavailable("the test took it away"));
        let mail = queue("mail");
        let away = finished(mail.send(&sender, id("a"), &Reset));
        assert_eq!(away, Err(SenderError::unavailable("the test took it away")));
        assert_eq!(sender.sent(), Vec::<(QueueName, Outgoing)>::new());
        assert_eq!(finished(mail.send(&sender, id("a"), &Reset)), Ok(()));
        assert_eq!(sender.sent().len(), 1);
    }

    #[test]
    fn a_sending_nobody_waits_for_sends_nothing_and_no_message_is_shown() {
        let sender = FakeSender::default();
        let mail = queue("mail");
        drop(mail.send(&sender, id("a"), &Reset));
        assert_eq!(sender.sent(), Vec::<(QueueName, Outgoing)>::new());
        finished(mail.send(&sender, id("a"), &Reset)).unwrap();
        let sent = lunarlight_json::parse_unique("null", &Options::new()).unwrap();
        assert!(Reset::read(sent.root()).is_ok());
        assert_eq!(format!("{sender:?}"), "FakeSender { held: .. }");
    }
}
