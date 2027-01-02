use std::task::Poll;
use std::time::Duration;

use http::Method;
use lunarlight_clock::SystemClock;
use lunarlight_json::{New, Node};
use lunarlight_port::poll_once;
use lunarlight_queue::{
    Consumer, Envelope, KvQueue, Message, MessageId, Queue, QueueName, Received, Unfit, WorkError,
};
use lunarlight_rand::{SystemRandom, Undrawn};
use lunarlight_store::{Kv, Pair, Stamped, StoreError, Versionstamp};

use super::*;
use crate::served::{Answered, Unanswered, respond};
use crate::testing::{received, yielded};
use crate::unserved::Unserved;

/// How long a message is claimed for.
const MINUTE: Duration = Duration::from_secs(60);

/// What the consumer does with a message: its work, a wait nothing wakes.
struct Nudge(bool);

impl Message for Nudge {
    fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
        write(&New::Bool(self.0))
    }

    fn read(node: Node<'_>) -> Result<Self, Unfit> {
        Ok(Self(node.raw() == "true"))
    }
}

fn nudges() -> Queue<Nudge> {
    let name = QueueName::new("nudges").unwrap();
    let carried = Envelope::new("/service", "example.nudge.sent");
    Queue::new(name, carried.unwrap())
}

/// An application that consumes the nudges, yielding at each, and waits at
/// one that says so.
fn app() -> App<()> {
    let handler = |received: Received<Nudge>| async move {
        yielded().await;
        if received.message().0 {
            std::future::pending::<()>().await;
        }
        Ok::<(), WorkError>(())
    };
    App::new(())
        .queue(Consumer::new(nudges(), handler, Undrawn))
        .unwrap()
}

/// A store in memory that says it outlives the program, or that fails.
struct Beyond(lunarlight_store::MemoryKv, bool);

impl Beyond {
    fn reached(&self) -> Result<&lunarlight_store::MemoryKv, StoreError> {
        if self.1 {
            Ok(&self.0)
        } else {
            Err(StoreError::unavailable("no answer"))
        }
    }
}

impl Kv for Beyond {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.reached()?.get(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        self.reached()?.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.reached()?.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        self.reached()?.list(prefix).await
    }
}

/// A queue whose store answers, or does not, and which holds a nudge for each
/// of `sent`.
fn queue(answers: bool, sent: &[bool]) -> Arc<KvQueue<Beyond, SystemClock>> {
    let kv = Beyond(lunarlight_store::MemoryKv::new(), answers);
    let queue = KvQueue::shared(kv, SystemClock, MINUTE).unwrap();
    let nudging = nudges();
    for (n, waits) in sent.iter().enumerate() {
        let id = MessageId::new(&format!("nudge-{n}")).unwrap();
        let sending = nudging.send(&queue, id, &Nudge(*waits));
        assert_eq!(poll_once(sending), Poll::Ready(Ok(())));
    }
    Arc::new(queue)
}

/// What `service` answers a request of.
fn asked(service: impl Into<Service<()>>) -> Result<Answered<()>, Unanswered> {
    let url = "https://notes.example/";
    let body: &[u8] = b"";
    let received = received(&Method::GET, url, &[], body);
    respond(Ok::<_, StoreError>(service.into()), SystemRandom, received)
}

/// The line a service over `queue` writes once it answered a request.
fn line(queue: Arc<KvQueue<Beyond, SystemClock>>) -> Option<String> {
    let answered = asked(Service::polling(app(), queue)).unwrap();
    assert_eq!(answered.response.status(), 404);
    answered.polled().map(|line| line.to_string())
}

#[test]
fn a_batch_is_handed_over_after_a_request_and_said() {
    let queue = queue(true, &[false, false]);
    assert_eq!(
        line(Arc::clone(&queue)).unwrap(),
        "info lunarlight-moth-fastly: the queues were polled: 2 done, 0 to be tried again, 0 set aside, 0 lost"
    );
    assert_eq!(line(queue), None);
}

#[test]
fn a_queue_that_cannot_be_polled_and_a_consumer_that_waits_are_said() {
    let failed = line(queue(false, &[])).unwrap();
    assert!(
        failed.starts_with("error lunarlight-moth-fastly: the queues could not be polled: "),
        "{failed}"
    );
    assert_eq!(
        line(queue(true, &[true])).unwrap(),
        "error lunarlight-moth-fastly: a consumer of the queues waited for what nothing here wakes"
    );
}

#[test]
fn an_application_that_consumes_a_queue_starts_only_over_one_that_lasts() {
    let unstarted = |refused: Result<Answered<()>, Unanswered>| {
        matches!(refused.unwrap_err().unserved, Unserved::Unstarted(_))
    };
    assert!(unstarted(asked(app())));
    let memory = KvQueue::in_memory(SystemClock, MINUTE).unwrap();
    assert!(unstarted(asked(Service::polling(app(), Arc::new(memory)))));
    let none = asked(Service::polling(App::new(()), queue(true, &[]))).unwrap();
    assert!(none.queue.is_none());
}

#[test]
fn a_service_shows_whether_it_keeps_a_queue() {
    let shown = |service: Service<()>| format!("{service:?}");
    assert_eq!(shown(App::new(()).into()), "Service { queue: false, .. }");
    let kept = Service::polling(App::new(()), queue(true, &[]));
    assert_eq!(shown(kept), "Service { queue: true, .. }");
}
