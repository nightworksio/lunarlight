//! Limits on requests coming in over the key-value store in memory, on a
//! clock the test moves: a burst and then one each interval, a chain that
//! gives back what it took where a later limit refuses, and what is swept;
//! a window that counts from none at each start and says its first refusal
//! once.

#[cfg(test)]
mod limit {
    use std::future::Future;
    use std::sync::Mutex;
    use std::time::Duration;

    use jiff::Timestamp;
    use lunarlight_store::{
        Attempts, FailedKind, Kv, Limit, Limiter, Pair, Rate, RecordError, Stamped, StoreError,
        Verdict, Versionstamp, Window,
    };
    use lunarlight_testkit::{FakeClock, FakeKv, answered};

    const SECOND: Duration = Duration::from_secs(1);

    fn done<F: Future>(future: F) -> F::Output {
        answered(future).unwrap()
    }

    fn start() -> Timestamp {
        Timestamp::from_second(1_800_000_000).unwrap()
    }

    fn prefix() -> Vec<String> {
        vec!["limits".to_owned()]
    }

    fn key(name: &str, subject: &str) -> Vec<String> {
        vec!["limits".to_owned(), name.to_owned(), subject.to_owned()]
    }

    /// Two at once, then one a second.
    fn pair() -> Limit {
        Limit::new("pair", Rate::every(SECOND).burst(2))
    }

    /// Five at once, then one a second.
    fn five() -> Limit {
        Limit::new("five", Rate::every(SECOND).burst(5))
    }

    const MINUTE: Duration = Duration::from_secs(60);

    /// Two in each minute.
    fn minute() -> Limit {
        Limit::new("minute", Window::of(MINUTE).holds(2))
    }

    fn kept<K: Kv>(kv: &K, key: &[String]) -> Option<String> {
        let stamped = done(kv.get(key)).unwrap()?;
        Some(String::from_utf8(stamped.value).unwrap())
    }

    fn admit<K: Kv>(limiter: &Limiter<K, &FakeClock>, chain: &[(&Limit, &str)]) -> Verdict {
        done(limiter.admit(chain, 1)).unwrap()
    }

