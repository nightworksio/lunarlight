//! An outbox over SQLite: what is written with its data is sent from there,
//! in order about each thing, by any number of relays, and again where one
//! stopped.

#[cfg(test)]
mod outbox {
    use std::time::Duration;

    use lunarlight_json::{New, Node};
    use lunarlight_queue::{
        DeadLetter, Envelope, Message, MessageId, Outbox, Outgoing, Queue, QueueName, Relayed,
        Sender, SenderError, Unfit,
    };
    use lunarlight_store::{Sql as _, Statement};
    use lunarlight_store_sqlite::SqliteSql;
    use lunarlight_testkit::{FakeSender, StoppedClock};

    /// A step of an order, which says nothing.
    struct Step;

    impl Message for Step {
        fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
            write(&New::Null)
        }

        fn read(_: Node<'_>) -> Result<Self, Unfit> {
            Ok(Self)
        }
    }

    fn orders() -> Queue<Step> {
        let envelope = Envelope::new("/orders", "example.order.moved").unwrap();
        Queue::new(QueueName::new("orders").unwrap(), envelope)
    }

    fn id(text: &str) -> MessageId {
        MessageId::new(text).unwrap()
    }

    type Over<'a> = Outbox<&'a SqliteSql, StoppedClock>;

    /// The outbox in `sqlite`, by `clock`, each message claimed for ten
    /// seconds, laid out.
    async fn laid<'a>(sqlite: &'a SqliteSql, clock: &StoppedClock) -> Over<'a> {
        let outbox = Outbox::new(sqlite, clock.clone(), Duration::from_secs(10)).unwrap();
        outbox.lay_out().await.unwrap();
        outbox
    }

    /// Writes each message of `messages`, its id and what it is about, due
    /// after `delay`, in one transaction.
    async fn write(
        sqlite: &SqliteSql,
        outbox: &Over<'_>,
        messages: &[(&str, &str)],
        delay: Duration,
    ) {
        let queue = orders();
        let statements = messages
            .iter()
            .map(|(message, about)| {
                let outgoing = queue.outgoing(id(message), &Step).unwrap();
                outbox.statement(queue.name(), about, &outgoing.after(delay))
            })
            .collect();
        sqlite.transaction(statements).await.unwrap();
    }

    fn sent(sender: &FakeSender) -> Vec<String> {
        let sent = sender.sent();
        sent.iter().map(|(_, one)| one.id().to_string()).collect()
    }

    #[tokio::test]
    async fn the_messages_about_one_thing_are_sent_in_order_and_once() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let clock = StoppedClock::default();
        let outbox = laid(&sqlite, &clock).await;
        assert_eq!(outbox.lay_out().await.unwrap(), 0);
        let messages = [("a1", "a"), ("a2", "a"), ("b1", "b"), ("a3", "a")];
        write(&sqlite, &outbox, &messages, Duration::ZERO).await;
        write(&sqlite, &outbox, &[("a2", "a")], Duration::ZERO).await;
        let sender = FakeSender::default();
        let first = outbox.relay(&sender).await.unwrap();
        assert_eq!((first.sent, first.more), (2, true));
        assert_eq!(sent(&sender), ["a1", "b1"]);
        let rest = outbox.run(&sender, 10).await.unwrap();
        assert_eq!((rest.sent, rest.more), (2, false));
        assert_eq!(sent(&sender), ["a1", "b1", "a2", "a3"]);
    }

    #[tokio::test]
    async fn two_relays_at_once_send_each_message_once_and_in_order() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let clock = StoppedClock::default();
        let (one, other) = (
            laid(&sqlite, &clock).await.batch(2),
            laid(&sqlite, &clock).await.batch(2),
        );
        let ids: Vec<(String, String)> = (0..24)
            .map(|n| (format!("{}-{:02}", n % 3, n), (n % 3).to_string()))
            .collect();
        let messages: Vec<(&str, &str)> = ids
            .iter()
            .map(|(id, about)| (id.as_str(), about.as_str()))
            .collect();
        write(&sqlite, &one, &messages, Duration::ZERO).await;
        let sender = FakeSender::default();
        let (first, second) = tokio::join!(one.run(&sender, 50), other.run(&sender, 50));
        // One may find every head claimed and stop while the other goes on.
        let left = one.run(&sender, 50).await.unwrap();
        let count = first.unwrap().sent + second.unwrap().sent + left.sent;
        assert_eq!(count, 24);
        let sent = sent(&sender);
        assert_eq!(sent.len(), 24);
        for about in ["0-", "1-", "2-"] {
            let of: Vec<&String> = sent.iter().filter(|id| id.starts_with(about)).collect();
            assert_eq!(of.len(), 8);
            assert!(of.is_sorted(), "{of:?}");
        }
    }

    #[tokio::test]
    async fn a_queue_that_is_away_holds_up_what_is_about_the_thing_until_it_is_back() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let clock = StoppedClock::default();
        let outbox = laid(&sqlite, &clock).await;
        write(
            &sqlite,
            &outbox,
            &[("a1", "a"), ("a2", "a")],
            Duration::ZERO,
        )
        .await;
        let sender = FakeSender::default();
        sender.fail_next(SenderError::unavailable("no answer"));
        let away = outbox.run(&sender, 10).await.unwrap();
        assert_eq!(
            away,
            Relayed {
                again: 1,
                ..Relayed::default()
            }
        );
        clock.advance(Duration::from_millis(4_999));
        assert_eq!(outbox.run(&sender, 10).await.unwrap(), Relayed::default());
        clock.advance(Duration::from_millis(1));
        assert_eq!(outbox.run(&sender, 10).await.unwrap().sent, 2);
        assert_eq!(sent(&sender), ["a1", "a2"]);
    }

    #[tokio::test]
    async fn a_message_refused_is_set_aside_and_what_follows_is_sent() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let clock = StoppedClock::default();
        let outbox = laid(&sqlite, &clock).await;
        write(
            &sqlite,
            &outbox,
            &[("a1", "a"), ("a2", "a")],
            Duration::ZERO,
        )
        .await;
        let sender = FakeSender::default();
        sender.fail_next(SenderError::refused("too large"));
        assert_eq!(outbox.relay(&sender).await.unwrap().aside, 1);
        assert_eq!(outbox.run(&sender, 10).await.unwrap().sent, 1);
        assert_eq!(sent(&sender), ["a2"]);
        let queue = orders();
        let letters = outbox.aside(queue.name(), 10).await.unwrap();
        let ids: Vec<&str> = letters.iter().map(|one| one.id().as_str()).collect();
        assert_eq!(ids, ["a1"]);
        assert_eq!(letters[0].aside().reason(), "too large");
        assert!(outbox.revive(queue.name(), &id("a1")).await.unwrap());
        assert_eq!(outbox.run(&sender, 10).await.unwrap().sent, 1);
        assert_eq!(sent(&sender), ["a2", "a1"]);
        assert!(!outbox.discard(queue.name(), &id("a1")).await.unwrap());
        assert_eq!(
            outbox.aside(queue.name(), 10).await.unwrap(),
            Vec::<DeadLetter>::new()
        );
    }

    #[tokio::test]
    async fn a_message_held_back_is_due_after_its_delay() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let clock = StoppedClock::default();
        let outbox = laid(&sqlite, &clock).await;
        write(&sqlite, &outbox, &[("a1", "a")], Duration::from_hours(48)).await;
        write(&sqlite, &outbox, &[("a2", "a")], Duration::ZERO).await;
        let sender = FakeSender::default();
        assert_eq!(outbox.run(&sender, 10).await.unwrap().sent, 0);
        clock.advance(Duration::from_hours(48));
        assert_eq!(outbox.run(&sender, 10).await.unwrap().sent, 2);
        assert_eq!(sender.sent()[0].1.delay(), Duration::ZERO);
    }

    #[tokio::test]
    async fn a_message_whose_relay_stopped_is_sent_again_under_its_id() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let clock = StoppedClock::default();
        let outbox = laid(&sqlite, &clock).await;
        write(&sqlite, &outbox, &[("a1", "a")], Duration::ZERO).await;
        // The relay stops once its queue took the message, before it is let
        // go of: its database fails as it writes that.
        let stopped = Stopping(&sqlite, std::sync::atomic::AtomicBool::new(false));
        let relay = Outbox::new(&stopped, clock.clone(), Duration::from_secs(10)).unwrap();
        let sender = FakeSender::default();
        relay.relay(&sender).await.unwrap_err();
        assert_eq!(outbox.run(&sender, 10).await.unwrap().sent, 0);
        clock.advance(Duration::from_secs(10));
        assert_eq!(outbox.run(&sender, 10).await.unwrap().sent, 1);
        assert_eq!(sent(&sender), ["a1", "a1"]);
    }

    #[tokio::test]
    async fn a_claim_taken_over_by_a_program_that_numbers_none_is_lost() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let clock = StoppedClock::default();
        let outbox = laid(&sqlite, &clock).await;
        write(&sqlite, &outbox, &[("a1", "a")], Duration::ZERO).await;
        let sender = TakenOver(&sqlite);
        let relayed = outbox.relay(&sender).await.unwrap();
        assert_eq!((relayed.sent, relayed.lost), (0, 1));
        // The message is the other program's, and here until that one is done.
        clock.advance(Duration::from_secs(10));
        let sender = FakeSender::default();
        assert_eq!(outbox.run(&sender, 10).await.unwrap().sent, 1);
        assert_eq!(sent(&sender), ["a1"]);
    }

    /// A queue that takes a message so slowly that a program which numbers
    /// no claims claims it meanwhile.
    struct TakenOver<'a>(&'a SqliteSql);

    impl Sender for TakenOver<'_> {
        async fn send(&self, _: &QueueName, _: Vec<Outgoing>) -> Result<(), SenderError> {
            let claimed = "UPDATE lunarlight_outbox SET attempts = attempts + 1";
            let claimed = Statement::change(claimed, Vec::new());
            self.0.transaction(vec![claimed]).await.unwrap();
            Ok(())
        }
    }

    /// A database that takes one transaction and fails every one after.
    struct Stopping<'a>(&'a SqliteSql, std::sync::atomic::AtomicBool);

    impl lunarlight_store::Sql for Stopping<'_> {
        fn dialect(&self) -> lunarlight_store::Dialect {
            self.0.dialect()
        }

        async fn transaction(
            &self,
            statements: Vec<lunarlight_store::Statement>,
        ) -> Result<Vec<lunarlight_store::Answer>, lunarlight_store::StoreError> {
            if self.1.swap(true, std::sync::atomic::Ordering::SeqCst) {
                return Err(lunarlight_store::StoreError::unavailable("it stopped"));
            }
            self.0.transaction(statements).await
        }
    }
}
