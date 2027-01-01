//! Typed records over the key-value store in memory, and over one that
//! another writer reaches between a read and a write, that loses its answer,
//! and that fails.

#[cfg(test)]
mod records {
    use std::collections::VecDeque;
    use std::future::Future;
    use std::sync::Mutex;

    use lunarlight_store::{
        Attempts, Change, Kv, Listed, Pair, Record, RecordError, Records, Stamped, StoreError,
        Unfit, Versionstamp,
    };
    use lunarlight_testkit::{FakeKv, answered, sendable};

    /// What `future` answers: every store here answers at once.
    fn done<F: Future>(future: F) -> F::Output {
        answered(future).unwrap()
    }

    fn key() -> Vec<String> {
        vec!["counters".to_owned(), "visits".to_owned()]
    }

    /// A number kept as its decimal digits, and only up to 99.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct Count(u64);

    impl Record for Count {
        fn to_bytes(&self) -> Result<Vec<u8>, Unfit> {
            if self.0 > 99 {
                return Err(Unfit::new("a count has two digits at most"));
            }
            Ok(self.0.to_string().into_bytes())
        }

        fn from_bytes(bytes: &[u8]) -> Result<Self, Unfit> {
            std::str::from_utf8(bytes)
                .ok()
                .and_then(|digits| digits.parse().ok())
                .map(Self)
                .ok_or_else(|| Unfit::new("a count is written in digits"))
        }
    }

    fn unreadable() -> RecordError {
        RecordError::Unreadable {
            place: 0,
            unfit: Unfit::new("a count is written in digits"),
        }
    }

    fn unwritable() -> RecordError {
        RecordError::Unwritable {
            place: 0,
            unfit: Unfit::new("a count has two digits at most"),
        }
    }

    /// What a change fails as that the store may have kept or not.
    fn unsettled() -> RecordError {
        RecordError::Unsettled(away())
    }

    fn away() -> StoreError {
        StoreError::unavailable("the test took it away")
    }

    /// What the store does with the next call it is asked.
    enum Next {
        /// Answers it as it is.
        Pass,
        /// Lets another writer put this value at the key first.
        Race(&'static [u8]),
        /// Lets another writer clear the key first.
        Cleared,
        /// Does what it is asked, and loses the answer.
        Lose,
        /// Does nothing, and fails.
        Fail(StoreError),
    }

    /// A store in memory that follows a script, one step for each call, and
    /// notes the calls. Past the end of the script it answers as it is.
    #[derive(Default)]
    struct Scripted {
        kv: FakeKv,
        script: Mutex<VecDeque<Next>>,
        calls: Mutex<Vec<&'static str>>,
    }

    impl Scripted {
        fn of(script: impl IntoIterator<Item = Next>) -> Self {
            Self {
                script: Mutex::new(script.into_iter().collect()),
                ..Self::default()
            }
        }

        /// A store whose every write another writer comes before.
        fn contended() -> Self {
            Self::of((0..40).map(|call| {
                if call % 2 == 0 {
                    Next::Pass
                } else {
                    Next::Race(b"50")
                }
            }))
        }

        fn calls(&self) -> Vec<&'static str> {
            std::mem::take(&mut *self.calls.lock().unwrap())
        }

        fn holds(&self, key: &[String]) -> Option<Vec<u8>> {
            done(self.kv.get(key)).unwrap().map(|held| held.value)
        }

        /// Notes `call`, lets the other writer in where the script says so, and
        /// answers what `asked` answers, unless the script loses it.
        async fn step<T>(
            &self,
            call: &'static str,
            key: &[String],
            asked: impl Future<Output = Result<T, StoreError>>,
        ) -> Result<T, StoreError> {
            self.calls.lock().unwrap().push(call);
            let next = self.script.lock().unwrap().pop_front();
            match next.unwrap_or(Next::Pass) {
                Next::Pass => asked.await,
                Next::Race(value) => {
                    let held = self.kv.get(key).await?.map(|held| held.versionstamp);
                    self.kv.set_if(key, value.to_vec(), held).await?;
                    asked.await
                }
                Next::Cleared => {
                    let held = self.kv.get(key).await?.unwrap().versionstamp;
                    self.kv.delete_if(key, held).await?;
                    asked.await
                }
                Next::Lose => asked.await.and(Err(away())),
                Next::Fail(error) => Err(error),
            }
        }
    }

