//! A cache over the key-value store in memory, on a clock and a timer the
//! test moves: a value is kept for its time and worked out once however many
//! ask, in one process and across two, served stale as RFC 5861 has it, and
//! never refused for the store's sake.

#[cfg(test)]
mod store;

#[cfg(test)]
mod cache {
    use std::cell::Cell;
    use std::future::{Future, Ready, poll_fn};
    use std::pin::{Pin, pin};
    use std::task::Poll;
    use std::time::Duration;

    use jiff::Timestamp;
    use lunarlight_cache::{
        Cache, Everyone, How, Kept, Key, Kind, Lifetimes, Limits, Look, MOST_KEY_BYTES, Refreshed,
        Subject, Swept,
    };
    use lunarlight_lock::MOST_KEYS;
    use lunarlight_port::poll_once;
    use lunarlight_store::{Kv, Lease, PageSize, Record, StoreError, Unfit};
    use lunarlight_testkit::{
        FakeKv, FakeRandom, LaggingKv, StoppedClock, StoppedTimer, answered, sendable,
    };

    use crate::store::{Brief, Trouble, Troubled};

    const SECOND: Duration = Duration::from_secs(1);

    /// Good for 100 seconds and never stale, with nothing spread, so a test
    /// knows when each ends.
    const PLAIN: Lifetimes = Lifetimes::new(Duration::from_secs(100)).spread(0);
    const PAGE: Kind<Everyone, String> = Kind::new("page", PLAIN);
    /// Stale for 10 seconds more while it is worked out again, and for 50
    /// where that fails.
    const LENIENT: Kind<Everyone, String> = Kind::new(
        "lenient",
        PLAIN
            .stale_while_revalidate(Duration::from_secs(10))
            .stale_if_error(Duration::from_secs(50)),
    );

    type Local<'a, K> = Cache<&'a K, &'a StoppedClock, StoppedTimer, FakeRandom>;

    /// One process's cache over `kv`, told apart from another's by `seed`.
    fn process<'a, K: Kv>(kv: &'a K, clock: &'a StoppedClock, seed: u64) -> Local<'a, K> {
        let prefix = vec!["cache".to_owned()];
        let random = FakeRandom::seeded(seed);
        Cache::new(kv, clock, StoppedTimer::new(clock), random, prefix)
    }

    fn done<F: Future>(future: F) -> F::Output {
        answered(future).unwrap()
    }

    /// The store's key of the entry or the lease of the key `name` of
    /// `kind`.
    fn at(part: &str, kind: &str, name: &str) -> Vec<String> {
        ["cache", part, "everyone", kind, name]
            .map(str::to_owned)
            .to_vec()
    }

    /// Writes `value` at `key`, which holds nothing.
    fn put(kv: &FakeKv, key: &[String], value: &[u8]) {
        let kept = done(kv.set_if(key, value.to_vec(), None)).unwrap();
        assert!(kept.is_some());
    }

