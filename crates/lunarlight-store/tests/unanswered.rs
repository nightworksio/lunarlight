//! Limits over a store that does not answer a write it may have kept: what is
//! counted twice, what is given back once, and which refusal is told that it was
//! the first.

#[cfg(test)]
mod limits;

#[cfg(test)]
mod unanswered {
    use std::sync::Mutex;

    use lunarlight_store::{
        Attempts, Kv, Limit, Limiter, Pair, Rate, Stamped, StoreError, Versionstamp,
    };
    use lunarlight_testkit::{FakeKv, StoppedClock};

    use crate::limits::{
        MINUTE, SECOND, admit, done, five, kept, key, minute, pair, prefix, start,
    };

    /// Neither isolate's count is lost: the store did not keep the first, and
    /// the second wrote what the first would have.
    #[test]
    fn a_count_whose_answer_was_lost_lets_no_more_through() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        for (limit, other) in [
            (pair(), r#"{"full_at_ms":1800000001000}"#),
            (
                minute(),
                r#"{"start_ms":1800000000000,"count":1,"refused":false}"#,
            ),
        ] {
            let unheard = Unheard::at(&kv, 0, false, Some(other));
            let limiter = Limiter::new(&unheard, &clock, prefix());
            assert!(admit(&limiter, &[(&limit, "a")]).admitted());
            let limiter = Limiter::new(&kv, &clock, prefix());
            assert!(!admit(&limiter, &[(&limit, "a")]).admitted());
            // One that was kept is counted twice at most.
            let unheard = Unheard::at(&kv, 0, true, None);
            let limiter = Limiter::new(&unheard, &clock, prefix());
            assert!(admit(&limiter, &[(&limit, "b")]).admitted());
            let limiter = Limiter::new(&kv, &clock, prefix());
            assert!(!admit(&limiter, &[(&limit, "b")]).admitted());
        }
    }

    #[test]
    fn what_was_given_back_without_an_answer_is_not_given_back_again() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        let (five, one) = (five(), Limit::new("one", Rate::every(SECOND)));
        let limiter = Limiter::new(&kv, &clock, prefix());
        assert!(admit(&limiter, &[(&five, "everyone")]).admitted());
        assert!(admit(&limiter, &[(&one, "a")]).admitted());
        // It takes a second of `five`, is refused by `one` and gives it back,
        // which the store keeps, and another isolate takes one meanwhile.
        let two = r#"{"full_at_ms":1800000002000}"#;
        let unheard = Unheard::at(&kv, 1, true, Some(two));
        let limiter = Limiter::new(&unheard, &clock, prefix());
        assert!(!admit(&limiter, &[(&five, "everyone"), (&one, "a")]).admitted());
        assert_eq!(kept(&kv, &key("five", "everyone")).as_deref(), Some(two));
    }

    #[test]
    fn a_first_refusal_marked_without_an_answer_is_told_so() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        let minute = minute();
        let limiter = Limiter::new(&kv, &clock, prefix());
        for _ in 0..2 {
            assert!(admit(&limiter, &[(&minute, "a")]).admitted());
        }
        let unheard = Unheard::at(&kv, 0, true, None);
        let refused = admit(&Limiter::new(&unheard, &clock, prefix()), &[(&minute, "a")]);
        assert!(!refused.admitted() && refused.first());
        let again = admit(&limiter, &[(&minute, "a")]);
        assert!(!again.admitted() && !again.first());
    }

    #[test]
    fn a_count_and_a_sweep_that_go_unanswered_are_unsettled() {
        let (kv, clock) = (FakeKv::default(), StoppedClock::at(start()));
        let pair = pair();
        let limiter = Limiter::new(&kv, &clock, prefix());
        assert!(admit(&limiter, &[(&pair, "a")]).admitted());
        let unheard = Unheard::at(&kv, 0, true, None);
        let once = Attempts::new(1).unwrap();
        let limiter = Limiter::new(&unheard, &clock, prefix()).trying(once);
        clock.advance(MINUTE);
        let failed = done(limiter.sweep(&pair)).unwrap_err();
        assert_eq!(failed.kind(), "unsettled");
        assert_eq!(kept(&kv, &key("pair", "a")), None);
        let never = Unheard {
            always: true,
            ..Unheard::at(&kv, 0, false, None)
        };
        let limiter = Limiter::new(&never, &clock, prefix());
        let failed = done(limiter.admit(&[(&pair, "a")], 1)).unwrap_err();
        assert_eq!(failed.kind(), "unsettled");
    }

    /// A store that does not answer one write, the one numbered `at` with the
    /// first being 0, nor any removal: it keeps the write where `kept` says so,
    /// and then another isolate writes `other`.
    struct Unheard<'a> {
        kv: &'a FakeKv,
        writes: Mutex<usize>,
        at: usize,
        always: bool,
        kept: bool,
        other: Option<&'static str>,
    }

    impl<'a> Unheard<'a> {
        const fn at(kv: &'a FakeKv, at: usize, kept: bool, other: Option<&'static str>) -> Self {
            Self {
                kv,
                writes: Mutex::new(0),
                at,
                always: false,
                kept,
                other,
            }
        }

        /// Whether the write asked for now is one it does not answer.
        fn unheard(&self) -> bool {
            let mut writes = self.writes.lock().unwrap();
            let write = *writes;
            *writes += 1;
            self.always || write == self.at
        }
    }

    impl Kv for Unheard<'_> {
        async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
            self.kv.get(key).await
        }

        async fn set_if(
            &self,
            key: &[String],
            value: Vec<u8>,
            expected: Option<Versionstamp>,
        ) -> Result<Option<Versionstamp>, StoreError> {
            if !self.unheard() {
                return self.kv.set_if(key, value, expected).await;
            }
            if self.kept {
                self.kv.set_if(key, value, expected).await?;
            }
            if let Some(other) = self.other {
                let there = self.kv.get(key).await?.map(|stamped| stamped.versionstamp);
                self.kv.set_if(key, other.into(), there).await?;
            }
            Err(StoreError::unavailable("no answer"))
        }

        async fn delete_if(
            &self,
            key: &[String],
            expected: Versionstamp,
        ) -> Result<bool, StoreError> {
            self.kv.delete_if(key, expected).await?;
            Err(StoreError::unavailable("no answer"))
        }

        async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
            self.kv.list(prefix).await
        }
    }
}
