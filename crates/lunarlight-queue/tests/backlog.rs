//! Every queue a program keeps itself, held to one suite: a table over SQLite,
//! a key-value store, one kept in a table, one of Spin's, and the process's
//! memory.

#[cfg(test)]
mod backlog {
    use std::sync::Arc;

    use lunarlight_queue::{KvQueue, SqlQueue};
    use lunarlight_store::SqlKv;
    use lunarlight_store_spin::SpinKv;
    use lunarlight_store_sqlite::SqliteSql;
    use lunarlight_testkit::conformance::{Timed, TimedBacklog, queue_conformance};
    use lunarlight_testkit::{FakeBucket, FakeKv, FakeRandom, StoppedClock};

    /// What every queue of the suite is made with.
    const HELD_FOR: std::time::Duration = <Timed<Memory> as TimedBacklog>::HELD_FOR;
    const BATCH: u32 = <Timed<Memory> as TimedBacklog>::BATCH;

    type Memory = lunarlight_queue::MemoryQueue<StoppedClock>;

    #[tokio::test]
    async fn a_queue_in_a_table_keeps_every_promise() {
        let clock = StoppedClock::default();
        let sql = SqliteSql::in_memory().unwrap();
        let queue = SqlQueue::new(sql, clock.clone(), HELD_FOR).unwrap();
        queue.lay_out().await.unwrap();
        let timed = Timed::new(queue.batch(BATCH), &clock);
        queue_conformance().run(&timed).await.unwrap();
    }

    #[tokio::test]
    async fn a_queue_in_a_key_value_store_keeps_every_promise() {
        let clock = StoppedClock::default();
        let queue = KvQueue::new(FakeKv::default(), clock.clone(), HELD_FOR).unwrap();
        let timed = Timed::new(queue.batch(BATCH), &clock);
        queue_conformance().run(&timed).await.unwrap();
    }

    #[tokio::test]
    async fn a_queue_in_a_store_kept_in_a_table_keeps_every_promise() {
        let clock = StoppedClock::default();
        let kv = SqlKv::new(Arc::new(SqliteSql::in_memory().unwrap()), "queues");
        kv.lay_out().await.unwrap();
        let queue = KvQueue::new(kv, clock.clone(), HELD_FOR).unwrap();
        let timed = Timed::new(queue.batch(BATCH), &clock);
        queue_conformance().run(&timed).await.unwrap();
    }

    #[tokio::test]
    async fn a_queue_in_a_store_of_spin_s_keeps_every_promise() {
        let clock = StoppedClock::default();
        let kv = SpinKv::new(FakeBucket::default(), FakeRandom::seeded(7));
        let queue = KvQueue::new(kv, clock.clone(), HELD_FOR).unwrap();
        let timed = Timed::new(queue.batch(BATCH), &clock);
        queue_conformance().run(&timed).await.unwrap();
    }

    #[tokio::test]
    async fn a_queue_in_memory_keeps_every_promise_but_to_last() {
        let clock = StoppedClock::default();
        let queue = KvQueue::in_memory(clock.clone(), HELD_FOR).unwrap();
        let timed = Timed::new(queue.batch(BATCH), &clock);
        queue_conformance().run(&timed).await.unwrap();
    }
}
