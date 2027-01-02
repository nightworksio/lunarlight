//! A queue kept in a table, over SQLite: what the statements say is what a
//! real database keeps. Two consumers race for one table, a message fails
//! every try and is set aside, a claim runs out and is taken over, and a
//! message sent twice is one.

#[cfg(test)]
mod table {
    use std::collections::BTreeMap;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use lunarlight_backoff::Backoff;
    use lunarlight_json::{New, Node, Step};
    use lunarlight_queue::{
        AsideKind, Consumer, DeadLetter, Delivery, Envelope, Message, MessageId, Polled, Queue,
        QueueName, Queues, Received, Receivers, STANDARD_TRIES, Sender, SqlQueue, Tries, Unfit,
        Verdict, WorkError,
    };
    use lunarlight_rand::Undrawn;
    use lunarlight_store::{Sql as _, Statement, Value};
    use lunarlight_store_sqlite::SqliteSql;
    use lunarlight_testkit::StoppedClock;

    /// A job of a number, written as an array of it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    struct Job {
        n: u64,
    }

    impl Message for Job {
        fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
            write(&New::Array(vec![New::from(self.n)]))
        }

        fn read(node: Node<'_>) -> Result<Self, Unfit> {
            let n = node.get(Step::Index(0)).and_then(|n| n.raw().parse().ok());
            n.map(|n| Self { n })
                .ok_or_else(|| Unfit::new("it is no job"))
        }
    }

    /// A message that is no job: an empty object.
    struct Empty;

    impl Message for Empty {
        fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
            write(&New::Object(vec![]))
        }

        fn read(_: Node<'_>) -> Result<Self, Unfit> {
            Ok(Self)
        }
    }

    /// How many times each message was handed to a handler, by its id.
    type Log = Arc<Mutex<BTreeMap<String, u32>>>;

    fn jobs() -> QueueName {
        QueueName::new("jobs").unwrap()
    }

    /// What each job says of itself as an event.
    fn job() -> Envelope {
        Envelope::new("/jobs", "example.job.asked").unwrap()
    }

    /// The event the job `n` is sent as under `id`.
    fn sent(id: &str, n: u64) -> String {
        format!(
            r#"{{"specversion":"1.0","id":"{id}","source":"/jobs","type":"example.job.asked","data":[{n}]}}"#
        )
    }

    fn id(text: &str) -> MessageId {
        MessageId::new(text).unwrap()
    }

    /// Tries `attempts` times, a second apart at first, with no draw.
    fn steady(attempts: u32) -> Tries {
        Tries {
            attempts,
            backoff: Backoff::new(Duration::from_secs(1), Duration::from_mins(1)),
            ..STANDARD_TRIES
        }
    }

    /// The queue `jobs`, held to `tries`, whose handler logs each job it is
    /// handed in `log` and answers what `answer` says of it.
    /// What the handler answers of a job.
    type Answer = fn(&Job) -> Result<(), WorkError>;

    fn consuming(log: &Log, tries: Tries, answer: Answer) -> Queues {
        let log = Arc::clone(log);
        let handler = move |received: Received<Job>| {
            let mut handled = log.lock().unwrap();
            *handled.entry(received.id().to_string()).or_default() += 1;
            let answered = answer(received.message());
            async move { answered }
        };
        let queue = Queue::new(jobs(), job()).tries(tries);
        Queues::new()
            .with(Consumer::new(queue, handler, Undrawn))
            .unwrap()
    }

    /// Handles every job.
    const DONE: Answer = |_| Ok(());

    fn down(_: &Job) -> Result<(), WorkError> {
        Err(WorkError::again("the mail server did not answer"))
    }

    /// The queue in `sqlite`, by `clock`, each message claimed for ten
    /// seconds.
    fn table<'a>(
        sqlite: &'a SqliteSql,
        clock: &StoppedClock,
    ) -> SqlQueue<&'a SqliteSql, StoppedClock> {
        SqlQueue::new(sqlite, clock.clone(), Duration::from_secs(10)).unwrap()
    }

    /// Sends a job of each number under its id.
    async fn send(sender: &impl Sender, jobs: &[(&str, u64)]) {
        let queue = Queue::new(self::jobs(), job());
        let outgoing = jobs
            .iter()
            .map(|(text, n)| queue.outgoing(id(text), &Job { n: *n }).unwrap())
            .collect();
        sender.send(queue.name(), outgoing).await.unwrap();
    }

    fn handled(log: &Log) -> BTreeMap<String, u32> {
        log.lock().unwrap().clone()
    }

    fn polled(done: u32, again: u32, aside: u32) -> Polled {
        Polled {
            done,
            again,
            aside,
            ..Polled::default()
        }
    }

    #[tokio::test]
    async fn the_table_is_laid_out_once() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let queue = table(&sqlite, &StoppedClock::default());
        assert_eq!(queue.lay_out().await.unwrap(), 2);
        assert_eq!(queue.lay_out().await.unwrap(), 0);
    }

    #[tokio::test]
    async fn a_message_sent_twice_is_handled_once_and_its_id_is_kept() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let queue = table(&sqlite, &StoppedClock::default());
        queue.lay_out().await.unwrap();
        let log = Log::default();
        let queues = consuming(&log, steady(3), DONE);
        send(&queue, &[("a", 1), ("b", 2)]).await;
        send(&queue, &[("a", 1)]).await;
        assert_eq!(queue.poll(&queues).await.unwrap(), polled(2, 0, 0));
        send(&queue, &[("a", 7)]).await;
        assert_eq!(queue.poll(&queues).await.unwrap(), Polled::default());
        let once = BTreeMap::from([("a".to_owned(), 1), ("b".to_owned(), 1)]);
        assert_eq!(handled(&log), once);
    }

    #[tokio::test]
    async fn a_row_no_queue_wrote_holds_up_no_message_and_is_set_aside() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let queue = table(&sqlite, &StoppedClock::default());
        queue.lay_out().await.unwrap();
        // One of no message's id, and one whose count of tries is none.
        let odd = ["X'FF', '{}', 'waiting', 0", "'odd', '{}', 'waiting', -5"];
        let odd = odd.map(|row| {
            let text = format!(
                "INSERT INTO lunarlight_queue (queue, id, body, state, attempts, sent_at, visible_at) VALUES ('jobs', {row}, 0, 0)"
            );
            Statement::change(text, Vec::new())
        });
        sqlite.transaction(odd.to_vec()).await.unwrap();
        send(&queue, &[("a", 1)]).await;
        let log = Log::default();
        let queues = consuming(&log, steady(3), DONE);
        assert_eq!(queue.poll(&queues).await.unwrap(), polled(1, 0, 0));
        // Neither is claimed again, and the one with an id is told of.
        assert_eq!(queue.claim(&jobs()).await.unwrap(), []);
        let letters = queue.aside(&jobs(), 10).await.unwrap();
        let told = letters
            .iter()
            .map(|one| (one.id().as_str(), one.aside().kind()));
        let told: Vec<_> = told.collect();
        assert_eq!(told, [("odd", AsideKind::Unreadable)]);
        assert!(queue.discard(&jobs(), &id("odd")).await.unwrap());
        let held = "SELECT COUNT(*) FROM lunarlight_queue WHERE state = 'aside'";
        let held = sqlite
            .transaction(vec![Statement::query(held, Vec::new())])
            .await;
        assert_eq!(held.unwrap()[0].rows, [[Value::Integer(1)]]);
    }

    #[tokio::test]
    async fn a_count_as_large_as_a_database_holds_fails_no_claim() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let queue = table(&sqlite, &StoppedClock::default());
        queue.lay_out().await.unwrap();
        // One of more tries than are counted, and one of as many claims.
        let odd = [("tries", i64::MAX, 0), ("claims", 0, i64::MAX)];
        let odd = odd.map(|(one, attempts, claims)| {
            let text = format!(
                "INSERT INTO lunarlight_queue (queue, id, body, state, attempts, sent_at, visible_at, claims) VALUES ('jobs', '{one}', '{{}}', 'waiting', {attempts}, 0, 0, {claims})"
            );
            Statement::change(text, Vec::new())
        });
        sqlite.transaction(odd.to_vec()).await.unwrap();
        let claimed = queue.claim(&jobs()).await.unwrap();
        let ids: Vec<&str> = claimed.iter().map(|one| one.id().as_str()).collect();
        assert_eq!(ids, ["claims"]);
        let letters = queue.aside(&jobs(), 10).await.unwrap();
        assert_eq!(letters[0].id().as_str(), "tries");
        assert_eq!(letters[0].aside().kind(), AsideKind::Unreadable);
    }

    #[tokio::test]
    async fn two_consumers_racing_never_take_one_message() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let clock = StoppedClock::default();
        let (first, second) = (
            table(&sqlite, &clock).batch(4),
            table(&sqlite, &clock).batch(4),
        );
        first.lay_out().await.unwrap();
        let ids: Vec<String> = (0..30).map(|n| format!("j-{n:02}")).collect();
        let sent: Vec<(&str, u64)> = ids.iter().map(|id| (id.as_str(), 1)).collect();
        send(&first, &sent).await;
        let (one, other) = (Log::default(), Log::default());
        let (ones, others) = (
            consuming(&one, steady(3), DONE),
            consuming(&other, steady(3), DONE),
        );
        loop {
            let (a, b) = tokio::join!(first.poll(&ones), second.poll(&others));
            let (a, b) = (a.unwrap(), b.unwrap());
            assert_eq!((a.lost, b.lost), (0, 0));
            if a.done == 0 && b.done == 0 {
                break;
            }
        }
        let (one, other) = (handled(&one), handled(&other));
        assert!(
            one.keys().all(|id| !other.contains_key(id)),
            "{one:?} {other:?}"
        );
        assert!(one.values().chain(other.values()).all(|times| *times == 1));
        let mut all: Vec<_> = one.into_keys().chain(other.into_keys()).collect();
        all.sort();
        assert_eq!(all, ids);
    }

    #[tokio::test]
    async fn two_claims_at_once_take_two_batches_apart() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let clock = StoppedClock::default();
        let (first, second) = (
            table(&sqlite, &clock).batch(6),
            table(&sqlite, &clock).batch(6),
        );
        first.lay_out().await.unwrap();
        let ids: Vec<String> = (0..10).map(|n| format!("c-{n}")).collect();
        let sent: Vec<(&str, u64)> = ids.iter().map(|id| (id.as_str(), 1)).collect();
        send(&first, &sent).await;
        let queue = jobs();
        let (a, b) = tokio::join!(first.claim(&queue), second.claim(&queue));
        let (a, b) = (a.unwrap(), b.unwrap());
        let mut lengths = [a.len(), b.len()];
        lengths.sort_unstable();
        assert_eq!(lengths, [4, 6]);
        let mut all: Vec<_> = a.iter().chain(&b).map(|one| one.id().to_string()).collect();
        all.sort();
        assert_eq!(all, ids);
        assert!(a.iter().chain(&b).all(|one| one.attempt() == 1));
    }

    #[tokio::test]
    async fn a_message_that_fails_every_try_is_set_aside_after_its_last() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let clock = StoppedClock::default();
        let queue = table(&sqlite, &clock);
        queue.lay_out().await.unwrap();
        let log = Log::default();
        let queues = consuming(&log, steady(3), down);
        send(&queue, &[("m-1", 1)]).await;
        assert_eq!(queue.poll(&queues).await.unwrap(), polled(0, 1, 0));
        // It waits a second before its second try, and two before its third.
        assert_eq!(queue.poll(&queues).await.unwrap(), Polled::default());
        clock.advance(Duration::from_millis(999));
        assert_eq!(queue.poll(&queues).await.unwrap(), Polled::default());
        clock.advance(Duration::from_millis(1));
        assert_eq!(queue.poll(&queues).await.unwrap(), polled(0, 1, 0));
        clock.advance(Duration::from_secs(2));
        assert_eq!(queue.poll(&queues).await.unwrap(), polled(0, 0, 1));
        clock.advance(Duration::from_hours(1));
        assert_eq!(queue.poll(&queues).await.unwrap(), Polled::default());
        assert_eq!(handled(&log), BTreeMap::from([("m-1".to_owned(), 3)]));

        let letters = queue.aside(&jobs(), 10).await.unwrap();
        let [letter] = letters.as_slice() else {
            panic!("not one letter: {letters:?}");
        };
        assert_eq!(letter.id(), &id("m-1"));
        assert_eq!(letter.body(), Some(sent("m-1", 1).as_str()));
        assert_eq!(letter.attempts(), 3);
        assert_eq!(letter.aside().kind(), AsideKind::Spent);
        assert_eq!(
            letter.aside().reason(),
            "its last try, 3 of 3, failed: the mail server did not answer"
        );

        // Taken up again, it is tried from its first try.
        assert!(queue.revive(&jobs(), &id("m-1")).await.unwrap());
        assert!(!queue.revive(&jobs(), &id("m-1")).await.unwrap());
        assert_eq!(
            queue.aside(&jobs(), 10).await.unwrap(),
            Vec::<DeadLetter>::new()
        );
        assert_eq!(queue.poll(&queues).await.unwrap(), polled(0, 1, 0));
        assert_eq!(handled(&log), BTreeMap::from([("m-1".to_owned(), 4)]));
    }

    #[tokio::test]
    async fn messages_set_aside_are_read_a_few_at_a_time_and_let_go_of() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let queue = table(&sqlite, &StoppedClock::default());
        queue.lay_out().await.unwrap();
        let queues = consuming(&Log::default(), STANDARD_TRIES.once(), down);
        send(&queue, &[("a", 1), ("b", 2), ("c", 3)]).await;
        assert_eq!(queue.poll(&queues).await.unwrap(), polled(0, 0, 3));
        let ids = |letters: Vec<DeadLetter>| -> Vec<String> {
            letters.iter().map(|one| one.id().to_string()).collect()
        };
        assert_eq!(ids(queue.aside(&jobs(), 2).await.unwrap()), ["a", "b"]);
        assert!(queue.discard(&jobs(), &id("a")).await.unwrap());
        assert!(!queue.discard(&jobs(), &id("a")).await.unwrap());
        assert_eq!(ids(queue.aside(&jobs(), 2).await.unwrap()), ["b", "c"]);
        // Its id is new again, and a message that waits is not let go of.
        send(&queue, &[("a", 1)]).await;
        assert!(!queue.discard(&jobs(), &id("a")).await.unwrap());
        assert_eq!(queue.poll(&queues).await.unwrap(), polled(0, 0, 1));
    }

    #[tokio::test]
    async fn a_message_is_sent_with_its_data_or_not_at_all() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let queue = table(&sqlite, &StoppedClock::default());
        queue.lay_out().await.unwrap();
        let made = "CREATE TABLE orders (id INTEGER PRIMARY KEY)";
        let made = Statement::change(made, Vec::new());
        sqlite.transaction(vec![made]).await.unwrap();
        let place = |order: i64, message: &str| {
            let outgoing = Queue::new(jobs(), job()).outgoing(id(message), &Job { n: 1 });
            let insert = "INSERT INTO orders (id) VALUES (?1)";
            vec![
                queue.statement(&jobs(), &outgoing.unwrap()),
                Statement::change(insert, vec![Value::Integer(order)]),
            ]
        };
        sqlite.transaction(place(1, "a")).await.unwrap();
        // The order is there already, so neither it nor its message is kept.
        sqlite.transaction(place(1, "b")).await.unwrap_err();
        let claimed = queue.claim(&jobs()).await.unwrap();
        let [message] = claimed.try_into().unwrap();
        assert_eq!((message.id(), message.attempt()), (&id("a"), 1));
        assert_eq!(message.body(), sent("a", 1));
    }

    #[tokio::test]
    async fn a_claim_that_ran_out_is_taken_over_and_its_first_consumer_writes_nothing() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let clock = StoppedClock::default();
        let (first, second) = (table(&sqlite, &clock), table(&sqlite, &clock));
        first.lay_out().await.unwrap();
        send(&first, &[("t-1", 1)]).await;
        let [stopped] = first.claim(&jobs()).await.unwrap().try_into().unwrap();
        assert_eq!(stopped.attempt(), 1);
        assert_eq!(second.claim(&jobs()).await.unwrap(), Vec::<Delivery>::new());
        clock.advance(Duration::from_secs(10));
        let [taken] = second.claim(&jobs()).await.unwrap().try_into().unwrap();
        assert_eq!(taken.attempt(), 2);
        assert_eq!(taken.body(), sent("t-1", 1));
        assert!(
            !first
                .settle(&jobs(), &stopped, &Verdict::Done)
                .await
                .unwrap()
        );
        assert!(
            second
                .settle(&jobs(), &taken, &Verdict::Done)
                .await
                .unwrap()
        );
        clock.advance(Duration::from_hours(1));
        assert_eq!(first.claim(&jobs()).await.unwrap(), Vec::<Delivery>::new());
    }

    /// Sends the job `s-1` and claims it, for a consumer that stops.
    async fn stopped(queue: &SqlQueue<&SqliteSql, StoppedClock>, clock: &StoppedClock) -> Delivery {
        send(queue, &[("s-1", 1)]).await;
        let [stopped] = queue.claim(&jobs()).await.unwrap().try_into().unwrap();
        clock.advance(Duration::from_secs(10));
        stopped
    }

    /// Claims the job `s-1`, on its first try, and says that the claim of
    /// `stopped` holds no more and the new one does.
    async fn taken_over(queue: &SqlQueue<&SqliteSql, StoppedClock>, stopped: &Delivery) {
        let [taken] = queue.claim(&jobs()).await.unwrap().try_into().unwrap();
        assert_eq!((stopped.attempt(), taken.attempt()), (1, 1));
        let late = queue.settle(&jobs(), stopped, &Verdict::Done).await;
        assert!(!late.unwrap(), "the first consumer writes nothing");
        let done = queue.settle(&jobs(), &taken, &Verdict::Done).await;
        assert!(done.unwrap());
    }

    #[tokio::test]
    async fn a_claim_of_before_a_message_was_taken_up_again_holds_no_more() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let clock = StoppedClock::default();
        let queue = table(&sqlite, &clock);
        queue.lay_out().await.unwrap();
        let queues = consuming(&Log::default(), STANDARD_TRIES.once(), DONE);
        let first = stopped(&queue, &clock).await;
        assert_eq!(queue.poll(&queues).await.unwrap(), polled(0, 0, 1));
        assert!(queue.revive(&jobs(), &id("s-1")).await.unwrap());
        taken_over(&queue, &first).await;
    }

    #[tokio::test]
    async fn a_claim_of_before_a_message_was_sent_again_holds_no_more() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let clock = StoppedClock::default();
        let queue = table(&sqlite, &clock);
        queue.lay_out().await.unwrap();
        let queues = consuming(&Log::default(), STANDARD_TRIES.once(), DONE);
        let first = stopped(&queue, &clock).await;
        assert_eq!(queue.poll(&queues).await.unwrap(), polled(0, 0, 1));
        assert!(queue.discard(&jobs(), &id("s-1")).await.unwrap());
        send(&queue, &[("s-1", 1)]).await;
        taken_over(&queue, &first).await;
    }

    #[tokio::test]
    async fn a_message_stored_before_claims_were_numbered_is_claimed_and_settled() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let queue = table(&sqlite, &StoppedClock::default());
        queue.lay_out().await.unwrap();
        let written = "INSERT INTO lunarlight_queue (queue, id, body, state, attempts, sent_at, visible_at) VALUES ('jobs', 'old', '{}', 'waiting', 2, 0, 0)";
        let written = Statement::change(written, Vec::new());
        sqlite.transaction(vec![written]).await.unwrap();
        let [old] = queue.claim(&jobs()).await.unwrap().try_into().unwrap();
        assert_eq!(old.attempt(), 3);
        let settled = queue.settle(&jobs(), &old, &Verdict::Done).await;
        assert!(settled.unwrap());
    }

    #[tokio::test]
    async fn a_claim_taken_over_by_a_program_that_numbers_none_holds_no_more() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let clock = StoppedClock::default();
        let queue = table(&sqlite, &clock);
        queue.lay_out().await.unwrap();
        let first = stopped(&queue, &clock).await;
        let claimed = "UPDATE lunarlight_queue SET attempts = attempts + 1, visible_at = 99999";
        let claimed = Statement::change(claimed, Vec::new());
        sqlite.transaction(vec![claimed]).await.unwrap();
        let late = queue.settle(&jobs(), &first, &Verdict::Done).await;
        assert!(!late.unwrap());
    }

    #[tokio::test]
    async fn a_message_whose_last_try_stopped_is_set_aside_unhandled() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let clock = StoppedClock::default();
        let queue = table(&sqlite, &clock);
        queue.lay_out().await.unwrap();
        let log = Log::default();
        let queues = consuming(&log, STANDARD_TRIES.once(), DONE);
        send(&queue, &[("s-1", 1)]).await;
        let stopped: Vec<Delivery> = queue.claim(&jobs()).await.unwrap();
        assert_eq!(stopped.len(), 1);
        clock.advance(Duration::from_secs(10));
        assert_eq!(queue.poll(&queues).await.unwrap(), polled(0, 0, 1));
        assert_eq!(handled(&log), BTreeMap::new());
        let letters = queue.aside(&jobs(), 10).await.unwrap();
        assert_eq!(letters.len(), 1);
        assert_eq!(letters[0].attempts(), 2);
        assert_eq!(letters[0].aside().kind(), AsideKind::Lapsed);
        assert_eq!(
            letters[0].aside().reason(),
            "its last try, 1 of 1, stopped without an answer"
        );
    }

    #[tokio::test]
    async fn messages_are_claimed_once_due_in_the_order_they_were_sent() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let clock = StoppedClock::default();
        let queue = table(&sqlite, &clock);
        queue.lay_out().await.unwrap();
        let later = Queue::new(jobs(), job())
            .outgoing(id("a"), &Job { n: 1 })
            .unwrap();
        let delayed = vec![later.after(Duration::from_secs(5))];
        queue.send(&jobs(), delayed).await.unwrap();
        clock.advance(Duration::from_secs(1));
        send(&queue, &[("b", 2)]).await;
        clock.advance(Duration::from_secs(1));
        send(&queue, &[("d", 4), ("c", 3)]).await;
        let ids = |claimed: Vec<Delivery>| -> Vec<String> {
            claimed.iter().map(|one| one.id().to_string()).collect()
        };
        assert_eq!(ids(queue.claim(&jobs()).await.unwrap()), ["b", "c", "d"]);
        clock.advance(Duration::from_secs(3));
        assert_eq!(ids(queue.claim(&jobs()).await.unwrap()), ["a"]);
    }

    #[tokio::test]
    async fn a_full_batch_says_more_may_be_due() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let queue = table(&sqlite, &StoppedClock::default()).batch(2);
        queue.lay_out().await.unwrap();
        let log = Log::default();
        let queues = consuming(&log, steady(3), DONE);
        send(&queue, &[("a", 1), ("b", 2), ("c", 3)]).await;
        let full = queue.poll(&queues).await.unwrap();
        assert_eq!(
            full,
            Polled {
                more: true,
                ..polled(2, 0, 0)
            }
        );
        assert_eq!(queue.poll(&queues).await.unwrap(), polled(1, 0, 0));
    }

    #[tokio::test]
    async fn what_is_no_message_of_its_queue_is_set_aside_unhandled() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let queue = table(&sqlite, &StoppedClock::default());
        queue.lay_out().await.unwrap();
        let log = Log::default();
        let queues = consuming(&log, steady(3), DONE);
        let empty = Queue::new(jobs(), job())
            .outgoing(id("e-1"), &Empty)
            .unwrap();
        queue.send(&jobs(), vec![empty]).await.unwrap();
        assert_eq!(queue.poll(&queues).await.unwrap(), polled(0, 0, 1));
        assert_eq!(handled(&log), BTreeMap::new());
        let letters = queue.aside(&jobs(), 10).await.unwrap();
        assert_eq!(letters[0].aside().kind(), AsideKind::Unreadable);
        let body = letters[0].body().unwrap();
        assert!(body.ends_with(r#""data":{}}"#), "{body}");
    }

    #[tokio::test]
    async fn a_message_done_long_ago_is_let_go_of_and_its_id_is_new_again() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let clock = StoppedClock::default();
        let queue = table(&sqlite, &clock);
        queue.lay_out().await.unwrap();
        let log = Log::default();
        let queues = consuming(&log, steady(3), DONE);
        send(&queue, &[("f-1", 1)]).await;
        queue.poll(&queues).await.unwrap();
        clock.advance(Duration::from_secs(100));
        assert_eq!(
            queue
                .forget(&jobs(), Duration::from_secs(100))
                .await
                .unwrap(),
            0
        );
        assert_eq!(
            queue
                .forget(&jobs(), Duration::from_secs(99))
                .await
                .unwrap(),
            1
        );
        send(&queue, &[("f-1", 1)]).await;
        assert_eq!(queue.poll(&queues).await.unwrap(), polled(1, 0, 0));
        assert_eq!(handled(&log), BTreeMap::from([("f-1".to_owned(), 2)]));
    }

    #[tokio::test]
    async fn a_receiver_that_fails_is_tried_again_alone() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let clock = StoppedClock::default();
        let queue = table(&sqlite, &clock);
        queue.lay_out().await.unwrap();
        let (does, fails) = (Log::default(), Log::default());
        let logged = |log: &Log, answer: Answer| {
            let log = Arc::clone(log);
            move |received: Received<Job>| {
                let id = received.id().to_string();
                *log.lock().unwrap().entry(id).or_default() += 1;
                std::future::ready(answer(received.message()))
            }
        };
        let name = |text: &str| QueueName::new(text).unwrap();
        let receivers = Receivers::new(job())
            .with(name("mailing"), steady(3), logged(&does, DONE), Undrawn)
            .unwrap()
            .with(name("counting"), steady(3), logged(&fails, down), Undrawn)
            .unwrap();
        let topic = receivers.topic();
        let event = topic.outgoing(id("e-1"), &Job { n: 1 }).unwrap();
        sqlite
            .transaction(topic.sent(&queue, &event))
            .await
            .unwrap();
        // Sent again under its id, it is no second event.
        topic.send(&queue, &event).await.unwrap();
        let queues = receivers.into_queues();
        assert_eq!(queue.poll(&queues).await.unwrap(), polled(1, 1, 0));
        clock.advance(Duration::from_secs(1));
        assert_eq!(queue.poll(&queues).await.unwrap(), polled(0, 1, 0));
        clock.advance(Duration::from_secs(2));
        assert_eq!(queue.poll(&queues).await.unwrap(), polled(0, 0, 1));
        assert_eq!(handled(&does), BTreeMap::from([("e-1".to_owned(), 1)]));
        assert_eq!(handled(&fails), BTreeMap::from([("e-1".to_owned(), 3)]));
        let counting = queue.aside(&name("counting"), 9).await.unwrap();
        assert_eq!(counting.len(), 1);
    }

    #[tokio::test]
    async fn other_queues_in_the_table_are_left_alone() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let queue = table(&sqlite, &StoppedClock::default());
        queue.lay_out().await.unwrap();
        let other = QueueName::new("other").unwrap();
        let outgoing = Queue::new(other.clone(), job())
            .outgoing(id("o-1"), &Job { n: 1 })
            .unwrap();
        queue.send(&other, vec![outgoing]).await.unwrap();
        let log = Log::default();
        let queues = consuming(&log, steady(3), DONE);
        assert_eq!(queue.poll(&queues).await.unwrap(), Polled::default());
        assert_eq!(queue.claim(&other).await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn a_queue_that_rests_has_nothing_due_until_its_wait_is_over() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let clock = StoppedClock::default();
        let queue = table(&sqlite, &clock);
        queue.lay_out().await.unwrap();
        let named = |name: &str| QueueName::new(name).unwrap();
        for name in ["to-b", "to-a", "too", "jobs"] {
            let message = job().outgoing(id("one"), &Job { n: 1 }).unwrap();
            queue.send(&named(name), vec![message]).await.unwrap();
            clock.advance(Duration::from_secs(1));
        }
        assert_eq!(
            queue.due("to-", 9).await.unwrap(),
            [named("to-b"), named("to-a")],
            "the one due longest is first, and no other name begins so"
        );
        assert_eq!(queue.due("to-", 1).await.unwrap(), [named("to-b")]);
        assert_eq!(
            queue.rest(&named("to-b"), Duration::from_secs(5)).await,
            Ok(1)
        );
        assert_eq!(queue.due("to-", 9).await.unwrap(), [named("to-a")]);
        assert_eq!(
            queue.rest(&named("to-b"), Duration::from_secs(2)).await,
            Ok(0),
            "a shorter rest cuts none short"
        );
        clock.advance(Duration::from_secs(5));
        assert_eq!(
            queue.due("to-", 9).await.unwrap(),
            [named("to-a"), named("to-b")]
        );
        let claimed = queue.claim(&named("to-b")).await.unwrap();
        assert_eq!(claimed[0].attempt(), 1, "a rest counts no try");
    }
}
