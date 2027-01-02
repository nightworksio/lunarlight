//! The queues an application keeps itself, polled from a Worker's cron
//! trigger, where it has no Workers Queues.

use std::sync::Arc;

use lunarlight_queue::{DynBacklog, Polled, Queues};
use lunarlight_store::StoreError;

/// What is polled, and how many times a firing polls it while a queue gave a
/// whole batch.
pub(crate) struct Polling {
    pub(crate) queue: Arc<dyn DynBacklog + Send>,
    pub(crate) rounds: u32,
}

impl Polling {
    /// Hands what is due of `queues` to their consumers, and answers what came
    /// of it and why it stopped, where it did.
    pub(crate) async fn poll(&self, queues: &Queues) -> (Polled, Option<StoreError>) {
        let mut polled = Polled::default();
        let broke = polled.rounds(&self.queue, queues, self.rounds).await;
        (polled, broke.err())
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use lunarlight_queue::{
        Consumer, Envelope, Message, MessageId, Queue, QueueName, Received, Unfit, WorkError,
    };
    use lunarlight_rand::Undrawn;
    use lunarlight_testkit::{FakeBacklog, StoppedClock, answered};

    use super::*;

    /// A message that holds nothing.
    struct Nudge;

    impl Message for Nudge {
        fn json<R>(&self, write: impl FnOnce(&lunarlight_json::New<'_>) -> R) -> R {
            write(&lunarlight_json::New::Object(vec![]))
        }

        fn read(_: lunarlight_json::Node<'_>) -> Result<Self, Unfit> {
            Ok(Self)
        }
    }

    #[test]
    fn a_firing_polls_as_many_rounds_as_it_may_and_says_why_it_stopped() {
        let envelope = Envelope::new("/nudges", "example.nudge.sent").unwrap();
        let nudges = Queue::new(QueueName::new("nudges").unwrap(), envelope);
        let queue = FakeBacklog::new(&StoppedClock::default(), Duration::from_secs(60)).unwrap();
        let queue = Arc::new(queue);
        for id in ["a", "b", "c", "d", "e"] {
            let id = MessageId::new(id).unwrap();
            answered(nudges.send(&*queue, id, &Nudge)).unwrap().unwrap();
        }
        let done = |_: Received<Nudge>| async { Ok::<(), WorkError>(()) };
        let queues = Queues::new().with(Consumer::new(nudges.clone(), done, Undrawn));
        let queues = queues.unwrap();
        let polling = Polling {
            queue: queue.clone(),
            rounds: 2,
        };
        let (polled, broke) = answered(polling.poll(&queues)).unwrap();
        assert_eq!((polled.done, polled.more, broke), (4, true, None));
        let away = StoreError::unavailable("no answer");
        queue.fail_next(away.clone());
        let (polled, broke) = answered(polling.poll(&queues)).unwrap();
        assert_eq!((polled, broke), (Polled::default(), Some(away)));
    }
}
