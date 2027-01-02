//! Work asked for twice and done once, over the key-value store in memory,
//! on a clock the test moves: the first to ask does it, whoever asks again
//! is given its answer, a key is its caller's and names one request, and no
//! failure has the work done twice while its key is kept.

#[cfg(test)]
mod once {
    use std::future::Future;
    use std::num::NonZeroUsize;
    use std::sync::Mutex;
    use std::time::Duration;

    use jiff::Timestamp;
    use lunarlight_store::{
        Begun, Claim, Done, FailedKind, Kv, Once, OnceBounds, PageSize, Pair, Stamped, StoreError,
        Swept, Versionstamp, Waited,
    };
    use lunarlight_testkit::{FakeKv, FakeRandom, StoppedClock, answered};

    const MINUTE: Duration = Duration::from_mins(1);
    const DAY: Duration = Duration::from_hours(24);
    const PAY: &[&[u8]] = &[b"POST", b"/pay", b"5 EUR"];

    fn done<F: Future>(future: F) -> F::Output {
        answered(future).unwrap()
    }

    fn start() -> Timestamp {
        Timestamp::from_second(1_700_000_000).unwrap()
    }

    fn prefix() -> Vec<String> {
        vec!["once".to_owned()]
    }

    fn once<K: Kv>(kv: K, clock: &StoppedClock) -> Once<K, &StoppedClock, FakeRandom> {
        Once::new(kv, clock, FakeRandom::seeded(1), prefix())
    }

    /// The same of another process, whose attempts `seed` tells from this one's.
    fn other<K: Kv>(kv: K, clock: &StoppedClock, seed: u64) -> Once<K, &StoppedClock, FakeRandom> {
        Once::new(kv, clock, FakeRandom::seeded(seed), prefix())
    }

    /// What asking for the payment of `account-7` by the key `a` comes to.
    fn asked<K: Kv>(once: &Once<K, &StoppedClock, FakeRandom>) -> Begun {
        done(once.begin("account-7", "a", PAY)).unwrap()
    }

    /// How long what is asked for is told to be under way still.
    fn under_way(begun: Begun) -> (Duration, Waited) {
        match begun {
            Begun::Busy { wait, first } => (wait, first),
            other => panic!("nobody does the work: {other:?}"),
        }
    }

    fn claimed(begun: Begun) -> Claim {
        match begun {
            Begun::First(claim) => claim,
            other => panic!("the work is another's: {other:?}"),
        }
    }

    /// Every key and value kept.
    fn kept(kv: &FakeKv) -> Vec<Pair> {
        done(kv.list(&[])).unwrap()
    }