    /// Work that answers `value`.
    fn says(value: &str) -> Ready<Result<String, &'static str>> {
        std::future::ready(Ok(value.to_owned()))
    }

    /// Work that fails.
    fn fails() -> Ready<Result<String, &'static str>> {
        std::future::ready(Err("down"))
    }

    /// Work a test does not expect to be done.
    fn unasked() -> Ready<Result<String, &'static str>> {
        panic!("a kept value is served")
    }

    /// Done once `open` says so, whenever it is polled.
    async fn until(open: &Cell<bool>) {
        poll_fn(|_| {
            if open.get() {
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        })
        .await;
    }

    /// What `future` answers now, which it did not before.
    fn ready<F: Future>(future: Pin<&mut F>) -> F::Output {
        match poll_once(future) {
            Poll::Ready(answer) => answer,
            Poll::Pending => panic!("it still waits"),
        }
    }

    /// The value of the key "a" of `kind`, kept as `value`.
    fn keep<K: Kv>(cache: &Local<'_, K>, kind: Kind<Everyone, String>, value: &str) -> Key<String> {
        let key = kind.key("a").unwrap();
        let served = done(cache.get(&key, || says(value))).unwrap();
        assert_eq!(served.how, How::Worked(Kept::Kept));
        key
    }

    #[test]
    fn a_value_is_kept_for_its_time_and_worked_out_again_after() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::default());
        let cache = process(&kv, &clock, 1);
        let key = keep(&cache, PAGE, "one");
        clock.advance(Duration::from_millis(99_999));
        let served = done(cache.get(&key, unasked)).unwrap();
        assert_eq!((served.value.as_str(), served.how), ("one", How::Fresh));
        assert_eq!(done(cache.look(&key)), Look::Fresh("one".to_owned()));
        clock.advance(Duration::from_millis(1));
        assert_eq!(done(cache.look(&key)), Look::Miss);
        let served = done(cache.get(&key, || says("two"))).unwrap();
        assert_eq!(served.value, "two");
        assert_eq!(served.how, How::Worked(Kept::Kept));
        assert_eq!(done(cache.look(&key)), Look::Fresh("two".to_owned()));
        let lease = done(kv.get(&at("turn", "page", "a"))).unwrap();
        assert_eq!(lease, None, "the turn is let go of");
    }

    #[test]
    fn a_value_is_fresh_from_when_it_was_worked_out() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::default());
        let cache = process(&kv, &clock, 1);
        let key = PAGE.key("a").unwrap();
        let slow = async || {
            clock.advance(20 * SECOND);
            says("slow").await
        };
        done(cache.get(&key, slow)).unwrap();
        clock.advance(99 * SECOND);
        assert_eq!(done(cache.look(&key)), Look::Fresh("slow".to_owned()));
    }

    #[test]
    fn a_lifetime_is_cut_short_by_a_drawn_share() {
        const SPREAD: Kind<Everyone, String> =
            Kind::new("spread", Lifetimes::new(Duration::from_secs(100)));
        let (kv, clock) = (FakeKv::default(), StoppedClock::default());
        // The name of the process, and then half of what may be drawn.
        let mut drawn = vec![1; 16];
        drawn.extend([0x80, 0]);
        let prefix = vec!["cache".to_owned()];
        let timer = StoppedTimer::new(&clock);
        let cache = Cache::new(&kv, &clock, timer, FakeRandom::of(drawn), prefix);
        let key = keep(&cache, SPREAD, "one");
        clock.advance(Duration::from_millis(94_999));
        assert_eq!(done(cache.look(&key)), Look::Fresh("one".to_owned()));
        clock.advance(Duration::from_millis(1));
        assert_eq!(done(cache.look(&key)), Look::Miss);
    }

    #[test]
    fn of_the_readers_of_one_process_one_works_and_the_others_wait() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::default());
        let cache = process(&kv, &clock, 1);
        let key = PAGE.key("a").unwrap();
        let open = Cell::new(false);
        let mut first = pin!(cache.get(&key, async || {
            until(&open).await;
            says("once").await
        }));
        let mut second = pin!(cache.get(&key, unasked));
        assert!(poll_once(first.as_mut()).is_pending());
        assert!(poll_once(second.as_mut()).is_pending());
        // Another key waits for nobody.
        let other = PAGE.key("b").unwrap();
        assert!(done(cache.get(&other, || says("other"))).is_ok());
        open.set(true);
        let worked = ready(first.as_mut()).unwrap();
        assert_eq!(worked.how, How::Worked(Kept::Kept));
        let waited = ready(second.as_mut()).unwrap();
        assert_eq!((waited.value.as_str(), waited.how), ("once", How::Fresh));
    }

    #[test]
    fn of_two_processes_one_works_and_the_other_looks_again() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::default());
        let (here, there) = (process(&kv, &clock, 1), process(&kv, &clock, 2));
        let key = PAGE.key("a").unwrap();
        let open = Cell::new(false);
        let mut first = pin!(here.get(&key, async || {
            until(&open).await;
            says("once").await
        }));
        let mut second = pin!(there.get(&key, unasked));
        assert!(poll_once(first.as_mut()).is_pending());
        assert!(poll_once(second.as_mut()).is_pending());
        clock.advance(Duration::from_millis(50));
        assert!(poll_once(second.as_mut()).is_pending());
        open.set(true);
        assert!(ready(first.as_mut()).is_ok());
        // It looks again when its pause is over, and not before.
        clock.advance(Duration::from_millis(99));
        assert!(poll_once(second.as_mut()).is_pending());
        clock.advance(Duration::from_millis(1));
        let waited = ready(second.as_mut()).unwrap();
        assert_eq!((waited.value.as_str(), waited.how), ("once", How::Fresh));
    }

    #[test]
    fn a_process_that_stopped_holds_nobody_up_past_a_turn() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::default());
        let lease = Lease::new(&kv, &clock, at("turn", "page", "a"), 1000 * SECOND).unwrap();
        done(lease.take("stopped")).unwrap();
        let cache = process(&kv, &clock, 1).within(Limits::new().turn(2 * SECOND));
        let key = PAGE.key("a").unwrap();
        let timer = StoppedTimer::new(&clock);
        let served = timer.ran(cache.get(&key, || says("own"))).unwrap().unwrap();
        assert_eq!(served.how, How::Worked(Kept::Kept));
        let waits = [50, 100, 200, 400, 800, 450].map(Duration::from_millis);
        assert_eq!(timer.waits(), waits);
    }

    #[test]
    fn a_turn_whose_holder_lapsed_is_taken_over() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::default());
        let lease = Lease::new(&kv, &clock, at("turn", "page", "a"), SECOND).unwrap();
        done(lease.take("stopped")).unwrap();
        let cache = process(&kv, &clock, 1);
        let key = PAGE.key("a").unwrap();
        let timer = StoppedTimer::new(&clock);
        timer.ran(cache.get(&key, || says("own"))).unwrap().unwrap();
        // 50 + 100 + 200 + 400 ms are short of the second, and 800 more past.
        assert_eq!(timer.waits().len(), 5);
        assert_eq!(done(kv.get(&at("turn", "page", "a"))).unwrap(), None);
    }

    #[test]
    fn work_that_is_dropped_keeps_nothing_and_leaves_the_turn_free() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::default());
        let cache = process(&kv, &clock, 1);
        let key = PAGE.key("a").unwrap();
        {
            let mut given_up = pin!(cache.get(&key, std::future::pending::<Result<_, &str>>));
            assert!(poll_once(given_up.as_mut()).is_pending());
        }
        let served = done(cache.get(&key, || says("next"))).unwrap();
        assert_eq!(served.how, How::Worked(Kept::Kept));
    }

    #[test]
    fn a_failure_is_not_kept_and_the_next_in_line_tries() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::default());
        let cache = process(&kv, &clock, 1);
        let key = PAGE.key("a").unwrap();
        assert_eq!(done(cache.get(&key, fails)).unwrap_err(), "down");
        assert_eq!(done(kv.get(&at("turn", "page", "a"))).unwrap(), None);
        assert!(done(cache.get(&key, || says("up"))).is_ok());
        clock.advance(100 * SECOND);
        // It is past its time, and its kind is never served stale.
        assert_eq!(done(cache.get(&key, fails)).unwrap_err(), "down");
    }

    #[test]
    fn a_stale_value_is_served_while_one_reader_works_it_out_again() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::default());
        let (here, there) = (process(&kv, &clock, 1), process(&kv, &clock, 2));
        let key = keep(&here, LENIENT, "old");
        clock.advance(100 * SECOND);
        assert_eq!(done(here.look(&key)), Look::Stale("old".to_owned()));
        let open = Cell::new(false);
        let mut first = pin!(here.get(&key, async || {
            until(&open).await;
            says("new").await
        }));
        assert!(poll_once(first.as_mut()).is_pending());
        for cache in [&here, &there] {
            let served = done(cache.get(&key, unasked)).unwrap();
            assert_eq!((served.value.as_str(), served.how), ("old", How::Stale));
        }
        open.set(true);
        assert_eq!(ready(first.as_mut()).unwrap().value, "new");
        assert_eq!(done(there.look(&key)), Look::Fresh("new".to_owned()));
    }

    #[test]
    fn a_stale_value_is_served_in_place_of_a_failure_for_its_time() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::default());
        let cache = process(&kv, &clock, 1);
        let key = keep(&cache, LENIENT, "old");
        // While it is served stale anyway, and after, up to its last moment.
        for wait in [100_000, 10_000, 39_999] {
            clock.advance(Duration::from_millis(wait));
            let served = done(cache.get(&key, fails)).unwrap();
            assert_eq!(served.value, "old");
            assert_eq!(served.how, How::InPlaceOf("down"));
        }
        assert_eq!(done(cache.look(&key)), Look::Miss);
        clock.advance(Duration::from_millis(1));
        assert_eq!(done(cache.get(&key, fails)).unwrap_err(), "down");
    }

    #[test]
    fn a_value_served_only_while_worked_out_again_stands_in_for_a_failure_too() {
        const BRIEF: Kind<Everyone, String> = Kind::new(
            "brief",
            PLAIN.stale_while_revalidate(Duration::from_secs(10)),
        );
        let (kv, clock) = (FakeKv::default(), StoppedClock::default());
        let cache = process(&kv, &clock, 1);
        let key = keep(&cache, BRIEF, "old");
        clock.advance(105 * SECOND);
        let served = done(cache.get(&key, fails)).unwrap();
        assert_eq!(served.how, How::InPlaceOf("down"));
        clock.advance(5 * SECOND);
        assert!(done(cache.get(&key, fails)).is_err());
    }

    #[test]
    fn a_host_answers_first_and_refreshes_after() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::default());
        let (here, there) = (process(&kv, &clock, 1), process(&kv, &clock, 2));
        let key = keep(&here, LENIENT, "old");
        assert_eq!(done(here.refresh(&key, unasked)), Ok(Refreshed::Fresh));
        clock.advance(100 * SECOND);
        assert_eq!(done(here.refresh(&key, fails)), Err("down"));
        assert_eq!(done(here.look(&key)), Look::Stale("old".to_owned()));
        let open = Cell::new(false);
        let mut first = pin!(here.refresh(&key, async || {
            until(&open).await;
            says("new").await
        }));
        assert!(poll_once(first.as_mut()).is_pending());
        for cache in [&here, &there] {
            assert_eq!(done(cache.refresh(&key, unasked)), Ok(Refreshed::Busy));
        }
        open.set(true);
        assert_eq!(ready(first.as_mut()), Ok(Refreshed::Worked(Kept::Kept)));
        assert_eq!(done(here.look(&key)), Look::Fresh("new".to_owned()));
        assert_eq!(done(kv.get(&at("turn", "lenient", "a"))).unwrap(), None);
        // One that was never kept is worked out as well.
        let other = LENIENT.key("b").unwrap();
        let refreshed = done(here.refresh(&other, || says("first")));
        assert_eq!(refreshed, Ok(Refreshed::Worked(Kept::Kept)));
    }

    #[test]
    fn a_store_that_fails_leaves_the_work_done() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::default());
        let cache = process(&kv, &clock, 1);
        let key = PAGE.key("a").unwrap();
        let gone = || StoreError::unavailable("gone");
        kv.fail_next(gone());
        let served = done(cache.get(&key, || says("own"))).unwrap();
        assert_eq!(served.how, How::Worked(Kept::Failed(gone())));
        assert_eq!(done(cache.look(&key)), Look::Miss, "it was not kept");
        // The store fails as the value is written.
        let served = done(cache.get(&key, || {
            kv.fail_next(gone());
            says("own")
        }));
        assert_eq!(served.unwrap().how, How::Worked(Kept::Failed(gone())));
        kv.fail_next(gone());
        assert_eq!(done(cache.look(&key)), Look::Miss);
        kv.fail_next(gone());
        assert_eq!(
            done(cache.refresh(&key, unasked)),
            Ok(Refreshed::Failed(gone()))
        );
        kv.fail_next(gone());
        assert_eq!(done(cache.forget(&key)), Err(gone()));
    }

    #[test]
    fn a_store_that_fails_later_loses_no_stale_value_and_no_turn() {
        let (kv, clock) = (Troubled::default(), StoppedClock::default());
        let cache = process(&kv, &clock, 1);
        let key = keep(&cache, LENIENT, "old");
        clock.advance(100 * SECOND);
        // The entry, the lease read and written, and then the entry again.
        kv.trouble(3, Trouble::Fails);
        let served = done(cache.get(&key, fails)).unwrap();
        assert_eq!(served.how, How::InPlaceOf("down"));
        // The lease cannot be read, so the stale value is served as it is.
        kv.trouble(1, Trouble::Fails);
        let served = done(cache.get(&key, unasked)).unwrap();
        assert_eq!(served.how, How::Stale);
        // With nothing to serve, the value is worked out without a lease.
        clock.advance(10 * SECOND);
        kv.trouble(2, Trouble::Fails);
        let served = done(cache.get(&key, || says("own"))).unwrap();
        assert_eq!(served.how, How::Worked(Kept::Kept));
    }

    #[test]
    fn a_value_another_process_has_just_kept_is_served_and_not_worked_out() {
        let (kv, clock) = (Troubled::default(), StoppedClock::at(Timestamp::UNIX_EPOCH));
        let cache = process(&kv, &clock, 1);
        let turn = |name| done(kv.get(&at("turn", "page", name))).unwrap();
        // Before the lease was taken, which is let go of again.
        let key = PAGE.key("a").unwrap();
        kv.trouble(4, Trouble::Kept(1000, 1000));
        let served = done(cache.get(&key, unasked)).unwrap();
        assert_eq!((served.value.as_str(), served.how), ("new", How::Fresh));
        assert_eq!(turn("a"), None);
        // Before a refresh took it.
        kv.trouble(3, Trouble::Kept(1000, 1000));
        let refreshed = done(cache.refresh(&PAGE.key("b").unwrap(), unasked));
        assert_eq!(refreshed, Ok(Refreshed::Fresh));
        assert_eq!(turn("b"), None);
        // Before the reader had its turn in the process, and stale already.
        kv.trouble(1, Trouble::Kept(0, 1000));
        let served = done(cache.get(&PAGE.key("c").unwrap(), unasked)).unwrap();
        assert_eq!((served.value.as_str(), served.how), ("new", How::Stale));
        // While it waited for the process that has the lease.
        let lease = Lease::new(&kv, &clock, at("turn", "page", "d"), 1000 * SECOND).unwrap();
        done(lease.take("a process")).unwrap();
        kv.trouble(3, Trouble::Kept(0, 1000));
        let key = PAGE.key("d").unwrap();
        let served = StoppedTimer::new(&clock).ran(cache.get(&key, unasked));
        assert_eq!(served.unwrap().unwrap().how, How::Stale);
    }

    #[test]
    fn what_cannot_be_read_is_a_miss_and_is_written_over() {
        const BYTES: Kind<Everyone, Vec<u8>> = Kind::new("page", PLAIN);
        let (kv, clock) = (FakeKv::default(), StoppedClock::default());
        let cache = process(&kv, &clock, 1);
        put(&kv, &at("entry", "page", "a"), b"{\"from\":\"another\"}\n");
        keep(&cache, PAGE, "own");
        // An entry whose value is no text, read as one.
        let bytes = async || Ok::<_, &str>(vec![0xff]);
        done(cache.get(&BYTES.key("b").unwrap(), bytes)).unwrap();
        let key = PAGE.key("b").unwrap();
        assert_eq!(done(cache.look(&key)), Look::Miss);
        let served = done(cache.get(&key, || says("own"))).unwrap();
        assert_eq!(served.how, How::Worked(Kept::Kept));
        // Something else where the lease goes, which is left alone.
        put(&kv, &at("turn", "page", "c"), b"no lease");
        let key = PAGE.key("c").unwrap();
        let served = done(cache.get(&key, || says("own"))).unwrap();
        assert_eq!(served.how, How::Worked(Kept::Kept));
        put(&kv, &at("turn", "page", "d"), b"no lease");
        let refreshed = done(cache.refresh(&PAGE.key("d").unwrap(), || says("own")));
        assert_eq!(refreshed, Ok(Refreshed::Worked(Kept::Kept)));
    }

    /// A value that has no bytes to be kept as.
    #[derive(Debug, Clone)]
    struct Unwritten;

    impl Record for Unwritten {
        fn to_bytes(&self) -> Result<Vec<u8>, Unfit> {
            Err(Unfit::new("it has no format"))
        }

        fn from_bytes(_: &[u8]) -> Result<Self, Unfit> {
            Ok(Self)
        }
    }

    #[test]
    fn a_value_past_the_bound_or_with_no_bytes_is_served_and_not_kept() {
        const NONE: Kind<Everyone, Unwritten> = Kind::new("none", PLAIN);
        let (kv, clock) = (FakeKv::default(), StoppedClock::default());
        let cache = process(&kv, &clock, 1).within(Limits::new().bytes(3));
        assert_eq!(cache.limits().most_bytes(), 3);
        let key = PAGE.key("a").unwrap();
        let served = done(cache.get(&key, || says("four"))).unwrap();
        assert_eq!(
            (served.value.as_str(), served.how),
            ("four", How::Worked(Kept::TooLarge))
        );
        assert_eq!(done(cache.look(&key)), Look::Miss);
        keep(&cache, PAGE, "six");
        let served = done(cache.get(&NONE.key("a").unwrap(), async || Ok::<_, ()>(Unwritten)));
        let unfit = Unfit::new("it has no format");
        assert_eq!(served.unwrap().how, How::Worked(Kept::Unfit(unfit)));
    }

    #[test]
    fn a_value_forgotten_while_it_was_worked_out_is_not_kept() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::default());
        let cache = process(&kv, &clock, 1);
        let key = PAGE.key("a").unwrap();
        // Once where the key holds nothing and once where it holds a value.
        for _ in 0..2 {
            let served = done(cache.get(&key, async || {
                cache.forget(&key).await.unwrap();
                says("before").await
            }));
            assert_eq!(served.unwrap().how, How::Worked(Kept::Overtaken));
            assert_eq!(done(cache.look(&key)), Look::Miss);
            keep(&cache, PAGE, "after");
            clock.advance(100 * SECOND);
        }
        keep(&cache, PAGE, "again");
        done(cache.forget(&key)).unwrap();
        assert_eq!(done(cache.look(&key)), Look::Miss);
    }

    #[test]
    fn a_value_forgotten_is_served_for_as_long_as_the_store_lags() {
        let (kv, clock) = (LaggingKv::new(1), StoppedClock::default());
        let cache = process(&kv, &clock, 1);
        let key = keep(&cache, PAGE, "kept");
        // The one read that does not see it yet.
        assert_eq!(done(cache.look(&key)), Look::Miss);
        done(cache.forget(&key)).unwrap();
        assert_eq!(done(cache.look(&key)), Look::Fresh("kept".to_owned()));
        assert_eq!(done(cache.look(&key)), Look::Miss);
    }

    #[test]
    fn a_value_written_each_time_it_is_forgotten_is_said_to_be() {
        let (kv, clock) = (Troubled::default(), StoppedClock::default());
        let cache = process(&kv, &clock, 1);
        let key = keep(&cache, PAGE, "kept");
        // The first write loses to another, and the second is the mark.
        kv.trouble(1, Trouble::Loses);
        done(cache.forget(&key)).unwrap();
        assert_eq!(done(cache.look(&key)), Look::Miss);
        for call in [1, 3, 5] {
            kv.trouble(call, Trouble::Loses);
        }
        let refused = done(cache.forget(&key)).unwrap_err();
        assert_eq!(refused.kind(), "unavailable");
    }

    #[test]
    fn one_subject_s_value_is_never_another_s_or_everyone_s() {
        const OWN: Kind<Subject, String> = Kind::new("page", PLAIN);
        let (kv, clock) = (FakeKv::default(), StoppedClock::default());
        let cache = process(&kv, &clock, 1);
        let keys = [
            PAGE.key("a").unwrap(),
            OWN.key(&Subject::new("1").unwrap(), "a").unwrap(),
            OWN.key(&Subject::new("2").unwrap(), "a").unwrap(),
        ];
        for (key, value) in keys.iter().zip(["all", "one", "two"]) {
            let served = done(cache.get(key, || says(value))).unwrap();
            assert_eq!(served.how, How::Worked(Kept::Kept));
        }
        for (key, value) in keys.iter().zip(["all", "one", "two"]) {
            assert_eq!(done(cache.look(key)), Look::Fresh(value.to_owned()));
        }
    }

    #[test]
    fn a_sweep_removes_what_is_past_its_time_and_nothing_else() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::default());
        let cache = process(&kv, &clock, 1).within(Limits::new().turn(10 * SECOND));
        let key = keep(&cache, PAGE, "old");
        keep(&cache, LENIENT, "lenient");
        let gone = PAGE.key("gone").unwrap();
        done(cache.forget(&gone)).unwrap();
        put(&kv, &at("entry", "page", "x"), b"another's");
        put(&kv, &at("turn", "page", "x"), b"another's");
        put(&kv, &at("other", "page", "x"), b"another's");
        for (name, lifetime) in [("lapsed", SECOND), ("held", 1000 * SECOND)] {
            let lease = Lease::new(&kv, &clock, at("turn", "page", name), lifetime).unwrap();
            done(lease.take("a process")).unwrap();
        }
        let size = PageSize::new(100).unwrap();
        let swept = |removed| Swept {
            removed,
            foreign: 3,
            next: None,
        };
        assert_eq!(done(cache.sweep(size, None)), Ok(swept(0)));
        clock.advance(10 * SECOND);
        assert_eq!(
            done(cache.sweep(size, None)),
            Ok(swept(2)),
            "a mark and a lease"
        );
        clock.advance(90 * SECOND);
        assert_eq!(
            done(cache.sweep(size, None)),
            Ok(swept(1)),
            "the plain value"
        );
        assert_eq!(done(kv.get(&at("entry", "page", "a"))).unwrap(), None);
        assert_eq!(done(cache.look(&key)), Look::Miss);
        clock.advance(50 * SECOND);
        assert_eq!(
            done(cache.sweep(size, None)),
            Ok(swept(1)),
            "the lenient one"
        );
        assert!(done(kv.get(&at("turn", "page", "held"))).unwrap().is_some());
        kv.fail_next(StoreError::unavailable("gone"));
        assert!(done(cache.sweep(size, None)).is_err());
    }

    #[test]
    fn a_sweep_counts_only_what_it_removed_itself() {
        let (kv, clock) = (Troubled::default(), StoppedClock::default());
        let cache = process(&kv, &clock, 1);
        keep(&cache, PAGE, "old");
        clock.advance(100 * SECOND);
        let size = PageSize::new(100).unwrap();
        let none = Swept {
            removed: 0,
            foreign: 0,
            next: None,
        };
        // The keys are listed, the entry is read, and then it is removed.
        kv.trouble(2, Trouble::Loses);
        assert_eq!(done(cache.sweep(size, None)), Ok(none.clone()));
        kv.trouble(1, Trouble::Gone);
        assert_eq!(done(cache.sweep(size, None)), Ok(none.clone()));
        // A cache whose turns last no time has no lease to take over.
        let lease = Lease::new(&kv, &clock, at("turn", "page", "a"), SECOND).unwrap();
        done(lease.take("a process")).unwrap();
        clock.advance(SECOND);
        let cache = cache.within(Limits::new().turn(Duration::ZERO));
        assert_eq!(done(cache.sweep(size, None)), Ok(none));
    }

    #[test]
    fn a_sweep_goes_on_where_its_last_page_ended() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::default());
        let cache = process(&kv, &clock, 1);
        for name in ["a", "b", "c"] {
            let key = PAGE.key(name).unwrap();
            done(cache.get(&key, || says("kept"))).unwrap();
        }
        clock.advance(100 * SECOND);
        let size = PageSize::new(2).unwrap();
        let first = done(cache.sweep(size, None)).unwrap();
        assert_eq!((first.removed, first.next.is_some()), (2, true));
        let last = done(cache.sweep(size, first.next)).unwrap();
        assert_eq!((last.removed, last.next), (1, None));
    }

    #[test]
    fn a_cache_with_no_name_or_no_turn_takes_no_lease() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::default());
        let lease = Lease::new(&kv, &clock, at("turn", "page", "a"), 1000 * SECOND).unwrap();
        done(lease.take("a process")).unwrap();
        let timer = StoppedTimer::new(&clock);
        let prefix = vec!["cache".to_owned()];
        let unnamed = Cache::new(&kv, &clock, &timer, FakeRandom::of(Vec::new()), prefix);
        let at_once = process(&kv, &clock, 1).within(Limits::new().turn(Duration::ZERO));
        let key = PAGE.key("a").unwrap();
        assert!(done(unnamed.get(&key, || says("own"))).is_ok());
        done(unnamed.forget(&key)).unwrap();
        assert!(done(at_once.get(&key, || says("own"))).is_ok());
        done(unnamed.forget(&key)).unwrap();
        let refreshed = done(unnamed.refresh(&key, || says("own")));
        assert_eq!(refreshed, Ok(Refreshed::Worked(Kept::Kept)));
        assert_eq!(timer.waits(), Vec::<Duration>::new());
    }

    #[test]
    fn a_reader_past_the_keys_the_lock_keeps_is_not_refused() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::default());
        let cache = process(&kv, &clock, 1).within(Limits::new().turn(Duration::ZERO));
        let stale = keep(&cache, LENIENT, "old");
        clock.advance(100 * SECOND);
        let keys: Vec<Key<String>> = (0..MOST_KEYS)
            .map(|at| PAGE.key(&at.to_string()).unwrap())
            .collect();
        let mut working: Vec<_> = keys
            .iter()
            .map(|key| Box::pin(cache.get(key, std::future::pending::<Result<_, &str>>)))
            .collect();
        for one in &mut working {
            assert!(poll_once(one.as_mut()).is_pending());
        }
        let served = done(cache.get(&PAGE.key("more").unwrap(), || says("own"))).unwrap();
        assert_eq!(served.how, How::Worked(Kept::Kept));
        let served = done(cache.get(&stale, unasked)).unwrap();
        assert_eq!(served.how, How::Stale);
    }

    /// A key as long as the cache takes is kept in a store that writes no key
    /// so long, and is read back as its own alone.
    #[test]
    fn a_key_too_long_for_its_store_is_kept_under_a_digest_of_it() {
        const OWN: Kind<Subject, String> = Kind::new("page", PLAIN);
        let (kv, clock) = (Brief::default(), StoppedClock::default());
        let cache = process(&kv, &clock, 1);
        let long = |last: &str| "n".repeat(MOST_KEY_BYTES - 5 - last.len()) + last;
        let ada = Subject::new("a").unwrap();
        let keys = [
            PAGE.key(&long("1")).unwrap(),
            PAGE.key(&long("2")).unwrap(),
            OWN.key(&ada, &long("1")).unwrap(),
            OWN.key(&Subject::new("b").unwrap(), &long("1")).unwrap(),
            PAGE.key("short").unwrap(),
        ];
        for (place, key) in keys.iter().enumerate() {
            let value = place.to_string();
            let served = done(cache.get(key, || says(&value))).unwrap();
            assert_eq!(served.how, How::Worked(Kept::Kept));
        }
        for (place, key) in keys.iter().enumerate() {
            let served = done(cache.get(key, unasked)).unwrap();
            assert_eq!(
                (served.value, served.how),
                (place.to_string(), How::Fresh),
                "{place}"
            );
        }
        let mut words: Vec<_> = done(kv.list(&["cache".to_owned()]))
            .unwrap()
            .into_iter()
            .map(|pair| (pair.key[1].clone(), pair.key[2].clone(), pair.key.len()))
            .collect();
        words.sort();
        let entry = |word: &str, parts| ("entry".to_owned(), word.to_owned(), parts);
        let digested = entry("long", 4);
        assert_eq!(
            words,
            [
                entry("everyone", 5),
                digested.clone(),
                digested.clone(),
                digested.clone(),
                digested,
            ]
        );
        done(cache.forget(&keys[0])).unwrap();
        assert!(matches!(done(cache.look(&keys[0])), Look::Miss));
        clock.advance(100 * SECOND);
        let swept = done(cache.sweep(PageSize::new(100).unwrap(), None)).unwrap();
        assert_eq!((swept.removed, swept.foreign), (5, 0));
    }

    #[test]
    fn a_cache_shows_its_bounds_alone_and_its_futures_move_between_threads() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::default());
        let cache = process(&kv, &clock, 1);
        let shown = format!("{cache:?}");
        assert!(shown.starts_with("Cache { limits: Limits {"), "{shown}");
        assert!(!shown.contains("\"cache\""), "{shown}");
        let key = PAGE.key("a").unwrap();
        drop(sendable(cache.get(&key, || says("own"))));
        drop(sendable(cache.refresh(&key, || says("own"))));
        drop(sendable(cache.look(&key)));
        drop(sendable(cache.forget(&key)));
        drop(sendable(cache.sweep(PageSize::new(1).unwrap(), None)));
    }
}
