//! What asks for no current store, over one whose reads lag behind its writes:
//! however late a read is, one runner holds a lease, a limit lets no more
//! through, work is done once and a key is made once, as each is decided by a
//! write the store holds to what is there.

#[cfg(test)]
mod lagging {
    use std::future::Future;
    use std::time::Duration;

    use lunarlight_store::{Begun, Done, Kv, Lease, Limit, Limiter, Once, Rate, StoreError, Taken};
    use lunarlight_testkit::{FakeRandom, LaggingKv, StoppedClock, answered};

    /// How many reads are late: one, some, and more than anything tries again.
    const LATE: [usize; 3] = [1, 2, 100];

    const MINUTE: Duration = Duration::from_secs(60);

    /// A store for each of [`LATE`], whose late reads come first or by turns
    /// with others.
    fn stores() -> impl Iterator<Item = (usize, LaggingKv)> {
        LATE.into_iter()
            .flat_map(|late| [LaggingKv::new(late), LaggingKv::by_turns(late)].map(|kv| (late, kv)))
    }

    fn done<F: Future>(future: F) -> F::Output {
        answered(future).unwrap()
    }

    fn at(name: &str) -> Vec<String> {
        vec![name.to_owned()]
    }

    #[test]
    fn one_runner_holds_a_lease() {
        for (late, kv) in stores() {
            let clock = StoppedClock::default();
            let lease = Lease::new(&kv, &clock, at("lease"), MINUTE).unwrap();
            let Taken::Held(held) = done(lease.take("runner-1")).unwrap() else {
                panic!("nobody held it");
            };
            for _ in 0..4 {
                let other = done(lease.take("runner-2")).unwrap();
                assert!(!matches!(other, Taken::Held(_)), "{late}: {other:?}");
            }
            assert!(done(lease.renew(&held)).unwrap().is_some(), "{late}");
        }
    }

    /// The runner stopped, and two others find its lease past its time.
    #[test]
    fn a_lease_that_lapsed_is_taken_over_by_one() {
        for (late, kv) in stores() {
            let clock = StoppedClock::default();
            let lease = Lease::new(&kv, &clock, at("lease"), MINUTE).unwrap();
            assert!(matches!(
                done(lease.take("runner-1")).unwrap(),
                Taken::Held(_)
            ));
            clock.advance(MINUTE);
            let others = ["runner-2", "runner-3"].into_iter().cycle().take(8);
            let held: Vec<&str> = others
                .filter(|other| matches!(done(lease.take(other)).unwrap(), Taken::Held(_)))
                .collect();
            let first = held.first().copied();
            assert!(
                held.iter().all(|other| Some(*other) == first),
                "{late}: {held:?}"
            );
        }
    }

    #[test]
    fn a_limit_lets_no_more_through() {
        let once = Limit::new("once", Rate::every(MINUTE).burst(1));
        for (late, kv) in stores() {
            let clock = StoppedClock::default();
            let limiter = Limiter::new(&kv, &clock, at("limits"));
            let chain = [(&once, "192.0.2.7")];
            assert!(done(limiter.admit(&chain, 1)).unwrap().admitted());
            for _ in 0..4 {
                let again = done(limiter.admit(&chain, 1));
                assert!(!again.is_ok_and(|verdict| verdict.admitted()), "{late}");
            }
        }
    }

    #[test]
    fn work_asked_for_twice_is_done_once() {
        for (late, kv) in stores() {
            let clock = StoppedClock::default();
            let once = Once::new(&kv, &clock, FakeRandom::seeded(1), at("once"));
            let ask = || done(once.begin("account-7", "a", &[b"5 EUR"]));
            let Ok(Begun::First(claim)) = ask() else {
                panic!("nobody asked before");
            };
            let again = |asked: Result<Begun, StoreError>| {
                assert!(!matches!(asked, Ok(Begun::First(_))), "{late}");
            };
            (0..4).for_each(|_| again(ask()));
            assert!(done(once.settle(claim, Done::Answered(b"paid".to_vec()))).unwrap());
            (0..4).for_each(|_| again(ask()));
        }
    }

    /// Whoever began it stopped, and nobody can tell whether it was done.
    #[test]
    fn work_whose_runner_stopped_is_not_done_again() {
        for (late, kv) in stores() {
            let clock = StoppedClock::default();
            let once = Once::new(&kv, &clock, FakeRandom::seeded(1), at("once"));
            let ask = || done(once.begin("account-7", "a", &[b"5 EUR"]));
            assert!(matches!(ask(), Ok(Begun::First(_))), "{late}");
            clock.advance(MINUTE);
            for _ in 0..4 {
                assert!(!matches!(ask(), Ok(Begun::First(_))), "{late}");
            }
        }
    }

    /// As a token that is spent once is written.
    #[test]
    fn a_key_is_made_once() {
        for (late, kv) in stores() {
            let spent = || done(kv.set_if(&at("spent"), Vec::new(), None)).unwrap();
            assert!(spent().is_some(), "{late}");
            assert!(spent().is_none(), "{late}");
        }
    }
}