    #[test]
    fn a_limit_lets_its_burst_through_and_then_one_each_interval() {
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let limiter = Limiter::new(&kv, &clock, prefix());
        let pair = pair();
        let chain = [(&pair, "192.0.2.7")];
        let first = admit(&limiter, &chain);
        assert_eq!(
            (first.admitted(), first.limit(), first.remaining()),
            (true, Some(0), 1)
        );
        assert_eq!(first.full_in(), SECOND);
        assert_eq!(first.wait(), Some(Duration::ZERO));
        assert!(admit(&limiter, &chain).admitted());
        let full_at = start().as_millisecond() + 2_000;
        assert_eq!(
            kept(&kv, &key("pair", "192.0.2.7")),
            Some(format!(r#"{{"full_at_ms":{full_at}}}"#))
        );
        let refused = admit(&limiter, &chain);
        assert_eq!(
            (refused.admitted(), refused.limit(), refused.remaining()),
            (false, Some(0), 0)
        );
        assert_eq!(refused.wait(), Some(SECOND));
        assert_eq!(refused.full_in(), SECOND * 2);
        // Another subject has a bucket of its own.
        assert!(admit(&limiter, &[(&pair, "198.51.100.1")]).admitted());
        clock.advance(SECOND);
        assert!(admit(&limiter, &chain).admitted());
        assert!(!admit(&limiter, &chain).admitted());
    }

    #[test]
    fn a_request_refused_takes_nothing_and_writes_nothing() {
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let limiter = Limiter::new(&kv, &clock, prefix());
        let pair = pair();
        let never = done(limiter.admit(&[(&pair, "a")], 3)).unwrap();
        assert!(!never.admitted());
        assert_eq!(never.wait(), None);
        assert_eq!(never.remaining(), 2);
        assert_eq!(kept(&kv, &key("pair", "a")), None);
    }

    #[test]
    fn a_limit_that_paces_nothing_lets_everything_through_and_keeps_nothing() {
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let limiter = Limiter::new(&kv, &clock, prefix());
        let open = Limit::new("open", Rate::UNPACED.burst(3));
        for _ in 0..10 {
            let verdict = done(limiter.admit(&[(&open, "a")], 100)).unwrap();
            assert_eq!((verdict.admitted(), verdict.remaining()), (true, 3));
        }
        assert_eq!(done(kv.list(&prefix())).unwrap(), []);
    }

    #[test]
    fn a_limit_that_kept_nothing_is_given_nothing_back() {
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let limiter = Limiter::new(&kv, &clock, prefix());
        let (open, pair) = (Limit::new("open", Rate::UNPACED.burst(3)), pair());
        let refused = done(limiter.admit(&[(&open, "a"), (&pair, "a")], 3)).unwrap();
        assert!(!refused.admitted());
        assert_eq!(refused.limit(), Some(1));
        assert_eq!(done(kv.list(&prefix())).unwrap(), []);
    }

    #[test]
    fn no_limits_let_every_request_through() {
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let limiter = Limiter::new(&kv, &clock, prefix());
        let verdict = admit(&limiter, &[]);
        assert!(verdict.admitted());
        assert_eq!(verdict.limit(), None);
    }

    #[test]
    fn a_chain_lets_a_request_through_where_every_limit_does_and_names_the_tightest() {
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let limiter = Limiter::new(&kv, &clock, prefix());
        let (pair, five) = (pair(), five());
        let chain = [(&five, "everyone"), (&pair, "a")];
        let first = admit(&limiter, &chain);
        assert_eq!((first.limit(), first.remaining()), (Some(1), 1));
        // Of two that hold as many, the first is named.
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let limiter = Limiter::new(&kv, &clock, prefix());
        let twin = Limit::new("twin", pair.mode());
        let tied = admit(&limiter, &[(&pair, "a"), (&twin, "a")]);
        assert_eq!((tied.limit(), tied.remaining()), (Some(0), 1));
    }

    #[test]
    fn a_limit_that_refuses_gives_back_what_those_before_it_took() {
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let limiter = Limiter::new(&kv, &clock, prefix());
        let (pair, five) = (pair(), five());
        let chain = [(&five, "everyone"), (&pair, "a")];
        assert!(admit(&limiter, &chain).admitted());
        assert!(admit(&limiter, &chain).admitted());
        let before = kept(&kv, &key("five", "everyone"));
        let refused = admit(&limiter, &chain);
        assert_eq!(
            (refused.admitted(), refused.limit(), refused.wait()),
            (false, Some(1), Some(SECOND))
        );
        assert_eq!(
            kept(&kv, &key("five", "everyone")),
            before,
            "the request that was refused took nothing from the first limit"
        );
        // Another subject still finds three in the first.
        let other = admit(&limiter, &[(&five, "everyone"), (&pair, "b")]);
        assert_eq!((other.limit(), other.remaining()), (Some(1), 1));
        assert_eq!(admit(&limiter, &[(&five, "everyone")]).remaining(), 1);
    }

    #[test]
    fn a_refusal_names_the_limit_that_waits_longest_and_takes_from_none_after_it() {
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let limiter = Limiter::new(&kv, &clock, prefix());
        let one = Limit::new("one", Rate::every(SECOND));
        let slow = Limit::new("slow", Rate::every(SECOND * 10));
        let slower = Limit::new("slower", Rate::every(SECOND * 30));
        assert!(admit(&limiter, &[(&one, "a"), (&slow, "a"), (&slower, "a")]).admitted());
        let refused = admit(&limiter, &[(&one, "a"), (&slow, "a"), (&slower, "a")]);
        assert_eq!(
            (refused.limit(), refused.wait()),
            (Some(2), Some(SECOND * 30))
        );
        // One that never lets the cost through waits longer than any.
        let roomy = Limit::new("roomy", Rate::every(SECOND).burst(2));
        let small = Limit::new("small", Rate::every(SECOND));
        let tight = Limit::new("tight", Rate::every(SECOND).burst(2));
        assert!(done(limiter.admit(&[(&roomy, "c")], 2)).unwrap().admitted());
        let chain = [(&roomy, "c"), (&small, "b"), (&tight, "b")];
        let never = done(limiter.admit(&chain, 2)).unwrap();
        assert_eq!((never.limit(), never.wait()), (Some(1), None));
        // A limit after the refusal that waits no longer is not named.
        let refused = admit(&limiter, &[(&slower, "a"), (&slow, "a")]);
        assert_eq!(refused.limit(), Some(0));
        assert_eq!(
            kept(&kv, &key("tight", "b")),
            None,
            "nothing was taken after it"
        );
    }

    #[test]
    fn a_store_that_fails_fails_the_chain_and_gives_back_what_it_took() {
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let limiter = Limiter::new(&kv, &clock, prefix());
        let (pair, five) = (pair(), five());
        kv.fail_next(StoreError::unavailable("gone"));
        let failed = done(limiter.admit(&[(&five, "everyone")], 1)).unwrap_err();
        assert_eq!(failed.kind(), "unavailable");
        assert_eq!(kept(&kv, &key("five", "everyone")), None);
        assert!(admit(&limiter, &[(&five, "everyone")]).admitted());
        let before = kept(&kv, &key("five", "everyone"));
        // The first limit's read and write go; the second's read fails.
        let failing = Failing::at(&kv, 2);
        let limiter = Limiter::new(&failing, &clock, prefix());
        let failed = done(limiter.admit(&[(&five, "everyone"), (&pair, "a")], 1)).unwrap_err();
        assert!(
            matches!(failed, RecordError::Store(ref store) if store.failed() == FailedKind::Unavailable)
        );
        assert_eq!(kept(&kv, &key("five", "everyone")), before, "given back");
    }

    #[test]
    fn a_later_limit_the_store_cannot_read_is_passed_over_in_a_refusal() {
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let one = Limit::new("one", Rate::every(SECOND));
        let slow = Limit::new("slow", Rate::every(SECOND * 10));
        let limiter = Limiter::new(&kv, &clock, prefix());
        assert!(admit(&limiter, &[(&one, "a"), (&slow, "a")]).admitted());
        // The first limit's read refuses; the second's read fails.
        let failing = Failing::at(&kv, 1);
        let limiter = Limiter::new(&failing, &clock, prefix());
        let refused = admit(&limiter, &[(&one, "a"), (&slow, "a")]);
        assert_eq!((refused.limit(), refused.wait()), (Some(0), Some(SECOND)));
    }

    #[test]
    fn a_giving_back_the_store_fails_is_left_undone() {
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let one = Limit::new("one", Rate::every(SECOND).burst(3));
        let pair = pair();
        let limiter = Limiter::new(&kv, &clock, prefix());
        assert!(admit(&limiter, &[(&pair, "a")]).admitted());
        assert!(admit(&limiter, &[(&pair, "a")]).admitted());
        // The first limit's read and write, the second's refusing read, and
        // then the giving back's read fails.
        let failing = Failing::at(&kv, 3);
        let limiter = Limiter::new(&failing, &clock, prefix());
        let refused = admit(&limiter, &[(&one, "a"), (&pair, "a")]);
        assert!(!refused.admitted());
        let limiter = Limiter::new(&kv, &clock, prefix());
        assert_eq!(
            admit(&limiter, &[(&one, "a")]).remaining(),
            1,
            "the refused request is still counted"
        );
    }

    #[test]
    fn a_key_that_holds_no_bucket_is_refused_and_left_alone() {
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let limiter = Limiter::new(&kv, &clock, prefix());
        let pair = pair();
        done(kv.set_if(&key("pair", "a"), b"a record of its own".to_vec(), None))
            .unwrap()
            .unwrap();
        let refused = done(limiter.admit(&[(&pair, "a")], 1)).unwrap_err();
        assert_eq!(refused.kind(), "unreadable");
        assert_eq!(
            kept(&kv, &key("pair", "a")).as_deref(),
            Some("a record of its own")
        );
    }

    #[test]
    fn a_bucket_changed_under_every_try_fails_as_contended() {
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let raced = Raced {
            kv: &kv,
            races: Mutex::new(1),
            other: format!(r#"{{"full_at_ms":{}}}"#, start().as_millisecond() + 1_000),
        };
        let pair = pair();
        // One race: the second try goes, at what the other wrote.
        let limiter = Limiter::new(&raced, &clock, prefix());
        let verdict = admit(&limiter, &[(&pair, "a")]);
        assert_eq!((verdict.admitted(), verdict.remaining()), (true, 0));
        *raced.races.lock().unwrap() = 1;
        let once = Limiter::new(&raced, &clock, prefix()).trying(Attempts::new(1).unwrap());
        let failed = done(once.admit(&[(&pair, "b")], 1)).unwrap_err();
        assert_eq!(failed.kind(), "contended");
    }

    #[test]
    fn a_sweep_removes_the_buckets_that_are_full_and_nothing_else() {
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let limiter = Limiter::new(&kv, &clock, prefix());
        let (pair, five) = (pair(), five());
        assert!(admit(&limiter, &[(&pair, "a")]).admitted());
        clock.advance(SECOND * 5);
        assert!(admit(&limiter, &[(&pair, "b")]).admitted());
        assert!(admit(&limiter, &[(&five, "a")]).admitted());
        done(kv.set_if(&key("pair", "c"), b"a record of its own".to_vec(), None))
            .unwrap()
            .unwrap();
        assert_eq!(done(limiter.sweep(&pair)).unwrap(), 1);
        assert_eq!(kept(&kv, &key("pair", "a")), None);
        assert!(kept(&kv, &key("pair", "b")).is_some(), "not full yet");
        assert!(kept(&kv, &key("five", "a")).is_some(), "another limit's");
        assert!(kept(&kv, &key("pair", "c")).is_some(), "no bucket");
        // A bucket is full at the instant it names.
        clock.advance(SECOND);
        assert_eq!(done(limiter.sweep(&pair)).unwrap(), 1);
        assert_eq!(done(limiter.sweep(&pair)).unwrap(), 0);
        kv.fail_next(StoreError::unavailable("gone"));
        assert!(done(limiter.sweep(&five)).is_err());
    }

    #[test]
    fn one_subject_s_count_is_swept_alone_once_it_holds_nothing() {
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let limiter = Limiter::new(&kv, &clock, prefix());
        let limits = [(pair(), SECOND), (minute(), MINUTE)];
        for (limit, over) in &limits {
            let clock = FakeClock::at(start());
            let limiter = Limiter::new(&kv, &clock, prefix());
            assert!(admit(&limiter, &[(limit, "a")]).admitted());
            assert!(admit(&limiter, &[(limit, "b")]).admitted());
            assert!(!done(limiter.sweep_subject(limit, "a")).unwrap());
            clock.advance(*over);
            assert!(done(limiter.sweep_subject(limit, "a")).unwrap());
            assert!(!done(limiter.sweep_subject(limit, "a")).unwrap());
            assert_eq!(kept(&kv, &key(limit.name(), "a")), None);
            assert!(kept(&kv, &key(limit.name(), "b")).is_some());
        }
        let odd = b"a record of its own".to_vec();
        done(kv.set_if(&key("pair", "c"), odd, None)).unwrap();
        let refused = done(limiter.sweep_subject(&limits[0].0, "c"));
        assert_eq!(refused.unwrap_err().kind(), "unreadable");
        assert!(kept(&kv, &key("pair", "c")).is_some());
    }

    #[test]
    fn a_bucket_taken_from_while_it_is_swept_keeps_its_count() {
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let pair = pair();
        let limiter = Limiter::new(&kv, &clock, prefix());
        assert!(admit(&limiter, &[(&pair, "a")]).admitted());
        clock.advance(SECOND * 5);
        let taking = Taking {
            kv: &kv,
            clock: &clock,
            limit: &pair,
        };
        let sweeping = Limiter::new(&taking, &clock, prefix());
        assert_eq!(done(sweeping.sweep(&pair)).unwrap(), 0);
        assert!(kept(&kv, &key("pair", "a")).is_some());
        // A failure while one is removed fails the sweep.
        let failing = Failing::at(&kv, 1);
        let sweeping = Limiter::new(&failing, &clock, prefix());
        clock.advance(SECOND * 5);
        assert!(done(sweeping.sweep(&pair)).is_err());
    }

    #[test]
    fn a_limiter_shows_nothing_of_where_it_keeps_its_buckets() {
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let limiter = Limiter::new(&kv, &clock, vec!["billing-api".to_owned()]);
        let shown = format!("{limiter:?}");
        assert_eq!(shown, "Limiter { .. }");
    }

    #[test]
    fn a_window_lets_what_it_holds_through_and_says_its_first_refusal_once() {
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let limiter = Limiter::new(&kv, &clock, prefix());
        let minute = minute();
        let chain = [(&minute, "account-7")];
        // The start is a whole number of minutes since 1970.
        clock.advance(Duration::from_secs(15));
        let first = admit(&limiter, &chain);
        assert_eq!(
            (
                first.admitted(),
                first.limit(),
                first.remaining(),
                first.first()
            ),
            (true, Some(0), 1, false)
        );
        assert_eq!(first.full_in(), Duration::from_secs(45));
        assert!(admit(&limiter, &chain).admitted());
        let start_ms = start().as_millisecond();
        assert_eq!(
            kept(&kv, &key("minute", "account-7")),
            Some(format!(
                r#"{{"start_ms":{start_ms},"count":2,"refused":false}}"#
            ))
        );
        let refused = admit(&limiter, &chain);
        assert_eq!(
            (refused.admitted(), refused.remaining(), refused.first()),
            (false, 0, true)
        );
        assert_eq!(refused.wait(), Some(Duration::from_secs(45)));
        assert_eq!(refused.full_in(), Duration::from_secs(45));
        assert_eq!(
            kept(&kv, &key("minute", "account-7")),
            Some(format!(
                r#"{{"start_ms":{start_ms},"count":2,"refused":true}}"#
            ))
        );
        let again = admit(&limiter, &chain);
        assert_eq!((again.admitted(), again.first()), (false, false));
        // Another subject has a window of its own.
        assert!(admit(&limiter, &[(&minute, "account-8")]).admitted());
        // The next window counts from none, and says its own first refusal.
        clock.advance(Duration::from_secs(45));
        assert!(admit(&limiter, &chain).admitted());
        assert!(admit(&limiter, &chain).admitted());
        assert!(admit(&limiter, &chain).first());
        assert!(!admit(&limiter, &chain).first());
    }

    #[test]
    fn a_window_refuses_a_cost_it_never_holds_and_marks_it_first() {
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let limiter = Limiter::new(&kv, &clock, prefix());
        let minute = minute();
        let never = done(limiter.admit(&[(&minute, "a")], 3)).unwrap();
        assert_eq!(
            (
                never.admitted(),
                never.wait(),
                never.remaining(),
                never.first()
            ),
            (false, None, 2, true)
        );
        assert_eq!(never.full_in(), Duration::ZERO);
        let start_ms = start().as_millisecond();
        assert_eq!(
            kept(&kv, &key("minute", "a")),
            Some(format!(
                r#"{{"start_ms":{start_ms},"count":0,"refused":true}}"#
            ))
        );
        // A request it holds still goes.
        assert!(admit(&limiter, &[(&minute, "a")]).admitted());
    }

    #[test]
    fn a_window_of_no_length_lets_everything_through_and_keeps_nothing() {
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let limiter = Limiter::new(&kv, &clock, prefix());
        let open = Limit::new("open", Window::of(Duration::ZERO).holds(3));
        for _ in 0..10 {
            let verdict = done(limiter.admit(&[(&open, "a")], 100)).unwrap();
            assert_eq!((verdict.admitted(), verdict.remaining()), (true, 3));
        }
        assert_eq!(done(kv.list(&prefix())).unwrap(), []);
    }

    #[test]
    fn a_bucket_that_refuses_is_never_first() {
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let limiter = Limiter::new(&kv, &clock, prefix());
        let pair = pair();
        assert!(admit(&limiter, &[(&pair, "a")]).admitted());
        assert!(admit(&limiter, &[(&pair, "a")]).admitted());
        let refused = admit(&limiter, &[(&pair, "a")]);
        assert_eq!((refused.admitted(), refused.first()), (false, false));
    }

    #[test]
    fn a_window_and_a_bucket_chained_give_back_what_they_took() {
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let limiter = Limiter::new(&kv, &clock, prefix());
        let (minute, five) = (Limit::new("minute", Window::of(MINUTE).holds(5)), five());
        let pair = pair();
        let chain = [(&minute, "a"), (&five, "a"), (&pair, "a")];
        assert!(admit(&limiter, &chain).admitted());
        let named = admit(&limiter, &chain);
        assert_eq!((named.limit(), named.remaining()), (Some(2), 0));
        let (window, bucket) = (kept(&kv, &key("minute", "a")), kept(&kv, &key("five", "a")));
        let refused = admit(&limiter, &chain);
        assert_eq!((refused.limit(), refused.first()), (Some(2), false));
        assert_eq!(kept(&kv, &key("minute", "a")), window, "given back");
        assert_eq!(kept(&kv, &key("five", "a")), bucket, "given back");
    }

    #[test]
    fn a_window_later_in_a_refused_chain_is_named_and_marked_where_it_waits_longest() {
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let limiter = Limiter::new(&kv, &clock, prefix());
        let one = Limit::new("one", Rate::every(SECOND));
        let minute = minute();
        let chain = [(&one, "a"), (&minute, "a")];
        assert!(admit(&limiter, &chain).admitted());
        clock.advance(SECOND);
        assert!(admit(&limiter, &chain).admitted());
        // The bucket refuses first; the window after it refuses longer.
        let refused = admit(&limiter, &chain);
        assert_eq!(
            (refused.limit(), refused.wait(), refused.first()),
            (Some(1), Some(Duration::from_secs(59)), true)
        );
        let again = admit(&limiter, &chain);
        assert_eq!((again.limit(), again.first()), (Some(1), false));
        // A window that waits no longer than the bucket is not named, nor marked.
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let limiter = Limiter::new(&kv, &clock, prefix());
        let slow = Limit::new("slow", Rate::every(MINUTE * 10));
        let chain = [(&slow, "a"), (&minute, "a")];
        assert!(admit(&limiter, &chain).admitted());
        assert!(admit(&limiter, &[(&minute, "a")]).admitted());
        let refused = admit(&limiter, &chain);
        assert_eq!((refused.limit(), refused.first()), (Some(0), false));
        assert!(
            !kept(&kv, &key("minute", "a"))
                .unwrap()
                .contains(r#""refused":true"#)
        );
    }

    #[test]
    fn a_window_that_ended_is_given_nothing_back() {
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let minute = minute();
        let pair = pair();
        let limiter = Limiter::new(&kv, &clock, prefix());
        assert!(admit(&limiter, &[(&pair, "a")]).admitted());
        assert!(admit(&limiter, &[(&pair, "a")]).admitted());
        // The window is taken from, and before the bucket refuses another
        // isolate counts a request in the next window, so the giving back
        // finds the next window's tally and leaves it.
        let next = Advancing {
            kv: &kv,
            clock: &clock,
            by: MINUTE,
            on: Mutex::new(Some(2)),
        };
        let limiter = Limiter::new(&next, &clock, prefix());
        assert!(!admit(&limiter, &[(&minute, "a"), (&pair, "a")]).admitted());
        let limiter = Limiter::new(&kv, &clock, prefix());
        assert!(admit(&limiter, &[(&minute, "a")]).admitted());
        let start_ms = start().as_millisecond() + 60_000;
        assert_eq!(
            kept(&kv, &key("minute", "a")),
            Some(format!(
                r#"{{"start_ms":{start_ms},"count":2,"refused":false}}"#
            ))
        );
    }

    #[test]
    fn a_mark_the_store_fails_is_not_first_and_the_next_refusal_is() {
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let minute = minute();
        let limiter = Limiter::new(&kv, &clock, prefix());
        assert!(admit(&limiter, &[(&minute, "a")]).admitted());
        assert!(admit(&limiter, &[(&minute, "a")]).admitted());
        // The refusing read goes; the mark's read fails.
        let failing = Failing::at(&kv, 1);
        let limiter = Limiter::new(&failing, &clock, prefix());
        let refused = admit(&limiter, &[(&minute, "a")]);
        assert_eq!((refused.admitted(), refused.first()), (false, false));
        let limiter = Limiter::new(&kv, &clock, prefix());
        assert!(admit(&limiter, &[(&minute, "a")]).first());
    }

    #[test]
    fn of_isolates_refused_at_once_one_is_told_it_was_first() {
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let minute = minute();
        let limiter = Limiter::new(&kv, &clock, prefix());
        assert!(admit(&limiter, &[(&minute, "a")]).admitted());
        assert!(admit(&limiter, &[(&minute, "a")]).admitted());
        // Another isolate marks the window between this one's read and its
        // mark's write: its mark is tried again, and finds it marked.
        let marking = Marking {
            kv: &kv,
            clock: &clock,
            limit: &minute,
            marks: Mutex::new(1),
        };
        let limiter = Limiter::new(&marking, &clock, prefix());
        let refused = admit(&limiter, &[(&minute, "a")]);
        assert_eq!((refused.admitted(), refused.first()), (false, false));
        assert_eq!(
            *marking.marks.lock().unwrap(),
            0,
            "the other isolate marked it"
        );
    }

    #[test]
    fn of_isolates_that_take_a_window_s_last_request_at_once_one_goes() {
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let minute = minute();
        let limiter = Limiter::new(&kv, &clock, prefix());
        assert!(admit(&limiter, &[(&minute, "a")]).admitted());
        let start_ms = start().as_millisecond();
        let raced = Raced {
            kv: &kv,
            races: Mutex::new(1),
            other: format!(r#"{{"start_ms":{start_ms},"count":2,"refused":false}}"#),
        };
        let limiter = Limiter::new(&raced, &clock, prefix());
        let refused = admit(&limiter, &[(&minute, "a")]);
        assert_eq!((refused.admitted(), refused.first()), (false, true));
        *raced.races.lock().unwrap() = 1;
        let once = Limiter::new(&raced, &clock, prefix()).trying(Attempts::new(1).unwrap());
        let failed = done(once.admit(&[(&minute, "b")], 1)).unwrap_err();
        assert_eq!(failed.kind(), "contended");
    }

    #[test]
    fn a_key_that_holds_no_window_is_refused_and_left_alone() {
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let limiter = Limiter::new(&kv, &clock, prefix());
        let minute = minute();
        // A bucket kept under a limit renamed to a window's mode.
        done(kv.set_if(&key("minute", "a"), br#"{"full_at_ms":1}"#.to_vec(), None))
            .unwrap()
            .unwrap();
        let refused = done(limiter.admit(&[(&minute, "a")], 1)).unwrap_err();
        assert_eq!(refused.kind(), "unreadable");
        assert_eq!(
            kept(&kv, &key("minute", "a")).as_deref(),
            Some(r#"{"full_at_ms":1}"#)
        );
    }

    #[test]
    fn a_sweep_removes_the_windows_that_ended_and_nothing_else() {
        let (kv, clock) = (FakeKv::default(), FakeClock::at(start()));
        let limiter = Limiter::new(&kv, &clock, prefix());
        let minute = minute();
        assert!(admit(&limiter, &[(&minute, "a")]).admitted());
        clock.advance(MINUTE);
        assert!(admit(&limiter, &[(&minute, "b")]).admitted());
        done(kv.set_if(&key("minute", "c"), b"a record of its own".to_vec(), None))
            .unwrap()
            .unwrap();
        assert_eq!(done(limiter.sweep(&minute)).unwrap(), 1);
        assert_eq!(kept(&kv, &key("minute", "a")), None);
        assert!(kept(&kv, &key("minute", "b")).is_some(), "not ended yet");
        assert!(kept(&kv, &key("minute", "c")).is_some(), "no window");
        // A window has ended at the instant the next starts.
        clock.advance(Duration::from_millis(59_999));
        assert_eq!(done(limiter.sweep(&minute)).unwrap(), 0);
        clock.advance(Duration::from_millis(1));
        assert_eq!(done(limiter.sweep(&minute)).unwrap(), 1);
        kv.fail_next(StoreError::unavailable("gone"));
        assert!(done(limiter.sweep(&minute)).is_err());
    }

    /// A store that fails the call numbered `failing`, the first being 0,
    /// and answers every other.
    struct Failing<'a> {
        kv: &'a FakeKv,
        calls: Mutex<usize>,
        fails: usize,
    }

    impl<'a> Failing<'a> {
        const fn at(kv: &'a FakeKv, failing: usize) -> Self {
            Self {
                kv,
                calls: Mutex::new(0),
                fails: failing,
            }
        }

        fn call(&self) -> Result<(), StoreError> {
            let mut calls = self.calls.lock().unwrap();
            let call = *calls;
            *calls += 1;
            if call == self.fails {
                return Err(StoreError::unavailable("gone"));
            }
            Ok(())
        }
    }

    impl Kv for Failing<'_> {
        async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
            self.call()?;
            self.kv.get(key).await
        }

        async fn set_if(
            &self,
            key: &[String],
            value: Vec<u8>,
            expected: Option<Versionstamp>,
        ) -> Result<Option<Versionstamp>, StoreError> {
            self.call()?;
            self.kv.set_if(key, value, expected).await
        }

        async fn delete_if(
            &self,
            key: &[String],
            expected: Versionstamp,
        ) -> Result<bool, StoreError> {
            self.call()?;
            self.kv.delete_if(key, expected).await
        }

        async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
            self.call()?;
            self.kv.list(prefix).await
        }
    }

    /// A store in memory where another isolate writes `other` between a
    /// read and a write, as often as `races` says.
    struct Raced<'a> {
        kv: &'a FakeKv,
        races: Mutex<usize>,
        other: String,
    }

    impl Kv for Raced<'_> {
        async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
            self.kv.get(key).await
        }

        async fn set_if(
            &self,
            key: &[String],
            value: Vec<u8>,
            expected: Option<Versionstamp>,
        ) -> Result<Option<Versionstamp>, StoreError> {
            let race = {
                let mut races = self.races.lock().unwrap();
                let race = *races > 0;
                *races = races.saturating_sub(1);
                race
            };
            if race {
                let current = self.kv.get(key).await?.map(|stamped| stamped.versionstamp);
                self.kv
                    .set_if(key, self.other.clone().into_bytes(), current)
                    .await?;
            }
            self.kv.set_if(key, value, expected).await
        }

        async fn delete_if(
            &self,
            key: &[String],
            expected: Versionstamp,
        ) -> Result<bool, StoreError> {
            self.kv.delete_if(key, expected).await
        }

        async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
            self.kv.list(prefix).await
        }
    }