    #[test]
    fn whoever_asks_again_is_given_the_answer_until_the_key_ends() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        let once = once(&kv, &clock);
        let claim = claimed(asked(&once));
        clock.advance(MINUTE / 2);
        assert_eq!(under_way(asked(&once)).0, MINUTE / 2);
        // An answer is bytes, line feeds among them.
        let answer = b"paid\n\n\xff".to_vec();
        assert!(done(once.settle(claim, Done::Answered(answer.clone()))).unwrap());
        assert_eq!(asked(&once), Begun::Answered(answer.clone()));
        // The key ends a day after it was first asked with.
        clock.advance(Duration::from_secs(24 * 3600 - 30 - 1));
        assert_eq!(asked(&once), Begun::Answered(answer));
        clock.advance(Duration::from_secs(1));
        claimed(asked(&once));
    }

    #[test]
    fn a_key_is_its_caller_s_and_names_one_request() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        let once = once(&kv, &clock);
        let claim = claimed(asked(&once));
        // While it is under way, and once it was answered.
        for settled in [None, Some(claim)] {
            if let Some(claim) = settled {
                done(once.settle(claim, Done::Answered(b"paid".to_vec()))).unwrap();
            }
            let others: [&[&[u8]]; 3] = [
                &[b"POST", b"/pay", b"6 EUR"],
                &[b"POST", b"/pay5 EUR"],
                &[b"POST", b"/pay", b"5 EUR", b""],
            ];
            for other in others {
                let begun = done(once.begin("account-7", "a", other)).unwrap();
                assert_eq!(begun, Begun::Other);
            }
        }
        // Neither another caller nor another key is told of it, wherever the
        // one ends and the other starts.
        for (caller, key) in [("account-8", "a"), ("account-7", "b"), ("account-", "7a")] {
            claimed(done(once.begin(caller, key, PAY)).unwrap());
        }
    }

    #[test]
    fn work_whose_end_nobody_said_is_never_done_again_while_its_key_is_kept() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        let once = once(&kv, &clock).working(2 * MINUTE).keeping(10 * MINUTE);
        let claim = claimed(asked(&once));
        clock.advance(2 * MINUTE);
        assert_eq!(asked(&once), Begun::Unsettled);
        // Work that took longer than was thought is settled all the same.
        assert!(done(once.settle(claim, Done::Answered(b"late".to_vec()))).unwrap());
        assert_eq!(asked(&once), Begun::Answered(b"late".to_vec()));
        clock.advance(8 * MINUTE);
        claimed(asked(&once));
    }

    #[test]
    fn what_became_of_the_work_is_what_whoever_asks_again_is_told() {
        let clock = StoppedClock::at(start());
        for (said, told) in [
            (Done::Unkept, Begun::Unkept),
            (Done::Unsettled, Begun::Unsettled),
            (
                Done::Answered(b"12345".to_vec()),
                Begun::Answered(b"12345".to_vec()),
            ),
            (Done::Answered(b"123456".to_vec()), Begun::Unkept),
        ] {
            let kv = FakeKv::default();
            let once = once(&kv, &clock).most(5);
            let claim = claimed(asked(&once));
            assert!(done(once.settle(claim, said)).unwrap());
            assert_eq!(asked(&once), told);
        }
        // Unless it is told otherwise it keeps 60,000 bytes.
        for (length, told) in [(60_000, true), (60_001, false)] {
            let kv = FakeKv::default();
            let once = once(&kv, &clock);
            let claim = claimed(asked(&once));
            done(once.settle(claim, Done::Answered(vec![b'a'; length]))).unwrap();
            assert_eq!(matches!(asked(&once), Begun::Answered(_)), told);
        }
        // Where nothing was done the key is free, for another request too.
        let kv = FakeKv::default();
        let once = once(&kv, &clock);
        let claim = claimed(asked(&once));
        assert!(done(once.settle(claim, Done::Undone)).unwrap());
        assert_eq!(kept(&kv), Vec::<Pair>::new());
        claimed(done(once.begin("account-7", "a", &[b"other"])).unwrap());
    }

    #[test]
    fn a_key_is_kept_no_shorter_than_its_work_is_thought_to_take() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        let once = |seed| other(&kv, &clock, seed).keeping(Duration::ZERO);
        let (once, other) = (once(1), once(2));
        let first = claimed(asked(&once));
        clock.advance(Duration::from_secs(59));
        let wait = Duration::from_secs(1);
        assert_eq!(under_way(asked(&once)).0, wait);
        clock.advance(wait);
        // Another process does not know that it runs still, and was not told.
        let second = claimed(asked(&other));
        // The first settles nothing of the second's.
        for said in [Done::Undone, Done::Answered(b"first".to_vec())] {
            assert!(!done(once.settle(first.clone(), said)).unwrap());
        }
        assert!(done(once.settle(second, Done::Unkept)).unwrap());
    }

    #[test]
    fn a_caller_s_own_bounds_hold_the_key_it_begins() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        let once = once(&kv, &clock);
        let bounds = OnceBounds::default()
            .keeping(3 * MINUTE)
            .working(2 * MINUTE)
            .most(4);
        let own = || done(once.begin_within("account-7", "b", PAY, bounds)).unwrap();
        let claim = claimed(own());
        clock.advance(MINUTE);
        assert_eq!(under_way(own()).0, MINUTE);
        // Whoever asks with no bounds of its own is told the same.
        let asked = done(once.begin("account-7", "b", PAY)).unwrap();
        assert_eq!(under_way(asked).0, MINUTE);
        let long = Done::Answered(b"12345".to_vec());
        assert!(done(once.settle(claim, long)).unwrap());
        assert_eq!(own(), Begun::Unkept, "past four bytes");
        clock.advance(2 * MINUTE);
        claimed(own());
    }

    #[test]
    fn work_that_runs_keeps_its_key_past_its_end_in_the_process_that_does_it() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        let once = once(&kv, &clock).keeping(Duration::ZERO);
        let claim = claimed(asked(&once));
        clock.advance(2 * DAY);
        assert_eq!(asked(&once), Begun::Unsettled);
        let swept = done(once.sweep(None, PageSize::new(9).unwrap())).unwrap();
        assert_eq!(swept.removed, 0);
        assert!(done(once.settle(claim, Done::Answered(b"paid".to_vec()))).unwrap());
        // Its answer is kept as long as it would have been had it been answered at once.
        assert_eq!(asked(&once), Begun::Answered(b"paid".to_vec()));
        clock.advance(MINUTE);
        claimed(asked(&once));
    }

    #[test]
    fn work_that_is_renewed_keeps_its_key_over_every_process() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        let (one, two) = (once(&kv, &clock), other(&kv, &clock, 2));
        let (one, two) = (one.keeping(3 * MINUTE), two.keeping(3 * MINUTE));
        let claim = claimed(asked(&one));
        assert_eq!(claim.renewed_within(), MINUTE);
        for _ in 0..9 {
            clock.advance(MINUTE);
            assert!(done(one.renew(&claim)).unwrap());
            assert_eq!(asked(&two), Begun::Unsettled);
        }
        assert!(done(one.settle(claim.clone(), Done::Answered(b"paid".to_vec()))).unwrap());
        assert_eq!(asked(&two), Begun::Answered(b"paid".to_vec()));
        // Once another holds the key, it renews nothing.
        clock.advance(3 * MINUTE);
        let _second = claimed(asked(&two));
        assert!(!done(one.renew(&claim)).unwrap());
        let short = once(&kv, &clock);
        let bounds = OnceBounds::new()
            .keeping(Duration::ZERO)
            .working(Duration::ZERO);
        let short = claimed(done(short.begin_within("account-8", "a", PAY, bounds)).unwrap());
        assert_eq!(short.renewed_within(), Duration::from_secs(1));
        let long = OnceBounds::new().keeping(90 * DAY);
        let long = claimed(done(one.begin_within("account-9", "a", PAY, long)).unwrap());
        assert_eq!(long.renewed_within(), DAY);
    }

    #[test]
    fn work_that_broke_off_is_told_to_who_waits_and_done_by_the_next_that_asks() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        let freeing = OnceBounds::new().freeing().most(5);
        let once = once(&kv, &clock).within(freeing);
        assert_eq!(once.bounds(), freeing);
        let after = |first: &Waited| {
            done(once.begin_after(first, "account-7", "a", PAY, once.bounds())).unwrap()
        };
        for (broke, told) in [
            (Some(b"broke".to_vec()), b"broke".to_vec()),
            (Some(b"broken".to_vec()), Vec::new()),
            (None, Vec::new()),
        ] {
            let claim = claimed(asked(&once));
            let (_, first) = under_way(asked(&once));
            assert_eq!(under_way(after(&first)).0, MINUTE);
            match broke {
                Some(said) => {
                    assert!(done(once.settle(claim, Done::Broke(said))).unwrap());
                }
                None => drop(claim),
            }
            assert_eq!(after(&first), Begun::Broke(told));
            // The next does it, another request of the key's too, and who waited is
            // told all the same.
            let next = claimed(done(once.begin("account-7", "a", &[b"other"])).unwrap());
            assert_eq!(after(&first), Begun::Broke(Vec::new()));
            assert!(done(once.settle(next, Done::Undone)).unwrap());
        }
        // What broke off is swept a minute after.
        let claim = claimed(asked(&once));
        done(once.settle(claim, Done::Broke(Vec::new()))).unwrap();
        clock.advance(MINUTE);
        let swept = done(once.sweep(None, PageSize::new(9).unwrap())).unwrap();
        assert_eq!(swept.removed, 1);
    }

    #[test]
    fn a_claim_that_is_dropped_frees_nothing_unless_its_caller_says_so() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        let (held, two) = (once(&kv, &clock), other(&kv, &clock, 2));
        drop(claimed(asked(&held)));
        let (wait, _) = under_way(asked(&held));
        assert_eq!(wait, MINUTE);
        // Nor does one that another process dropped.
        let two = two.within(OnceBounds::new().freeing());
        under_way(asked(&two));
        let freeing = OnceBounds::new().freeing();
        claimed(done(held.begin_within("account-7", "a", PAY, freeing)).unwrap());
    }

    #[test]
    fn a_caller_makes_room_of_its_own_answered_keys_alone_the_oldest_first() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        let once = once(&kv, &clock);
        let two = OnceBounds::new().attempts(NonZeroUsize::new(2).unwrap());
        let ask = |caller: &str, key: &str| {
            let begun = done(once.begin_within(caller, key, PAY, two)).unwrap();
            clock.advance(Duration::from_secs(1));
            begun
        };
        let answer = |caller: &str, key: &str| {
            let paid = Done::Answered(key.as_bytes().to_vec());
            assert!(done(once.settle(claimed(ask(caller, key)), paid)).unwrap());
        };
        let given = |key: &str| Begun::Answered(key.as_bytes().to_vec());
        answer("account-8", "a");
        answer("account-7", "a");
        answer("account-7", "b");
        assert_eq!(
            ask("account-7", "a"),
            given("a"),
            "asking again takes no room"
        );
        answer("account-7", "c");
        assert_eq!(ask("account-7", "b"), given("b"));
        assert_eq!(
            ask("account-8", "a"),
            given("a"),
            "another's is never taken"
        );
        // What is under way and what is not known are never taken.
        let running = claimed(ask("account-7", "d"));
        assert_eq!(ask("account-7", "c"), given("c"));
        let unknown = claimed(ask("account-7", "e"));
        assert!(done(once.settle(unknown, Done::Unsettled)).unwrap());
        assert_eq!(ask("account-7", "f"), Begun::Full);
        assert_eq!(ask("account-7", "e"), Begun::Unsettled);
        under_way(ask("account-7", "d"));
        // One that ended is taken before any that was answered.
        assert!(done(once.settle(running, Done::Unkept)).unwrap());
        clock.advance(DAY);
        answer("account-7", "g");
        answer("account-7", "h");
        assert_eq!(ask("account-7", "g"), given("g"));
    }

    #[test]
    fn a_caller_whose_keys_cannot_be_read_has_no_room_made_of_them() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        let once = once(&kv, &clock);
        let bounds = OnceBounds::new().attempts(NonZeroUsize::MIN);
        let claim = claimed(asked(&once));
        assert!(done(once.settle(claim, Done::Unkept)).unwrap());
        let held = kept(&kv).remove(0).key;
        let stamped = done(kv.get(&held)).unwrap().unwrap();
        done(kv.set_if(&held, b"another's".to_vec(), Some(stamped.versionstamp))).unwrap();
        let begun = done(once.begin_within("account-7", "b", PAY, bounds)).unwrap();
        assert_eq!(begun, Begun::Full);
    }

    #[test]
    fn a_key_that_would_end_past_the_last_instant_is_refused() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        for once in [
            once(&kv, &clock).keeping(Duration::MAX),
            once(&kv, &clock).working(Duration::MAX),
        ] {
            let refused = done(once.begin("account-7", "a", PAY)).unwrap_err();
            assert_eq!(refused.failed(), FailedKind::Refused);
        }
        assert_eq!(kept(&kv), Vec::<Pair>::new());
    }

    #[test]
    fn nothing_of_a_caller_a_key_or_a_request_is_kept_or_shown() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        let once = once(&kv, &clock);
        let claim = claimed(asked(&once));
        let shown = format!("{once:?} {claim:?}");
        assert!(!shown.contains("once\"") && !shown.contains("account-7"));
        assert!(shown.starts_with("Once { keeping: "), "{shown}");
        assert!(shown.ends_with("most: 60000, .. } Claim { .. }"), "{shown}");
        done(once.settle(claim.clone(), Done::Answered(b"hunter2".to_vec()))).unwrap();
        let all = kept(&kv);
        let [pair] = all.as_slice() else {
            panic!("one key is kept");
        };
        assert_eq!(pair.key.first(), prefix().first());
        assert_eq!(pair.key[1].len(), 64);
        assert_eq!(pair.key[2].len(), 64);
        assert_ne!(pair.key[1], pair.key[2]);
        let value = String::from_utf8(pair.value.clone()).unwrap();
        assert!(value.starts_with("lunarlight-once 2\n"), "{value}");
        assert!(!value.contains("account-7") && !value.contains("5 EUR"));
        let busy = claimed(done(once.begin("account-7", "b", PAY)).unwrap());
        let (_, first) = under_way(done(once.begin("account-7", "b", PAY)).unwrap());
        drop(busy);
        assert_eq!(format!("{first:?}"), "Waited { .. }");
        let shown: Vec<String> = [
            asked(&once),
            Begun::First(claim),
            Begun::Unkept,
            Begun::Busy {
                wait: MINUTE,
                first,
            },
            Begun::Broke(b"hunter2".to_vec()),
            Begun::Unsettled,
            Begun::Other,
            Begun::Full,
        ]
        .iter()
        .map(|begun| format!("{begun:?}"))
        .collect();
        assert_eq!(
            shown,
            [
                "Answered([REDACTED])",
                "First",
                "Unkept",
                "Busy { wait: 60s, .. }",
                "Broke([REDACTED])",
                "Unsettled",
                "Other",
                "Full",
            ]
        );
        let shown: Vec<String> = [
            Done::Answered(b"hunter2".to_vec()),
            Done::Unkept,
            Done::Unsettled,
            Done::Broke(b"hunter2".to_vec()),
            Done::Undone,
        ]
        .iter()
        .map(|said| format!("{said:?}"))
        .collect();
        assert_eq!(
            shown,
            [
                "Answered([REDACTED])",
                "Unkept",
                "Unsettled",
                "Broke([REDACTED])",
                "Undone"
            ]
        );
    }

    #[test]
    fn a_value_that_is_none_of_its_own_is_never_taken_over() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        let once = once(&kv, &clock);
        claimed(asked(&once));
        let all = kept(&kv);
        let [pair] = all.as_slice() else {
            panic!("one key is kept");
        };
        let whole = String::from_utf8(pair.value.clone()).unwrap();
        for value in [
            "something else".to_owned(),
            whole.replace("once 2", "once 1"),
            whole.replace("working", "asleep"),
            whole.replace("2023-", "then-"),
            whole.trim_end_matches(|kept: char| kept != '\n').to_owned(),
        ] {
            let held = done(kv.get(&pair.key)).unwrap().unwrap().versionstamp;
            done(kv.set_if(&pair.key, value.clone().into_bytes(), Some(held))).unwrap();
            clock.advance(2 * DAY);
            let refused = done(once.begin("account-7", "a", PAY)).unwrap_err();
            assert_eq!(refused.failed(), FailedKind::Foreign, "{value}");
            let swept = done(once.sweep(None, PageSize::new(9).unwrap())).unwrap();
            assert_eq!((swept.removed, swept.foreign), (0, 1), "{value}");
        }
    }

    #[test]
    fn a_source_or_a_store_that_fails_has_the_work_not_done() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        let drawn = Once::new(&kv, &clock, FakeRandom::of(vec![1; 15]), prefix());
        let refused = done(drawn.begin("account-7", "a", PAY)).unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Unavailable);
        let once = once(&kv, &clock);
        kv.fail_next(StoreError::unavailable("down"));
        assert_eq!(
            done(once.begin("account-7", "a", PAY)).unwrap_err(),
            StoreError::unavailable("down")
        );
        assert_eq!(kept(&kv), Vec::<Pair>::new());
        let claim = claimed(asked(&once));
        kv.fail_next(StoreError::unavailable("down"));
        done(once.settle(claim, Done::Answered(b"paid".to_vec()))).unwrap_err();
        clock.advance(MINUTE);
        assert_eq!(asked(&once), Begun::Unsettled);
    }

    /// What a store does with a write.
    #[derive(Clone, Copy)]
    enum Write {
        /// It takes it and its answer is lost.
        Unanswered,
        /// It fails and takes nothing.
        Failed,
        /// Another writer deletes and writes in between, so it is not taken
        /// and nothing is found.
        Lost,
    }

    /// A store whose first writes go as they are written here, and then as
    /// any store's do.
    struct Unsteady {
        kv: FakeKv,
        writes: Mutex<Vec<Write>>,
    }

    impl Kv for Unsteady {
        async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
            self.kv.get(key).await
        }

        async fn set_if(
            &self,
            key: &[String],
            value: Vec<u8>,
            expected: Option<Versionstamp>,
        ) -> Result<Option<Versionstamp>, StoreError> {
            let write = self.writes.lock().unwrap().pop();
            match write {
                None => self.kv.set_if(key, value, expected).await,
                Some(Write::Lost) => Ok(None),
                Some(Write::Failed) => Err(StoreError::unavailable("down")),
                Some(Write::Unanswered) => {
                    self.kv.set_if(key, value, expected).await?;
                    Err(StoreError::unavailable("unanswered"))
                }
            }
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

    #[test]
    fn a_write_that_was_not_answered_is_known_for_its_own() {
        let clock = StoppedClock::at(start());
        for writes in [
            vec![Write::Unanswered],
            vec![Write::Failed, Write::Lost],
            vec![Write::Unanswered, Write::Failed],
        ] {
            let writes = Mutex::new(writes);
            let kv = FakeKv::default();
            let once = once(Unsteady { kv, writes }, &clock);
            let claim = claimed(asked(&once));
            assert_eq!(under_way(asked(&once)).0, MINUTE);
            assert!(done(once.settle(claim, Done::Unkept)).unwrap());
        }
    }

    #[test]
    fn a_key_that_every_try_failed_at_is_the_store_s_failure() {
        let clock = StoppedClock::at(start());
        for (write, says) in [
            (Write::Failed, "down"),
            (
                Write::Lost,
                "every try at a key of work done once lost to another writer",
            ),
        ] {
            let writes = Mutex::new(vec![write; 3]);
            let kv = FakeKv::default();
            let once = once(Unsteady { kv, writes }, &clock);
            let refused = done(once.begin("account-7", "a", PAY)).unwrap_err();
            assert_eq!(refused, StoreError::unavailable(says));
        }
    }

    /// A store whose keys are each gone between the page that lists them and
    /// the read of their value.
    struct Emptied(FakeKv);

    impl Kv for Emptied {
        async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
            let held = self.0.get(key).await?;
            if let Some(stamped) = held {
                self.0.delete_if(key, stamped.versionstamp).await?;
            }
            Ok(None)
        }

        async fn set_if(
            &self,
            key: &[String],
            value: Vec<u8>,
            expected: Option<Versionstamp>,
        ) -> Result<Option<Versionstamp>, StoreError> {
            self.0.set_if(key, value, expected).await
        }

        async fn delete_if(
            &self,
            key: &[String],
            expected: Versionstamp,
        ) -> Result<bool, StoreError> {
            self.0.delete_if(key, expected).await
        }

        async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
            self.0.list(prefix).await
        }
    }

    #[test]
    fn a_key_another_took_away_is_none_a_sweep_removed() {
        let clock = StoppedClock::at(start());
        let once = once(Emptied(FakeKv::default()), &clock);
        claimed(asked(&once));
        clock.advance(DAY);
        let swept = done(once.sweep(None, PageSize::new(9).unwrap())).unwrap();
        assert_eq!((swept.removed, swept.foreign), (0, 0));
    }

    #[test]
    fn a_key_another_took_away_leaves_its_room() {
        let clock = StoppedClock::at(start());
        let once = once(Emptied(FakeKv::default()), &clock);
        let bounds = OnceBounds::new().attempts(NonZeroUsize::MIN);
        claimed(done(once.begin_within("account-7", "a", PAY, bounds)).unwrap());
        clock.advance(DAY);
        claimed(done(once.begin_within("account-7", "b", PAY, bounds)).unwrap());
    }

    #[test]
    fn a_sweep_takes_away_what_ended_a_page_at_a_time() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        let once = once(&kv, &clock);
        for key in ["a", "b", "c"] {
            claimed(done(once.begin("account-7", key, PAY)).unwrap());
        }
        clock.advance(DAY);
        claimed(done(once.begin("account-7", "d", PAY)).unwrap());
        let two = PageSize::new(2).unwrap();
        let first = done(once.sweep(None, two)).unwrap();
        assert!(first.next.is_some());
        let last = done(once.sweep(first.next, two)).unwrap();
        assert_eq!(last.next, None);
        assert_eq!(first.removed + last.removed, 3);
        assert_eq!(kept(&kv).len(), 1);
        let again = done(once.sweep(None, two)).unwrap();
        assert_eq!(
            again,
            Swept {
                removed: 0,
                foreign: 0,
                next: None
            }
        );
    }
}
