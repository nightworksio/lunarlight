//! A lease over the key-value store in memory, on a clock the test moves:
//! one runner holds it at a time, it is renewed and released by its holder
//! alone, once past its time it is taken over with the lapse counted, and
//! the leases of one kind of work that lapsed are found.

#[cfg(test)]
mod lease {
    use std::future::Future;
    use std::sync::Mutex;
    use std::time::Duration;

    use jiff::Timestamp;
    use lunarlight_store::{
        FailedKind, Kv, Lapsed, Lease, Leases, NoLifetime, Pair, Stamped, StoreError, Taken,
        Versionstamp,
    };
    use lunarlight_testkit::{FakeKv, StoppedClock, answered};

    const MINUTE: Duration = Duration::from_secs(60);

    fn done<F: Future>(future: F) -> F::Output {
        answered(future).unwrap()
    }

    fn start() -> Timestamp {
        Timestamp::from_second(1_700_000_000).unwrap()
    }

    fn key() -> Vec<String> {
        vec!["locks".to_owned(), "sweep".to_owned()]
    }

    fn lease<'a>(kv: &'a FakeKv, clock: &'a StoppedClock) -> Lease<&'a FakeKv, &'a StoppedClock> {
        Lease::new(kv, clock, key(), 10 * MINUTE).unwrap()
    }

    fn held(taken: Taken) -> lunarlight_store::Held {
        match taken {
            Taken::Held(held) => held,
            other => panic!("not held: {other:?}"),
        }
    }

    #[test]
    fn one_runner_holds_the_lease_until_its_time() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        let lease = lease(&kv, &clock);
        let first = held(done(lease.take("runner-1")).unwrap());
        assert_eq!(first.holder(), "runner-1");
        assert_eq!(first.until(), start() + MINUTE * 10);
        assert_eq!(first.lapses(), 0);
        assert_eq!(lease.lifetime(), 10 * MINUTE);
        clock.advance(9 * MINUTE);
        assert_eq!(
            done(lease.take("runner-2")).unwrap(),
            Taken::Busy {
                holder: "runner-1".to_owned(),
                until: first.until(),
            }
        );
        let stored = done(kv.get(&key())).unwrap().unwrap();
        assert!(stored.value.starts_with(b"lunarlight-lease 1\n"));
    }

    #[test]
    fn a_lease_past_its_time_is_taken_over_and_its_old_holder_loses_it() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        let lease = lease(&kv, &clock);
        let stale = held(done(lease.take("runner-1")).unwrap());
        clock.advance(10 * MINUTE);
        let taken = held(done(lease.take("runner-2")).unwrap());
        assert_eq!(taken.holder(), "runner-2");
        assert_eq!(taken.until(), start() + MINUTE * 20);
        assert_eq!(taken.lapses(), 1);
        assert_eq!(done(lease.renew(&stale)).unwrap(), None);
        assert!(!done(lease.release(stale)).unwrap());
        assert_eq!(
            done(lease.take("runner-1")).unwrap(),
            Taken::Busy {
                holder: "runner-2".to_owned(),
                until: taken.until(),
            }
        );
    }

    #[test]
    fn a_holder_renews_its_lease_and_asking_again_renews_it_too() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        let lease = lease(&kv, &clock);
        let first = held(done(lease.take("runner-1")).unwrap());
        clock.advance(8 * MINUTE);
        let renewed = done(lease.renew(&first)).unwrap().unwrap();
        assert_eq!(renewed.holder(), "runner-1");
        assert_eq!(renewed.until(), start() + MINUTE * 18);
        assert_eq!(
            done(lease.renew(&first)).unwrap(),
            None,
            "renewed at the versionstamp it had"
        );
        clock.advance(9 * MINUTE);
        assert!(matches!(
            done(lease.take("runner-2")).unwrap(),
            Taken::Busy { .. }
        ));
        let again = held(done(lease.take("runner-1")).unwrap());
        assert_eq!(again.until(), start() + MINUTE * 27);
        assert_eq!(done(lease.renew(&renewed)).unwrap(), None);
    }

    #[test]
    fn a_lease_past_its_time_that_nobody_took_is_renewed() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        let lease = lease(&kv, &clock);
        let first = held(done(lease.take("runner-1")).unwrap());
        clock.advance(30 * MINUTE);
        let renewed = done(lease.renew(&first)).unwrap().unwrap();
        assert_eq!(renewed.until(), start() + MINUTE * 40);
        assert_eq!(renewed.lapses(), 0, "nobody took it up");
    }

    #[test]
    fn each_lapse_is_counted_until_the_lease_is_released() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        let lease = lease(&kv, &clock);
        held(done(lease.take("runner-1")).unwrap());
        clock.advance(10 * MINUTE);
        let second = held(done(lease.take("runner-2")).unwrap());
        assert_eq!(second.lapses(), 1);
        clock.advance(5 * MINUTE);
        let renewed = done(lease.renew(&second)).unwrap().unwrap();
        assert_eq!(renewed.lapses(), 1, "a renewal keeps the count");
        let again = held(done(lease.take("runner-2")).unwrap());
        assert_eq!(again.lapses(), 1, "its holder asking again keeps the count");
        clock.advance(10 * MINUTE);
        let own = held(done(lease.take("runner-2")).unwrap());
        assert_eq!(own.lapses(), 2, "a holder that let it lapse counts too");
        assert_eq!(own.until(), start() + MINUTE * 35);
        clock.advance(10 * MINUTE);
        let third = held(done(lease.take("runner-3")).unwrap());
        assert_eq!(third.lapses(), 3);
        assert!(done(lease.release(third)).unwrap());
        let fresh = held(done(lease.take("runner-4")).unwrap());
        assert_eq!(fresh.lapses(), 0, "a release ends the count");
    }

    #[test]
    fn a_count_of_lapses_stays_at_the_most_it_can_count() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        let most = format!("lunarlight-lease 1\n{}\n{}\nrunner-1", start(), u32::MAX);
        done(kv.set_if(&key(), most.into_bytes(), None))
            .unwrap()
            .unwrap();
        let lease = lease(&kv, &clock);
        assert_eq!(
            held(done(lease.take("runner-2")).unwrap()).lapses(),
            u32::MAX
        );
    }

    fn work(name: &str) -> Vec<String> {
        vec!["jobs".to_owned(), name.to_owned()]
    }

    fn leases<'a>(kv: &'a FakeKv, clock: &'a StoppedClock) -> Leases<&'a FakeKv, &'a StoppedClock> {
        Leases::new(kv, clock, vec!["jobs".to_owned()], 10 * MINUTE).unwrap()
    }

    fn sorted(mut lapsed: Vec<Lapsed>) -> Vec<(String, String, Timestamp, u32)> {
        let mut seen: Vec<_> = lapsed
            .drain(..)
            .map(|lapsed| {
                let (work, holder) = (lapsed.work().to_owned(), lapsed.holder().to_owned());
                (work, holder, lapsed.until(), lapsed.lapses())
            })
            .collect();
        seen.sort();
        seen
    }

    #[test]
    fn the_leases_of_a_kind_of_work_are_kept_under_its_prefix() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        let leases = leases(&kv, &clock);
        let lease = leases.lease("invoice-41");
        assert_eq!(lease.lifetime(), 10 * MINUTE);
        held(done(lease.take("runner-1")).unwrap());
        let stored = done(kv.get(&work("invoice-41"))).unwrap().unwrap();
        assert!(stored.value.starts_with(b"lunarlight-lease 1\n"));
        assert!(matches!(
            done(leases.lease("invoice-41").take("runner-2")).unwrap(),
            Taken::Busy { .. }
        ));
        let shown = format!("{leases:?}");
        assert!(!shown.contains("jobs"), "{shown}");
        let lifetime = jiff::SignedDuration::from_mins(10);
        assert_eq!(shown, format!("Leases {{ lifetime: {lifetime:?}, .. }}"));
        let shown = format!("{:?}", leases.lease("invoice-41"));
        assert_eq!(shown, format!("Lease {{ lifetime: {lifetime:?}, .. }}"));
        assert_eq!(
            Leases::new(&kv, &clock, work("a"), Duration::ZERO).unwrap_err(),
            NoLifetime
        );
        assert_eq!(
            Leases::new(&kv, &clock, work("a"), Duration::MAX).unwrap_err(),
            NoLifetime
        );
    }

    #[test]
    fn the_work_whose_lease_lapsed_is_found_and_taken_up() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        let leases = leases(&kv, &clock);
        assert_eq!(done(leases.lapsed()).unwrap(), [] as [Lapsed; 0]);
        held(done(leases.lease("a").take("runner-1")).unwrap());
        clock.advance(5 * MINUTE);
        let renewed = held(done(leases.lease("b").take("runner-2")).unwrap());
        let released = held(done(leases.lease("c").take("runner-3")).unwrap());
        assert!(done(leases.lease("c").release(released)).unwrap());
        for (key, value) in [
            (work("not-a-lease"), b"a record of its own".to_vec()),
            (
                vec!["jobs".to_owned(), "d".to_owned(), "deeper".to_owned()],
                b"lunarlight-lease 1\n1970-01-01T00:00:00Z\n0\nrunner-9".to_vec(),
            ),
            (
                vec!["other".to_owned(), "e".to_owned()],
                b"lunarlight-lease 1\n1970-01-01T00:00:00Z\n0\nrunner-9".to_vec(),
            ),
        ] {
            done(kv.set_if(&key, value, None)).unwrap().unwrap();
        }
        clock.advance(5 * MINUTE);
        let a = (
            "a".to_owned(),
            "runner-1".to_owned(),
            start() + MINUTE * 10,
            1,
        );
        assert_eq!(
            sorted(done(leases.lapsed()).unwrap()),
            std::slice::from_ref(&a)
        );
        clock.advance(5 * MINUTE);
        let b = ("b".to_owned(), "runner-2".to_owned(), renewed.until(), 1);
        assert_eq!(sorted(done(leases.lapsed()).unwrap()), [a, b]);
        let taken = held(done(leases.lease("a").take("runner-4")).unwrap());
        assert_eq!(taken.lapses(), 1);
        clock.advance(10 * MINUTE);
        let found = sorted(done(leases.lapsed()).unwrap());
        assert_eq!(found[0].3, 2, "taken up and lapsed again: {found:?}");
        kv.fail_next(StoreError::unavailable("gone"));
        assert!(done(leases.lapsed()).is_err());
    }

    #[test]
    fn a_released_lease_is_taken_at_once_and_released_once() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        let lease = lease(&kv, &clock);
        let first = held(done(lease.take("runner-1")).unwrap());
        assert!(done(lease.release(first.clone())).unwrap());
        assert_eq!(done(kv.get(&key())).unwrap(), None);
        assert!(!done(lease.release(first.clone())).unwrap());
        assert_eq!(done(lease.renew(&first)).unwrap(), None);
        let next = held(done(lease.take("runner-2")).unwrap());
        assert_eq!(next.holder(), "runner-2");
    }

    #[test]
    fn a_key_that_holds_no_lease_is_never_taken_over() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        done(kv.set_if(&key(), b"a record of its own".to_vec(), None))
            .unwrap()
            .unwrap();
        let lease = lease(&kv, &clock);
        clock.advance(1000 * MINUTE);
        assert_eq!(done(lease.take("runner-1")).unwrap(), Taken::Foreign);
        assert_eq!(
            done(kv.get(&key())).unwrap().unwrap().value,
            b"a record of its own"
        );
    }

    /// A store in memory where another runner writes the lease's key
    /// between a runner's read and its write, once.
    struct Raced {
        kv: FakeKv,
        raced: Mutex<bool>,
    }

    impl Kv for Raced {
        async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
            self.kv.get(key).await
        }

        async fn set_if(
            &self,
            key: &[String],
            value: Vec<u8>,
            expected: Option<Versionstamp>,
        ) -> Result<Option<Versionstamp>, StoreError> {
            let first = std::mem::replace(&mut *self.raced.lock().unwrap(), true);
            if !first {
                let current = self.kv.get(key).await?.map(|stamped| stamped.versionstamp);
                let other = b"lunarlight-lease 1\n2100-01-01T00:00:00Z\n0\nother".to_vec();
                self.kv.set_if(key, other, current).await?;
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

    #[test]
    fn of_runners_that_ask_at_once_one_holds_the_lease() {
        let clock = StoppedClock::at(start());
        let raced = Raced {
            kv: FakeKv::default(),
            raced: Mutex::new(false),
        };
        let lease = Lease::new(&raced, &clock, key(), 10 * MINUTE).unwrap();
        assert_eq!(done(lease.take("runner-1")).unwrap(), Taken::Lost);
        assert!(matches!(
            done(lease.take("runner-1")).unwrap(),
            Taken::Busy { holder, .. } if holder == "other"
        ));

        let stale = Raced {
            kv: FakeKv::default(),
            raced: Mutex::new(true),
        };
        let lease = Lease::new(&stale, &clock, key(), 10 * MINUTE).unwrap();
        let first = held(done(lease.take("runner-1")).unwrap());
        clock.advance(11 * MINUTE);
        *stale.raced.lock().unwrap() = false;
        assert_eq!(
            done(lease.take("runner-2")).unwrap(),
            Taken::Lost,
            "taken over by another first"
        );
        assert_eq!(done(lease.renew(&first)).unwrap(), None);
    }

    #[test]
    fn a_store_that_fails_fails_the_lease() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        let lease = lease(&kv, &clock);
        kv.fail_next(StoreError::unavailable("gone"));
        let failed = done(lease.take("runner-1")).unwrap_err();
        assert_eq!(failed.failed(), FailedKind::Unavailable);
        let first = held(done(lease.take("runner-1")).unwrap());
        kv.fail_next(StoreError::unavailable("gone"));
        assert!(done(lease.renew(&first)).is_err());
        kv.fail_next(StoreError::unavailable("gone"));
        assert!(done(lease.release(first)).is_err());
    }

    #[test]
    fn a_lease_holds_for_some_time_and_not_past_the_clock_s_end() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        assert_eq!(
            Lease::new(&kv, &clock, key(), Duration::ZERO).unwrap_err(),
            NoLifetime
        );
        assert_eq!(
            Lease::new(&kv, &clock, key(), Duration::MAX).unwrap_err(),
            NoLifetime
        );
        let long = Lease::new(&kv, &clock, key(), Duration::from_hours(400 * 365 * 24)).unwrap();
        clock.set(Timestamp::MAX);
        let refused = done(long.take("runner-1")).unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Refused);
        assert_eq!(done(kv.get(&key())).unwrap(), None, "nothing was written");
        let shown = format!("{long:?}");
        assert!(!shown.contains("sweep"), "{shown}");
    }
}