    /// A store in memory where a request is taken from the limit's bucket
    /// between a sweep's listing and its removal.
    struct Taking<'a> {
        kv: &'a FakeKv,
        clock: &'a FakeClock,
        limit: &'a Limit,
    }

    impl Kv for Taking<'_> {
        async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
            self.kv.get(key).await
        }

        async fn set_if(
            &self,
            key: &[String],
            value: Vec<u8>,
            expected: Option<Versionstamp>,
        ) -> Result<Option<Versionstamp>, StoreError> {
            self.kv.set_if(key, value, expected).await
        }

        async fn delete_if(
            &self,
            key: &[String],
            expected: Versionstamp,
        ) -> Result<bool, StoreError> {
            self.kv.delete_if(key, expected).await
        }

        async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
            let listed = self.kv.list(prefix).await;
            let other = Limiter::new(self.kv, self.clock, vec!["limits".to_owned()]);
            other.admit(&[(self.limit, "a")], 1).await.unwrap();
            listed
        }
    }

    /// A store in memory where another isolate is refused by `limit` and
    /// marks its window between a read and a write, as often as `marks`
    /// says.
    struct Marking<'a> {
        kv: &'a FakeKv,
        clock: &'a FakeClock,
        limit: &'a Limit,
        marks: Mutex<usize>,
    }

    impl Kv for Marking<'_> {
        async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
            self.kv.get(key).await
        }

        async fn set_if(
            &self,
            key: &[String],
            value: Vec<u8>,
            expected: Option<Versionstamp>,
        ) -> Result<Option<Versionstamp>, StoreError> {
            let mark = {
                let mut marks = self.marks.lock().unwrap();
                let mark = *marks > 0;
                *marks = marks.saturating_sub(1);
                mark
            };
            if mark {
                let other = Limiter::new(self.kv, self.clock, vec!["limits".to_owned()]);
                let refused = other.admit(&[(self.limit, "a")], 1).await.unwrap();
                assert!(refused.first(), "the other isolate is first");
            }
            self.kv.set_if(key, value, expected).await
        }

        async fn delete_if(
            &self,
            key: &[String],
            expected: Versionstamp,
        ) -> Result<bool, StoreError> {
            self.kv.delete_if(key, expected).await
        }

        async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
            self.kv.list(prefix).await
        }
    }

    /// A store in memory whose clock moves on by `by` before the call
    /// numbered `on`, the first being 0.
    struct Advancing<'a> {
        kv: &'a FakeKv,
        clock: &'a FakeClock,
        by: Duration,
        on: Mutex<Option<usize>>,
    }

    impl Advancing<'_> {
        fn call(&self) {
            let mut on = self.on.lock().unwrap();
            match *on {
                Some(0) => {
                    self.clock.advance(self.by);
                    let other = Limiter::new(self.kv, self.clock, vec!["limits".to_owned()]);
                    let window = Limit::new("minute", Window::of(MINUTE).holds(2));
                    // Another isolate, already in the next window.
                    drop(answered(other.admit(&[(&window, "a")], 1)));
                    *on = None;
                }
                Some(left) => *on = Some(left - 1),
                None => {}
            }
        }
    }

    impl Kv for Advancing<'_> {
        async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
            self.call();
            self.kv.get(key).await
        }

        async fn set_if(
            &self,
            key: &[String],
            value: Vec<u8>,
            expected: Option<Versionstamp>,
        ) -> Result<Option<Versionstamp>, StoreError> {
            self.call();
            self.kv.set_if(key, value, expected).await
        }

        async fn delete_if(
            &self,
            key: &[String],
            expected: Versionstamp,
        ) -> Result<bool, StoreError> {
            self.call();
            self.kv.delete_if(key, expected).await
        }

        async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
            self.call();
            self.kv.list(prefix).await
        }
    }
}