    impl Kv for Scripted {
        async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
            self.step("get", key, self.kv.get(key)).await
        }

        async fn set_if(
            &self,
            key: &[String],
            value: Vec<u8>,
            expected: Option<Versionstamp>,
        ) -> Result<Option<Versionstamp>, StoreError> {
            self.step("set", key, self.kv.set_if(key, value, expected))
                .await
        }

        async fn delete_if(
            &self,
            key: &[String],
            expected: Versionstamp,
        ) -> Result<bool, StoreError> {
            self.step("delete", key, self.kv.delete_if(key, expected))
                .await
        }

        async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
            self.step("list", prefix, self.kv.list(prefix)).await
        }
    }

    /// Records in a store that follows `script`.
    fn scripted(script: impl IntoIterator<Item = Next>) -> Records<Scripted> {
        Records::new(Scripted::of(script))
    }

    /// Records in a store that holds `count` and then follows `script`.
    fn holding(count: u64, script: impl IntoIterator<Item = Next>) -> Records<Scripted> {
        let records = scripted(script);
        done(
            records
                .kv()
                .kv
                .set_if(&key(), Count(count).to_bytes().unwrap(), None),
        )
        .unwrap();
        records
    }

    /// One more than the count that was read, or one.
    fn one_more(held: Option<Count>) -> Change<Count> {
        Change::Keep(Count(held.map_or(1, |Count(count)| count + 1)))
    }

    #[test]
    fn a_record_is_read_back_as_its_type_and_kept_as_its_bytes() {
        let records = Records::new(FakeKv::default());
        assert_eq!(done(records.get::<Count>(&key())), Ok(None));
        assert_eq!(done(sendable(records.keep(&key(), &Count(7)))), Ok(()));
        assert_eq!(done(sendable(records.get(&key()))), Ok(Some(Count(7))));
        let held = done(records.kv().get(&key())).unwrap().unwrap();
        assert_eq!(held.value, b"7");
    }

    #[test]
    fn what_is_not_a_record_of_the_type_is_unreadable_and_stays() {
        let records = scripted([]);
        assert_eq!(done(records.keep(&key(), &"seven".to_owned())), Ok(()));
        assert_eq!(done(records.get::<Count>(&key())), Err(unreadable()));
        let mut asked = 0;
        let updated = done(records.update(&key(), |held: Option<Count>| {
            asked += 1;
            one_more(held)
        }));
        assert_eq!(updated, Err(unreadable()));
        assert_eq!(asked, 0, "there is no record to hand over");
        assert_eq!(records.kv().holds(&key()), Some(b"seven".to_vec()));
    }

    #[test]
    fn keeping_replaces_whatever_is_there() {
        let records = scripted([]);
        assert_eq!(done(records.keep(&key(), &"seven".to_owned())), Ok(()));
        assert_eq!(records.kv().calls(), ["get", "set"]);
        assert_eq!(done(records.keep(&key(), &Count(8))), Ok(()));
        assert_eq!(records.kv().holds(&key()), Some(b"8".to_vec()));
    }

    #[test]
    fn adding_writes_only_where_there_is_nothing() {
        let records = scripted([]);
        assert_eq!(done(sendable(records.add(&key(), &Count(1)))), Ok(true));
        assert_eq!(records.kv().calls(), ["get", "set"]);
        assert_eq!(done(records.add(&key(), &Count(2))), Ok(false));
        assert_eq!(records.kv().calls(), ["get"], "nothing is written");
        assert_eq!(done(records.get(&key())), Ok(Some(Count(1))));
    }

    #[test]
    fn of_two_that_add_the_one_that_comes_second_leaves_the_first() {
        let records = scripted([Next::Pass, Next::Race(b"9")]);
        assert_eq!(done(records.add(&key(), &Count(1))), Ok(false));
        assert_eq!(records.kv().calls(), ["get", "set", "get"]);
        assert_eq!(done(records.get(&key())), Ok(Some(Count(9))));
    }

    #[test]
    fn removing_clears_the_key_and_says_whether_anything_was_there() {
        let records = holding(1, []);
        assert_eq!(done(sendable(records.remove(&key()))), Ok(true));
        assert_eq!(records.kv().calls(), ["get", "delete"]);
        assert_eq!(records.kv().holds(&key()), None);
        assert_eq!(done(records.remove(&key())), Ok(false));
        assert_eq!(records.kv().calls(), ["get"], "there is nothing to delete");
    }

    #[test]
    fn what_no_program_can_read_is_removed_all_the_same() {
        let records = scripted([]);
        done(records.keep(&key(), &vec![0xff_u8, 0xfe])).unwrap();
        assert_eq!(done(records.remove(&key())), Ok(true));
        assert_eq!(records.kv().holds(&key()), None);
    }

    #[test]
    fn an_update_is_handed_what_is_there_and_answers_what_it_made_of_it() {
        let records = scripted([]);
        assert_eq!(
            done(sendable(records.update(&key(), one_more))),
            Ok(Change::Keep(Count(1)))
        );
        assert_eq!(
            done(records.update(&key(), one_more)),
            Ok(Change::Keep(Count(2)))
        );
        assert_eq!(done(records.get(&key())), Ok(Some(Count(2))));
        records.kv().calls();

        let before = done(records.kv().kv.get(&key())).unwrap();
        let left = done(records.update(&key(), |held: Option<Count>| {
            assert_eq!(held, Some(Count(2)));
            Change::Leave
        }));
        assert_eq!(left, Ok(Change::Leave));
        assert_eq!(records.kv().calls(), ["get"], "nothing is written");
        assert_eq!(done(records.kv().kv.get(&key())).unwrap(), before);

        let removed = done(records.update(&key(), |_: Option<Count>| Change::Remove));
        assert_eq!(removed, Ok(Change::Remove));
        assert_eq!(records.kv().calls(), ["get", "delete"]);
        assert_eq!(records.kv().holds(&key()), None);

        let removed = done(records.update(&key(), |held: Option<Count>| {
            assert_eq!(held, None);
            Change::Remove
        }));
        assert_eq!(removed, Ok(Change::Remove));
        assert_eq!(records.kv().calls(), ["get"], "there is nothing to delete");
    }

    #[test]
    fn a_write_between_the_read_and_the_write_is_read_and_built_on() {
        let records = holding(1, [Next::Pass, Next::Race(b"10")]);
        let mut handed = Vec::new();
        let updated = done(records.update(&key(), |held: Option<Count>| {
            handed.push(held);
            one_more(held)
        }));
        assert_eq!(updated, Ok(Change::Keep(Count(11))));
        assert_eq!(handed, [Some(Count(1)), Some(Count(10))]);
        assert_eq!(records.kv().calls(), ["get", "set", "get", "set"]);
        assert_eq!(done(records.get(&key())), Ok(Some(Count(11))));
    }

    #[test]
    fn a_record_another_writer_cleared_is_built_from_nothing() {
        let records = holding(5, [Next::Pass, Next::Cleared]);
        assert_eq!(
            done(records.update(&key(), one_more)),
            Ok(Change::Keep(Count(1)))
        );
        assert_eq!(done(records.get(&key())), Ok(Some(Count(1))));
    }

    #[test]
    fn a_removal_that_another_writer_came_before_removes_what_that_one_wrote() {
        let records = holding(1, [Next::Pass, Next::Race(b"10")]);
        assert_eq!(done(records.remove(&key())), Ok(true));
        assert_eq!(records.kv().calls(), ["get", "delete", "get", "delete"]);
        assert_eq!(records.kv().holds(&key()), None);
    }

    #[test]
    fn a_change_is_tried_as_often_as_it_is_told_and_then_fails_as_contended() {
        let records = Records::new(Scripted::contended());
        let mut asked = 0;
        let updated = done(records.update(&key(), |held: Option<Count>| {
            asked += 1;
            one_more(held)
        }));
        let contended = |attempts| RecordError::Contended { attempts };
        assert_eq!(updated, Err(contended(Attempts::DEFAULT)));
        assert_eq!(asked, 3);
        assert_eq!(
            records.kv().calls(),
            ["get", "set", "get", "set", "get", "set"]
        );
        assert_eq!(
            records.kv().holds(&key()),
            Some(b"50".to_vec()),
            "the record holds what the other writer put there"
        );

        let once = Attempts::new(1).unwrap();
        let records = Records::new(Scripted::contended()).trying(once);
        assert_eq!(done(records.keep(&key(), &Count(1))), Err(contended(once)));
        assert_eq!(records.kv().calls(), ["get", "set"]);

        let twice = Attempts::new(2).unwrap();
        let records = Records::new(Scripted::contended()).trying(twice);
        done(records.kv().kv.set_if(&key(), b"1".to_vec(), None)).unwrap();
        assert_eq!(done(records.remove(&key())), Err(contended(twice)));
        assert_eq!(records.kv().calls(), ["get", "delete", "get", "delete"]);
    }

    #[test]
    fn the_last_try_counts() {
        let lost_twice = || [Next::Pass, Next::Race(b"10"), Next::Pass, Next::Race(b"20")];
        let records = scripted(lost_twice());
        assert_eq!(
            done(records.update(&key(), one_more)),
            Ok(Change::Keep(Count(21)))
        );
        let records = scripted(lost_twice()).trying(Attempts::new(2).unwrap());
        assert_eq!(
            done(records.update(&key(), one_more)),
            Err(RecordError::Contended {
                attempts: Attempts::new(2).unwrap()
            })
        );
    }

    #[test]
    fn a_change_whose_answer_was_lost_is_not_made_again_and_said_to_be_unsettled() {
        let records = holding(1, [Next::Pass, Next::Lose]);
        let mut asked = 0;
        let updated = done(records.update(&key(), |held: Option<Count>| {
            asked += 1;
            one_more(held)
        }));
        assert_eq!(updated, Err(unsettled()));
        assert_eq!(asked, 1);
        assert_eq!(records.kv().calls(), ["get", "set", "get"]);
        assert_eq!(done(records.get(&key())), Ok(Some(Count(2))));
    }

    /// The first counted, its answer was lost, and the second counted on.
    #[test]
    fn a_change_beneath_another_writer_s_is_not_made_twice() {
        let records = holding(1, [Next::Pass, Next::Lose, Next::Race(b"3")]);
        assert_eq!(done(records.update(&key(), one_more)), Err(unsettled()));
        assert_eq!(records.kv().holds(&key()), Some(b"3".to_vec()));
    }

    /// The first did not count, and the second wrote what the first would have.
    #[test]
    fn a_change_another_writer_made_alike_is_not_taken_for_one_s_own() {
        let records = holding(1, [Next::Pass, Next::Fail(away()), Next::Race(b"2")]);
        assert_eq!(done(records.update(&key(), one_more)), Err(unsettled()));
        assert_eq!(records.kv().holds(&key()), Some(b"2".to_vec()));
    }

    /// The first made the record, and the second took it away.
    #[test]
    fn a_record_that_was_made_and_taken_away_is_not_made_again() {
        let made = || scripted([Next::Pass, Next::Lose, Next::Cleared]);
        let records = made();
        assert_eq!(done(records.add(&key(), &Count(1))), Err(unsettled()));
        assert_eq!(records.kv().holds(&key()), None);
        let records = made();
        assert_eq!(done(records.update(&key(), one_more)), Err(unsettled()));
        assert_eq!(records.kv().holds(&key()), None);
    }

    /// What is asked for is that the key holds the record, and it does.
    #[test]
    fn a_record_kept_without_an_answer_is_kept_where_the_key_holds_it() {
        for script in [
            [Next::Pass, Next::Lose, Next::Pass],
            [Next::Pass, Next::Fail(away()), Next::Race(b"3")],
        ] {
            let records = holding(1, script);
            assert_eq!(done(records.keep(&key(), &Count(3))), Ok(()));
            assert_eq!(records.kv().calls(), ["get", "set", "get", "get"]);
        }
        let records = holding(1, [Next::Pass, Next::Lose, Next::Race(b"7")]);
        assert_eq!(done(records.keep(&key(), &Count(3))), Err(unsettled()));
        assert_eq!(records.kv().holds(&key()), Some(b"7".to_vec()));
    }

    #[test]
    fn a_removal_whose_answer_was_lost_may_be_another_s() {
        let records = holding(1, [Next::Pass, Next::Lose]);
        assert_eq!(done(records.remove(&key())), Err(unsettled()));
        assert_eq!(records.kv().calls(), ["get", "delete", "get"]);
        assert_eq!(records.kv().holds(&key()), None);
    }

    #[test]
    fn a_write_the_store_did_not_take_is_sent_again() {
        let records = holding(1, [Next::Pass, Next::Fail(away())]);
        let mut asked = 0;
        let updated = done(records.update(&key(), |held: Option<Count>| {
            asked += 1;
            one_more(held)
        }));
        assert_eq!(updated, Ok(Change::Keep(Count(2))));
        assert_eq!(asked, 2);
        assert_eq!(records.kv().calls(), ["get", "set", "get", "set"]);
        assert_eq!(done(records.get(&key())), Ok(Some(Count(2))));

        // A key that holds nothing says nothing of who left it so.
        let records = scripted([Next::Pass, Next::Fail(away())]);
        assert_eq!(done(records.add(&key(), &Count(1))), Err(unsettled()));
        assert_eq!(records.kv().calls(), ["get", "set", "get"]);

        let records = holding(1, [Next::Pass, Next::Fail(away())]);
        assert_eq!(done(records.remove(&key())), Ok(true));
        assert_eq!(records.kv().calls(), ["get", "delete", "get", "delete"]);
        assert_eq!(records.kv().holds(&key()), None);
    }

    /// Nothing is written again that would keep the first out, so it may
    /// still land, whatever the record was left as.
    #[test]
    fn a_change_of_mind_after_a_write_went_unanswered_is_unsettled() {
        for (second, calls) in [
            (Change::Leave, &["get", "set", "get"][..]),
            (Change::Keep(Count(100)), &["get", "set", "get"]),
            (Change::Remove, &["get", "set", "get", "delete"]),
        ] {
            let removes = second == Change::Remove;
            let records = holding(1, [Next::Pass, Next::Fail(away())]);
            let mut asked = 0;
            let updated = done(records.update(&key(), |held: Option<Count>| {
                asked += 1;
                if asked == 1 { one_more(held) } else { second }
            }));
            assert_eq!(asked, 2);
            assert_eq!(records.kv().calls(), calls);
            if removes {
                // A removal at the same versionstamp does keep it out.
                assert_eq!(updated, Ok(Change::Remove));
            } else {
                assert_eq!(updated, Err(unsettled()));
            }
        }
        // So may it where the write made again is refused.
        let refused = StoreError::refused("the value is more than the store holds");
        let script = [
            Next::Pass,
            Next::Fail(away()),
            Next::Pass,
            Next::Fail(refused),
        ];
        let records = holding(1, script);
        assert_eq!(done(records.update(&key(), one_more)), Err(unsettled()));
    }

    #[test]
    fn a_write_made_again_that_loses_is_unsettled() {
        // Read back unchanged, made again, and beaten by a write that may be
        // the first one landing late: the change is not asked for again.
        let records = holding(
            1,
            [Next::Pass, Next::Fail(away()), Next::Pass, Next::Race(b"2")],
        );
        let mut asked = 0;
        let updated = done(records.update(&key(), |held: Option<Count>| {
            asked += 1;
            one_more(held)
        }));
        assert_eq!(updated, Err(unsettled()));
        assert_eq!(asked, 2);
        assert_eq!(records.kv().calls(), ["get", "set", "get", "set"]);
        assert_eq!(records.kv().holds(&key()), Some(b"2".to_vec()));

        let records = holding(
            1,
            [Next::Pass, Next::Fail(away()), Next::Pass, Next::Cleared],
        );
        assert_eq!(done(records.remove(&key())), Err(unsettled()));
        assert_eq!(records.kv().calls(), ["get", "delete", "get", "delete"]);

        let records = holding(
            1,
            [Next::Pass, Next::Fail(away()), Next::Pass, Next::Race(b"7")],
        );
        assert_eq!(done(records.keep(&key(), &Count(3))), Err(unsettled()));
    }

    #[test]
    fn a_write_made_again_that_loses_on_its_last_try_is_unsettled() {
        let records = holding(
            1,
            [Next::Pass, Next::Fail(away()), Next::Pass, Next::Race(b"2")],
        )
        .trying(Attempts::new(2).unwrap());
        assert_eq!(done(records.update(&key(), one_more)), Err(unsettled()));
    }

    #[test]
    fn a_write_that_cannot_be_read_back_is_unsettled() {
        let unread = StoreError::unavailable("the read back failed");
        let records = holding(1, [Next::Pass, Next::Lose, Next::Fail(unread)]);
        assert_eq!(done(records.update(&key(), one_more)), Err(unsettled()));
        assert_eq!(records.kv().calls(), ["get", "set", "get"]);
    }

    #[test]
    fn a_write_the_store_did_not_answer_on_the_last_try_is_unsettled() {
        let records =
            holding(1, [Next::Pass, Next::Fail(away())]).trying(Attempts::new(1).unwrap());
        assert_eq!(done(records.update(&key(), one_more)), Err(unsettled()));
        assert_eq!(records.kv().calls(), ["get", "set"]);
    }

    #[test]
    fn a_write_the_store_refuses_is_not_sent_again() {
        let refused = StoreError::refused("the value is more than the store holds");
        let records = scripted([Next::Pass, Next::Fail(refused.clone())]);
        assert_eq!(
            done(records.keep(&key(), &Count(1))),
            Err(RecordError::Store(refused))
        );
        assert_eq!(records.kv().calls(), ["get", "set"]);
    }

    #[test]
    fn a_store_that_cannot_be_read_is_the_answer() {
        let records = scripted([Next::Fail(away())]);
        assert_eq!(
            done(records.get::<Count>(&key())),
            Err(RecordError::Store(away()))
        );
        let records = scripted([Next::Fail(away())]);
        assert_eq!(
            done(records.update(&key(), one_more)),
            Err(RecordError::Store(away()))
        );
        assert_eq!(records.kv().calls(), ["get"]);
        let records = scripted([Next::Fail(away())]);
        assert_eq!(
            done(records.all::<Count>(&[])).unwrap_err(),
            RecordError::Store(away())
        );
    }

    #[test]
    fn a_record_that_cannot_be_written_reaches_no_store() {
        let records = holding(1, []);
        records.kv().calls();
        assert_eq!(done(records.keep(&key(), &Count(100))), Err(unwritable()));
        assert_eq!(done(records.add(&key(), &Count(100))), Err(unwritable()));
        assert_eq!(records.kv().calls(), [""; 0]);
        let updated = done(records.update(&key(), |_: Option<Count>| Change::Keep(Count(100))));
        assert_eq!(updated, Err(unwritable()));
        assert_eq!(records.kv().calls(), ["get"]);
        assert_eq!(done(records.get(&key())), Ok(Some(Count(1))));
    }

    #[test]
    fn a_listing_reads_what_it_can_and_names_what_it_cannot() {
        let records = Records::new(FakeKv::default());
        let under = |name: &str| vec!["counters".to_owned(), name.to_owned()];
        done(records.keep(&under("visits"), &Count(3))).unwrap();
        done(records.keep(&under("orders"), &Count(4))).unwrap();
        done(records.keep(&under("old"), &"three".to_owned())).unwrap();
        done(records.keep(&["elsewhere".to_owned()], &Count(5))).unwrap();

        let mut listed: Listed<Count> =
            done(sendable(records.all(&["counters".to_owned()]))).unwrap();
        listed
            .records
            .sort_by(|(one, _), (other, _)| one.cmp(other));
        assert_eq!(
            listed,
            Listed {
                records: vec![(under("orders"), Count(4)), (under("visits"), Count(3))],
                unreadable: vec![under("old")],
            }
        );
    }

    #[test]
    fn neither_a_listing_nor_a_change_prints_a_record_or_a_key() {
        let listed = Listed {
            records: vec![(vec!["session-token".to_owned()], "a-credential".to_owned())],
            unreadable: vec![vec!["another-token".to_owned()]],
        };
        assert_eq!(
            format!("{listed:?}"),
            "Listed { records: 1, unreadable: 1 }"
        );
        let changes = [
            Change::Keep("a-credential".to_owned()),
            Change::Remove,
            Change::Leave,
        ];
        assert_eq!(format!("{changes:?}"), "[Keep(..), Remove, Leave]");
    }

    #[test]
    fn a_change_is_tried_at_least_once_and_three_times_unless_told() {
        assert_eq!(Attempts::new(0), None);
        assert_eq!(Attempts::new(4).map(Attempts::get), Some(4));
        assert_eq!(Attempts::DEFAULT.get(), 3);
        assert_eq!(Attempts::default(), Attempts::DEFAULT);
        assert_eq!(Attempts::new(12).unwrap().to_string(), "12");
    }

    #[test]
    fn bytes_and_text_are_records_of_themselves() {
        let records = Records::new(FakeKv::default());
        let bytes = vec![0xff_u8, 0x00, 0x7f];
        done(records.keep(&key(), &bytes)).unwrap();
        assert_eq!(done(records.get(&key())), Ok(Some(bytes)));
        let invalid = done(records.get::<String>(&key())).unwrap_err();
        assert_eq!(
            invalid,
            RecordError::Unreadable {
                place: 0,
                unfit: Unfit::new("invalid utf-8 sequence of 1 bytes from index 0")
            }
        );

        let text = "één".to_owned();
        done(records.keep(&key(), &text)).unwrap();
        assert_eq!(done(records.get(&key())), Ok(Some(text)));
        assert_eq!(
            done(records.get::<Vec<u8>>(&key())),
            Ok(Some("één".as_bytes().to_vec()))
        );
    }

    #[test]
    fn records_are_kept_in_a_store_that_is_borrowed_or_erased() {
        let kv = FakeKv::default();
        done(Records::new(&kv).keep(&key(), &Count(1))).unwrap();
        let erased: Box<dyn lunarlight_store::DynKv> = Box::new(&kv);
        assert_eq!(
            done(Records::new(erased).update(&key(), one_more)),
            Ok(Change::Keep(Count(2)))
        );
        assert!(std::ptr::eq(*Records::new(&kv).kv(), &raw const kv));
    }
}
