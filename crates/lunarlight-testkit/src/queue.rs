//! A queue that keeps what it is sent, and one a program keeps itself.

use std::sync::Arc;
use std::time::Duration;

use lunarlight_queue::{
    Backlog, Claim, DeadLetter, Delivery, KvQueue, MessageId, NoVisibility, Outgoing, QueueName,
    Sender, SenderError, Verdict,
};
use lunarlight_store::StoreError;

use crate::awaited::awaited;
use crate::held::Held;
use crate::{FakeKv, StoppedClock};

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

/// A [`Backlog`] in memory, for the tests of a host that polls one: a real
/// queue over a [`FakeKv`], on a clock the test moves, which can be told to
/// fail. It passes `queue_conformance` as every other does.
#[derive(Debug)]
pub struct FakeBacklog {
    kv: Arc<FakeKv>,
    queue: KvQueue<Arc<FakeKv>, StoppedClock>,
}

impl FakeBacklog {
    /// One that reads `clock` and claims two messages of a queue at a time,
    /// each for `visibility`.
    ///
    /// # Errors
    ///
    /// [`NoVisibility`] where `visibility` is less than a millisecond.
    pub fn new(clock: &StoppedClock, visibility: Duration) -> Result<Self, NoVisibility> {
        let kv = Arc::new(FakeKv::default());
        let queue = KvQueue::shared(Arc::clone(&kv), clock.clone(), visibility)?;
        Ok(Self {
            kv,
            queue: queue.batch(2),
        })
    }

    /// Fails the next call of its store with `error`.
    pub fn fail_next(&self, error: StoreError) {
        self.kv.fail_next(error);
    }
}

impl Backlog for FakeBacklog {
    fn most(&self) -> u32 {
        self.queue.most()
    }

    async fn claim(&self, queue: &QueueName) -> Result<Vec<Delivery>, StoreError> {
        self.queue.claim(queue).await
    }

    async fn settle(
        &self,
        queue: &QueueName,
        claim: &Claim,
        verdict: &Verdict,
    ) -> Result<bool, StoreError> {
        self.queue.settle(queue, claim, verdict).await
    }

    async fn aside(&self, queue: &QueueName, most: u32) -> Result<Vec<DeadLetter>, StoreError> {
        self.queue.aside(queue, most).await
    }

    async fn revive(&self, queue: &QueueName, id: &MessageId) -> Result<bool, StoreError> {
        self.queue.revive(queue, id).await
    }

    async fn revive_all(&self, queue: &QueueName) -> Result<u64, StoreError> {
        self.queue.revive_all(queue).await
    }

    async fn discard(&self, queue: &QueueName, id: &MessageId) -> Result<bool, StoreError> {
        self.queue.discard(queue, id).await
    }

    async fn forget(&self, queue: &QueueName, older_than: Duration) -> Result<u64, StoreError> {
        self.queue.forget(queue, older_than).await
    }
}

impl Sender for FakeBacklog {
    async fn send(&self, queue: &QueueName, messages: Vec<Outgoing>) -> Result<(), SenderError> {
        self.queue.send(queue, messages).await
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
    fn a_backlog_fails_as_it_is_told_and_keeps_what_it_holds() {
        let clock = StoppedClock::default();
        let backlog = FakeBacklog::new(&clock, Duration::from_secs(60)).unwrap();
        let mail = queue("mail");
        finished(mail.send(&backlog, id("a"), &Reset)).unwrap();
        let away = StoreError::unavailable("the test took it away");
        backlog.fail_next(away.clone());
        assert_eq!(finished(backlog.claim(mail.name())), Err(away));
        assert_eq!(finished(backlog.claim(mail.name())).unwrap().len(), 1);
        assert!(backlog.lasts());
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
