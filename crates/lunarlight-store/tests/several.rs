//! Several typed records changed together, over the key-value store in
//! memory and over one that another writer reaches between the reads and the
//! batch, that loses its answer, that fails, and that writes few keys
//! together or none.

#[cfg(test)]
mod counts;

#[cfg(test)]
mod several {
    use std::collections::VecDeque;
    use std::future::Future;
    use std::sync::Mutex;
    use std::time::Duration;

    use jiff::Timestamp;
    use lunarlight_clock::Clock as _;
    use lunarlight_store::{
        At, Attempts, Change, Kv, MOST_KEY_BYTES, MemoryKv, Pair, Record, RecordError, Records,
        Several as _, Stamped, StoreError, Together, Unfit, Versioned, Versionstamp, Write,
    };
    use lunarlight_testkit::{FakeKv, StoppedClock, answered, sendable};

    use crate::counts::{Calls, Count};

    /// What `future` answers: every store here answers at once.
    fn done<F: Future>(future: F) -> F::Output {
        answered(future).unwrap()
    }

    fn key(name: &str) -> Vec<String> {
        vec!["shop".to_owned(), name.to_owned()]
    }

    /// A hold on the stock, which ends at an instant kept as its second.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct Hold(i64);

    impl Record for Hold {
        fn to_bytes(&self) -> Result<Vec<u8>, Unfit> {
            Ok(format!("until {}", self.0).into_bytes())
        }

        fn from_bytes(bytes: &[u8]) -> Result<Self, Unfit> {
            std::str::from_utf8(bytes)
                .ok()
                .and_then(|text| text.strip_prefix("until "))
                .and_then(|second| second.parse().ok())
                .map(Self)
                .ok_or_else(|| Unfit::new("a hold says until when"))
        }
    }

    fn away() -> StoreError {
        StoreError::unavailable("the test took it away")
    }

    fn unsettled<T>() -> Result<T, RecordError> {
        Err(RecordError::Unsettled(away()))
    }

    /// What happens to the next batch the store is asked to write.
    enum Next {
        /// Another writer puts this value at this key first, or clears it.
        Race(&'static str, Option<&'static str>),
        /// The batch is written, and its answer lost.
        Lose,
        /// The batch is not written, and the store fails.
        Fail(StoreError),
        /// The batch is not written and the store fails, and another writer
        /// then puts this value at this key, or clears it.
        FailAndRace(&'static str, Option<&'static str>),
        /// The batch is not written, the store fails, and the next read
        /// fails too.
        FailTwice,
    }

    /// A store in memory whose batches follow a script, and which notes how
    /// often it is read and written. Past the end of the script it answers
    /// as it is.
    struct Scripted {
        kv: FakeKv,
        script: Mutex<VecDeque<Next>>,
        calls: Calls,
        most: usize,
    }

    impl Scripted {
        fn of(script: impl IntoIterator<Item = Next>) -> Self {
            Self {
                kv: FakeKv::default(),
                script: Mutex::new(script.into_iter().collect()),
                calls: Calls::default(),
                most: 3,
            }
        }

        fn writing(self, most: usize) -> Self {
            Self { most, ..self }
        }

        fn holds(&self, name: &str) -> Option<String> {
            let held = done(self.kv.get(&key(name))).unwrap();
            held.map(|held| String::from_utf8(held.value).unwrap())
        }

        fn stamp(&self, name: &str) -> Option<Versionstamp> {
            let held = done(self.kv.get(&key(name))).unwrap();
            held.map(|held| held.versionstamp)
        }

        /// Puts `value` at `name`, whatever is there, or clears it.
        fn put(&self, name: &str, value: Option<&str>) {
            let stamp = self.stamp(name);
            if let Some(value) = value {
                let at = key(name);
                let set = self.kv.set_if(&at, value.into(), stamp);
                done(set).unwrap().unwrap();
            } else {
                assert!(done(self.kv.delete_if(&key(name), stamp.unwrap())).unwrap());
            }
        }

        fn calls(&self) -> Vec<&'static str> {
            self.calls.taken()
        }
    }

    impl Kv for Scripted {
        async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
            self.calls.note("get");
            self.kv.get(key).await
        }

        async fn set_if(
            &self,
            _: &[String],
            _: Vec<u8>,
            _: Option<Versionstamp>,
        ) -> Result<Option<Versionstamp>, StoreError> {
            lunarlight_testkit::a_turn().await;
            panic!("a record was written alone")
        }

        async fn delete_if(&self, _: &[String], _: Versionstamp) -> Result<bool, StoreError> {
            lunarlight_testkit::a_turn().await;
            panic!("a record was deleted alone")
        }

        async fn list(&self, _: &[String]) -> Result<Vec<Pair>, StoreError> {
            lunarlight_testkit::a_turn().await;
            panic!("the store was listed")
        }

        fn together(&self) -> usize {
            self.most
        }

        async fn write_together(&self, writes: Vec<Write>) -> Result<Together, StoreError> {
            self.calls.note("batch");
            let next = self.script.lock().unwrap().pop_front();
            match next {
                None => self.kv.write_together(writes).await,
                Some(Next::Race(name, value)) => {
                    self.put(name, value);
                    self.kv.write_together(writes).await
                }
                Some(Next::Lose) => self.kv.write_together(writes).await.and(Err(away())),
                Some(Next::Fail(error)) => Err(error),
                Some(Next::FailAndRace(name, value)) => {
                    self.put(name, value);
                    Err(away())
                }
                Some(Next::FailTwice) => {
                    self.kv
                        .fail_next(StoreError::unavailable("the read back failed"));
                    Err(away())
                }
            }
        }
    }

    /// Records in a store that holds a stock of 5, a hold until 100 and no
    /// note, and then follows `script`.
    fn shop(script: impl IntoIterator<Item = Next>) -> Records<Scripted> {
        let kv = Scripted::of(script);
        kv.put("stock", Some("5"));
        kv.put("hold", Some("until 100"));
        Records::new(kv)
    }

    type Shop = (At<Count>, At<Hold>, At<String>);

    /// The stock, the hold and the note, each of a type of its own.
    fn all() -> Shop {
        (
            At::new(key("stock")),
            At::new(key("hold")),
            At::new(key("note")),
        )
    }

    type Held = (Option<Count>, Option<Hold>, Option<String>);
    type Made = (Change<Count>, Change<Hold>, Change<String>);

    /// One of the stock is sold: it is one less, the hold is over, and a
    /// note says how many there were.
    fn sold((stock, _, _): Held) -> Made {
        let Count(stock) = stock.unwrap();
        (
            Change::Keep(Count(stock - 1)),
            Change::Remove,
            Change::Keep(format!("of {stock}")),
        )
    }

    /// Only the note is written, as the stock and the hold say.
    fn noted((stock, hold, _): Held) -> Made {
        let note = format!("{:?} {:?}", stock.map(|it| it.0), hold.map(|it| it.0));
        (Change::Leave, Change::Leave, Change::Keep(note))
    }

    #[test]
    fn records_of_three_types_are_handed_over_and_changed_together() {
        let records = shop([]);
        let mut handed = Vec::new();
        let made = done(sendable(records.update_together(&all(), |held: Held| {
            handed.push(held.clone());
            sold(held)
        })));
        assert_eq!(
            made,
            Ok((
                Change::Keep(Count(4)),
                Change::Remove,
                Change::Keep("of 5".to_owned())
            ))
        );
        assert_eq!(handed, [(Some(Count(5)), Some(Hold(100)), None)]);
        let kv = records.kv();
        assert_eq!(kv.holds("stock").as_deref(), Some("4"));
        assert_eq!(kv.holds("hold"), None);
        assert_eq!(kv.holds("note").as_deref(), Some("of 5"));
        assert_eq!(kv.calls(), ["get", "get", "get", "batch"]);
    }

    #[test]
    fn a_record_that_is_left_or_was_not_there_keeps_its_place_and_its_versionstamp() {
        let records = shop([]);
        let kv = records.kv();
        let before = (kv.stamp("stock"), kv.stamp("hold"));
        // The note that is not there is removed, and the hold left.
        let made = done(records.update_together(&all(), |_| {
            (Change::Keep(Count(6)), Change::Leave, Change::Remove)
        }));
        assert_eq!(
            made,
            Ok((Change::Keep(Count(6)), Change::Leave, Change::Remove))
        );
        assert_ne!(kv.stamp("stock"), before.0);
        assert_eq!(kv.stamp("hold"), before.1);
        assert_eq!(kv.stamp("note"), None);
    }

    /// A decision made on a value that moved is wrong, whether or not the
    /// value is one it writes.
    #[test]
    fn a_record_that_was_only_read_is_held_to_what_it_was() {
        for (race, note) in [
            (Next::Race("stock", Some("7")), "Some(7) Some(100)"),
            (Next::Race("hold", Some("until 200")), "Some(5) Some(200)"),
            (Next::Race("hold", None), "Some(5) None"),
        ] {
            let records = shop([race]);
            let mut asked = 0;
            let made = done(records.update_together(&all(), |held| {
                asked += 1;
                noted(held)
            }));
            assert!(made.is_ok(), "{made:?}");
            assert_eq!(asked, 2, "{note}");
            assert_eq!(records.kv().holds("note").as_deref(), Some(note));
        }
    }

    #[test]
    fn a_record_that_was_absent_as_it_was_read_is_held_to_be_absent() {
        let records = shop([Next::Race("note", Some("made"))]);
        let mut handed = Vec::new();
        let made = done(records.update_together(&all(), |(_, _, note): Held| {
            let stock = if note.is_some() { 1 } else { 2 };
            handed.push(note);
            (Change::Keep(Count(stock)), Change::Leave, Change::Leave)
        }));
        assert!(made.is_ok(), "{made:?}");
        assert_eq!(handed, [None, Some("made".to_owned())]);
        assert_eq!(records.kv().holds("stock").as_deref(), Some("1"));
        assert_eq!(records.kv().holds("note").as_deref(), Some("made"));
    }

    /// Leaving every record is a decision on them as well, and is made only
    /// where they were all so at once.
    #[test]
    fn a_change_that_leaves_every_record_is_held_too_and_writes_nothing() {
        let leave = |_: Held| (Change::Leave, Change::Leave, Change::Leave);
        let records = shop([Next::Race("stock", Some("7"))]);
        let mut asked = 0;
        let made = done(records.update_together(&all(), |held| {
            asked += 1;
            leave(held)
        }));
        assert_eq!(made, Ok((Change::Leave, Change::Leave, Change::Leave)));
        assert_eq!(asked, 2);
        let records = shop([Next::Fail(away())]);
        let before = (records.kv().stamp("stock"), records.kv().stamp("hold"));
        // The store did not answer, and there was nothing it may have kept.
        assert_eq!(
            done(records.update_together(&all(), leave)),
            Err(RecordError::Store(away()))
        );
        assert!(done(records.update_together(&all(), leave)).is_ok());
        let after = (records.kv().stamp("stock"), records.kv().stamp("hold"));
        assert_eq!(after, before);
    }

    #[test]
    fn two_records_at_one_key_are_refused_before_anything_is_read_or_asked() {
        let records = shop([]);
        let twice = (
            At::<Count>::new(key("stock")),
            At::<String>::new(key("stock")),
        );
        let refused = done(records.update_together(&twice, |_| panic!("it was asked")));
        assert_eq!(
            refused,
            Err(RecordError::Store(StoreError::refused(
                "a batch writes each key once"
            )))
        );
        assert_eq!(records.kv().calls(), [""; 0]);
    }

    #[test]
    fn a_store_that_writes_too_few_together_refuses_before_anything_is_read_or_asked() {
        for (most, why) in [
            (0, "the store writes no keys together"),
            (
                2,
                "the store writes at most 2 keys together, and was given 3",
            ),
        ] {
            let records = Records::new(Scripted::of([]).writing(most));
            let refused = done(records.update_together(&all(), |_| panic!("it was asked")));
            assert_eq!(refused, Err(RecordError::Store(StoreError::refused(why))));
            assert_eq!(records.kv().calls(), [""; 0]);
        }
    }

    #[test]
    fn a_key_of_no_parts_is_refused_before_anything_is_read_or_asked() {
        let records = shop([]);
        let none = At::<Count>::new(Vec::new());
        let several = (At::<Count>::new(key("stock")), none);
        let refused = done(records.update_together(&several, |_| panic!("it was asked")));
        assert_eq!(refused.unwrap_err().kind(), "refused");
        assert_eq!(records.kv().calls(), [""; 0]);
    }

    /// What is under a longer key is read, and may go: no record is written
    /// there, and none of its batch.
    #[test]
    fn a_record_under_a_key_longer_than_the_store_writes_is_left_or_removed_and_not_kept() {
        let records = Records::new(MemoryKv::new());
        let longer = At::<Count>::new(vec!["k".repeat(MOST_KEY_BYTES)]);
        let several = (At::<Count>::new(key("stock")), longer);
        let kept = records.update_together(&several, |_| {
            (Change::Keep(Count(1)), Change::Keep(Count(1)))
        });
        assert_eq!(done(kept).unwrap_err().kind(), "refused");
        let gone = |held: (Option<Count>, Option<Count>)| {
            assert_eq!(held, (None, None));
            (Change::Keep(Count(1)), Change::Remove)
        };
        assert!(done(records.update_together(&several, gone)).is_ok());
    }

    /// The bytes of a batch are known only once it is asked for, so the
    /// store is what refuses them: all of the batch, once.
    #[test]
    fn a_record_past_what_the_store_keeps_refuses_the_whole_batch_once() {
        let records = Records::new(MemoryKv::holding(400));
        let pair = (
            At::<Count>::new(key("stock")),
            At::<String>::new(key("note")),
        );
        let mut asked = 0;
        let mut kept = |note: usize| {
            done(records.update_together(&pair, |_| {
                asked += 1;
                (Change::Keep(Count(1)), Change::Keep("n".repeat(note)))
            }))
        };
        // Larger than the store keeps in one value.
        assert_eq!(kept(401).unwrap_err().kind(), "refused");
        assert!(kept(1).is_ok());
        assert_eq!(asked, 2);
        assert_eq!(done(records.get(&key("stock"))), Ok(Some(Count(1))));
        assert_eq!(done(records.get(&key("note"))), Ok(Some("n".to_owned())));
    }

    #[test]
    fn a_batch_the_store_refuses_is_not_tried_again() {
        let refused = StoreError::refused("the batch is larger than the store takes at once");
        let records = shop([Next::Fail(refused.clone())]);
        let mut asked = 0;
        let made = done(records.update_together(&all(), |held| {
            asked += 1;
            sold(held)
        }));
        assert_eq!(made, Err(RecordError::Store(refused)));
        assert_eq!(asked, 1);
        assert_eq!(records.kv().holds("stock").as_deref(), Some("5"));
    }

    #[test]
    fn an_unreadable_record_writes_none_and_is_not_handed_over() {
        for (place, name) in ["stock", "hold"].into_iter().enumerate() {
            let records = shop([]);
            records.kv().put(name, Some("seven"));
            let made = done(records.update_together(&all(), |_| panic!("it was asked")));
            let unreadable = made.unwrap_err();
            assert_eq!(unreadable.kind(), "unreadable", "{name}");
            assert_eq!(unreadable.place(), Some(place));
            assert_eq!(records.kv().calls(), ["get", "get", "get"]);
            // Read as its bytes, it is replaced with the others.
            let bytes = (
                At::<Vec<u8>>::new(key(name)),
                At::<String>::new(key("note")),
            );
            let cleared = done(records.update_together(&bytes, |(held, _)| {
                assert_eq!(held.as_deref(), Some(&b"seven"[..]));
                (Change::Remove, Change::Keep("cleared".to_owned()))
            }));
            assert!(cleared.is_ok(), "{cleared:?}");
            assert_eq!(records.kv().holds(name), None);
            assert_eq!(records.kv().holds("note").as_deref(), Some("cleared"));
        }
    }

    #[test]
    fn a_record_that_cannot_be_written_writes_none() {
        for first in [true, false] {
            let records = shop([]);
            let (small, large) = (Change::Keep(Count(1)), Change::Keep(Count(100)));
            let several = (
                At::<Count>::new(key("stock")),
                At::<Count>::new(key("other")),
            );
            let made = done(records.update_together(&several, |_| {
                if first {
                    (large, small)
                } else {
                    (small, large)
                }
            }));
            let unwritable = made.unwrap_err();
            assert_eq!(unwritable.kind(), "unwritable");
            assert_eq!(unwritable.place(), Some(usize::from(!first)));
            assert_eq!(records.kv().calls(), ["get", "get"]);
        }
    }

    /// The store keeps no time, so a record says itself when it ends, and
    /// the clock is read at each try: a hold that stood at the first try
    /// and ended before the second is over.
    #[test]
    fn a_record_that_ends_between_two_tries_is_judged_by_the_time_of_each() {
        let clock = StoppedClock::at(Timestamp::from_second(99).unwrap());
        let records = shop([Next::Race("stock", Some("7"))]);
        let mut stood = Vec::new();
        let made = done(records.update_together(&all(), |(stock, hold, _)| {
            let now = clock.now().as_second();
            let stands = hold.is_some_and(|hold| now < hold.0);
            stood.push(stands);
            clock.advance(Duration::from_secs(1));
            if stands {
                return (Change::Keep(Count(0)), Change::Leave, Change::Leave);
            }
            let hold = Change::Keep(Hold(now + 60));
            (Change::Leave, hold, Change::Keep(format!("{stock:?}")))
        }));
        assert_eq!(stood, [true, false]);
        assert!(made.is_ok(), "{made:?}");
        let kv = records.kv();
        assert_eq!(kv.holds("stock").as_deref(), Some("7"));
        assert_eq!(kv.holds("hold").as_deref(), Some("until 160"));
        assert_eq!(kv.holds("note").as_deref(), Some("Some(Count(7))"));
    }

    #[test]
    fn a_change_is_asked_for_at_each_try_and_fails_as_contended_past_the_last() {
        let raced = || (0..9).map(|_| Next::Race("hold", Some("until 300")));
        for tries in [1, 3] {
            let attempts = Attempts::new(tries).unwrap();
            let records = shop(raced()).trying(attempts);
            let mut asked = 0;
            let made = done(records.update_together(&all(), |held| {
                asked += 1;
                sold(held)
            }));
            assert_eq!(made, Err(RecordError::Contended { attempts }));
            assert_eq!(asked, tries);
            assert_eq!(records.kv().holds("stock").as_deref(), Some("5"));
            assert_eq!(records.kv().holds("note"), None);
        }
        // The last try counts.
        let records = shop(raced().take(2));
        assert!(done(records.update_together(&all(), sold)).is_ok());
    }

    #[test]
    fn a_store_that_cannot_be_read_is_the_answer() {
        let records = shop([]);
        records.kv().kv.fail_next(away());
        let made = done(records.update_together(&all(), |_| panic!("it was asked")));
        assert_eq!(made, Err(RecordError::Store(away())));
    }

    #[test]
    fn a_batch_whose_answer_was_lost_is_not_made_twice() {
        let records = shop([Next::Lose]);
        let mut asked = 0;
        let made = done(records.update_together(&all(), |held| {
            asked += 1;
            sold(held)
        }));
        assert_eq!(made, unsettled());
        assert_eq!(asked, 1);
        assert_eq!(records.kv().holds("stock").as_deref(), Some("4"));
        assert_eq!(records.kv().holds("note").as_deref(), Some("of 5"));
    }

    #[test]
    fn a_batch_the_store_did_not_take_is_made_again_from_the_same_records() {
        let records = shop([Next::Fail(away())]);
        let mut asked = 0;
        let made = done(records.update_together(&all(), |held| {
            asked += 1;
            sold(held)
        }));
        assert!(made.is_ok(), "{made:?}");
        assert_eq!(asked, 2);
        assert_eq!(records.kv().holds("stock").as_deref(), Some("4"));
    }

    /// The first may land late, or may be what another writer built on.
    #[test]
    fn a_batch_that_went_unanswered_is_unsettled_where_any_record_moved_since() {
        for script in [
            // Before the records are read back, one that it only read too.
            vec![Next::FailAndRace("stock", Some("4"))],
            vec![Next::FailAndRace("hold", Some("until 200"))],
            vec![Next::FailAndRace("note", Some("of 5"))],
            // After, as it is made again.
            vec![Next::Fail(away()), Next::Race("stock", Some("4"))],
            // The batch made again is refused, and the first may still land.
            vec![
                Next::Fail(away()),
                Next::Fail(StoreError::refused("the batch is too large")),
            ],
            // The records cannot be read back.
            vec![Next::FailTwice],
            // No try is left.
            vec![Next::Fail(away()), Next::Fail(away()), Next::Fail(away())],
        ] {
            let records = shop(script);
            let made = done(records.update_together(&all(), |_| {
                (
                    Change::Keep(Count(4)),
                    Change::Leave,
                    Change::Keep("of 5".to_owned()),
                )
            }));
            assert_eq!(made, unsettled());
        }
    }

    /// A key that holds nothing says nothing of who left it so, and a
    /// record that was only read never moves by the batch.
    #[test]
    fn a_batch_that_only_makes_records_is_unsettled_once_it_is_unanswered() {
        let records = shop([Next::Fail(away())]);
        let mut asked = 0;
        let made = done(records.update_together(&all(), |held| {
            asked += 1;
            noted(held)
        }));
        assert_eq!(made, unsettled());
        assert_eq!(asked, 1);
        assert_eq!(records.kv().calls(), ["get", "get", "get", "batch"]);
    }

    /// The first batch may land after a decision that would not keep it
    /// out: one that writes nothing, or only makes what was not there, or
    /// cannot be written.
    #[test]
    fn a_change_of_mind_after_a_batch_went_unanswered_is_unsettled() {
        let (leave, large) = (Change::Leave, Change::Keep(Count(100)));
        for second in [
            (leave, Change::Leave, Change::Leave),
            (leave, Change::Leave, Change::Keep("made".to_owned())),
            (large, Change::Leave, Change::Leave),
        ] {
            let records = shop([Next::Fail(away())]);
            let mut asked = 0;
            let made = done(records.update_together(&all(), |held| {
                asked += 1;
                if asked == 1 {
                    return sold(held);
                }
                second.clone()
            }));
            assert_eq!(made, unsettled());
            assert_eq!(asked, 2);
            assert_eq!(
                records.kv().calls(),
                ["get", "get", "get", "batch", "get", "get", "get"],
                "no second batch is sent"
            );
        }
    }

    #[test]
    fn one_record_a_pair_and_a_pair_that_holds_another_are_several() {
        let kv = FakeKv::default();
        let records = Records::new(&kv);
        let at = |name: &str| At::<Count>::new(key(name));
        let one = |held: Option<Count>| Change::Keep(Count(held.map_or(1, |held| held.0 + 1)));
        assert_eq!(
            done(records.update_together(&at("a"), one)),
            Ok(Change::Keep(Count(1)))
        );
        let nested = ((at("a"), at("b")), (at("c"), at("d"), at("e")));
        let keys = ["a", "b", "c", "d", "e"].map(key);
        assert_eq!(nested.keys(), keys);
        let made = done(records.update_together(&nested, |((a, b), (c, d, e))| {
            assert_eq!((a, b, c, d, e), (Some(Count(1)), None, None, None, None));
            let keep = |count| Change::Keep(Count(count));
            ((keep(10), keep(20)), (keep(30), keep(40), keep(50)))
        }));
        assert!(made.is_ok(), "{made:?}");
        for (key, count) in keys.iter().zip([10, 20, 30, 40, 50]) {
            assert_eq!(done(records.get(key)), Ok(Some(Count(count))));
        }
        // A place is counted through the pairs and triples, as the keys are.
        done(records.keep(&key("d"), &"many".to_owned())).unwrap();
        let unread = done(records.update_together(&nested, |_| panic!("it was asked")));
        assert_eq!(unread.unwrap_err().place(), Some(3));
    }

    /// A count and its note, for each of `names`.
    fn noted_counts(names: &[&str]) -> Vec<(At<Count>, At<String>)> {
        let pairs = names.iter().map(|name| {
            let note = vec!["notes".to_owned(), (*name).to_owned()];
            (At::new(key(name)), At::new(note))
        });
        pairs.collect()
    }

    /// Each count one more, and a note of how many there were.
    fn counted(held: Vec<(Option<Count>, Option<String>)>) -> Vec<(Change<Count>, Change<String>)> {
        let counted = held.into_iter().map(|(count, _)| {
            let count = count.map_or(0, |count| count.0);
            (
                Change::Keep(Count(count + 1)),
                Change::Keep(format!("of {count}")),
            )
        });
        counted.collect()
    }

    #[test]
    fn a_list_of_pairs_is_handed_over_and_changed_in_its_order() {
        let records = Records::new(Scripted::of([]).writing(6));
        records.kv().put("b", Some("7"));
        let pairs = noted_counts(&["a", "b", "c"]);
        let mut handed = Vec::new();
        let made = done(sendable(records.update_together(&pairs, |held| {
            handed.clone_from(&held);
            counted(held)
        })));
        let made = made.unwrap();
        assert_eq!(made.len(), 3);
        assert_eq!(made[1].0, Change::Keep(Count(8)));
        assert_eq!(handed, [(None, None), (Some(Count(7)), None), (None, None)]);
        for (pair, count) in pairs.iter().zip([1, 8, 1]) {
            assert_eq!(done(records.get(pair.0.key())), Ok(Some(Count(count))));
            let note = Some(format!("of {}", count - 1));
            assert_eq!(done(records.get(pair.1.key())), Ok(note));
        }
        assert_eq!(pairs.keys(), pairs[..].keys());
        // A slice is a list as well, and so is one of records alone.
        let slice = done(records.update_together(&pairs[1..], counted)).unwrap();
        assert_eq!(slice.len(), 2);
        assert_eq!(records.kv().holds("b").as_deref(), Some("9"));
        assert_eq!(records.kv().holds("a").as_deref(), Some("1"));
        let alone = [At::<Count>::new(key("a")), At::<Count>::new(key("c"))];
        let removed = done(records.update_together(&alone[..], |held| {
            assert_eq!(held, [Some(Count(1)), Some(Count(2))]);
            vec![Change::Remove, Change::Leave]
        }));
        assert_eq!(removed, Ok(vec![Change::Remove, Change::Leave]));
        assert_eq!(records.kv().holds("a"), None);
    }

    #[test]
    fn a_list_stands_beside_other_records_and_its_places_go_on_from_theirs() {
        let records = Records::new(FakeKv::default());
        let several = (
            At::<Count>::new(key("all")),
            noted_counts(&["a", "b"]),
            vec![vec![At::<String>::new(key("x"))], Vec::new()],
        );
        let made = done(records.update_together(&several, |(all, each, lists)| {
            assert_eq!((all, &lists), (None, &vec![vec![None], Vec::new()]));
            let each = counted(each);
            (
                Change::Keep(Count(2)),
                each,
                vec![vec![Change::Remove], Vec::new()],
            )
        }));
        assert!(made.is_ok(), "{made:?}");
        assert_eq!(done(records.get(&key("all"))), Ok(Some(Count(2))));
        assert_eq!(done(records.get(&key("b"))), Ok(Some(Count(1))));

        let large = done(records.update_together(&several, |_| {
            let leave = || (Change::Leave, Change::Leave);
            let large = (Change::Keep(Count(100)), Change::Leave);
            (
                Change::Leave,
                vec![leave(), large],
                vec![vec![Change::Leave], Vec::new()],
            )
        }));
        let unwritable = large.unwrap_err();
        assert_eq!(
            (unwritable.kind(), unwritable.place()),
            ("unwritable", Some(3))
        );
        done(records.keep(&key("b"), &"many".to_owned())).unwrap();
        let unread = done(records.update_together(&several, |_| panic!("it was asked")));
        let unreadable = unread.unwrap_err();
        assert_eq!(
            (unreadable.kind(), unreadable.place()),
            ("unreadable", Some(3))
        );
    }

    #[test]
    fn a_list_answered_by_one_of_another_length_writes_nothing_and_is_not_asked_again() {
        for given in [0, 1, 3] {
            let records = Records::new(Scripted::of([]).writing(4));
            let mut asked = 0;
            let leave = |_| (Change::Keep(Count(1)), Change::Keep(String::new()));
            let made = done(records.update_together(&noted_counts(&["a", "b"]), |_| {
                asked += 1;
                (0..given).map(leave).collect()
            }));
            assert_eq!(made, Err(RecordError::Unmatched { listed: 2, given }));
            assert_eq!(asked, 1);
            assert_eq!(records.kv().calls(), ["get"; 4]);
        }
        // It is the list that is answered so which is told, wherever it is.
        let nested = (
            At::<Count>::new(key("a")),
            vec![vec![At::<Count>::new(key("b"))]],
        );
        let records = Records::new(FakeKv::default());
        let made = done(records.update_together(&nested, |_| {
            (
                Change::Keep(Count(1)),
                vec![vec![Change::Leave, Change::Leave]],
            )
        }));
        let unmatched = RecordError::Unmatched {
            listed: 1,
            given: 2,
        };
        assert_eq!(made, Err(unmatched));
        assert_eq!(done(records.get::<Count>(&key("a"))), Ok(None));
    }

    /// No record is to be held or changed, so it takes no store that writes
    /// keys together, and none that answers.
    #[test]
    fn a_list_of_none_is_asked_once_and_reads_and_writes_nothing() {
        for most in [0, 3] {
            let records = Records::new(Scripted::of([]).writing(most));
            let mut asked = 0;
            let made = done(records.update_together(&noted_counts(&[]), |held| {
                asked += 1;
                counted(held)
            }));
            assert_eq!(made, Ok(Vec::new()));
            assert_eq!(asked, 1);
            let more =
                done(records.update_together(&Vec::<At<Count>>::new(), |_| vec![Change::Leave]));
            let unmatched = RecordError::Unmatched {
                listed: 0,
                given: 1,
            };
            assert_eq!(more, Err(unmatched));
            assert_eq!(records.kv().calls(), [""; 0]);
        }
    }

    #[test]
    fn a_list_is_held_to_what_the_store_writes_together_by_every_record_of_it() {
        let pairs = noted_counts(&["a", "b"]);
        let records = Records::new(Scripted::of([]).writing(3));
        let refused = done(records.update_together(&pairs, |_| panic!("it was asked")));
        let why = "the store writes at most 3 keys together, and was given 4";
        assert_eq!(refused, Err(RecordError::Store(StoreError::refused(why))));
        assert_eq!(records.kv().calls(), [""; 0]);
        let records = Records::new(Scripted::of([]).writing(4));
        assert!(done(records.update_together(&pairs, counted)).is_ok());
    }

    #[test]
    fn a_long_list_is_changed_together_and_one_key_twice_in_it_is_found() {
        let names: Vec<String> = (0..5_000).map(|number| number.to_string()).collect();
        let mut names: Vec<&str> = names.iter().map(String::as_str).collect();
        let records = Records::new(MemoryKv::new());
        let made = done(records.update_together(&noted_counts(&names), counted));
        assert_eq!(made.unwrap().len(), 5_000);
        assert_eq!(done(records.get(&key("4999"))), Ok(Some(Count(1))));
        // The first once more, at the end.
        names.push("0");
        let twice =
            done(records.update_together(&noted_counts(&names), |_| panic!("it was asked")));
        let why = StoreError::refused("a batch writes each key once");
        assert_eq!(twice, Err(RecordError::Store(why)));
    }

    #[test]
    fn a_list_of_which_one_record_moved_is_read_and_asked_for_again_whole() {
        let records = Records::new(Scripted::of([Next::Race("b", Some("7"))]).writing(4));
        let mut handed = Vec::new();
        let made = done(records.update_together(&noted_counts(&["a", "b"]), |held| {
            handed.push((held[0].0, held[1].0));
            counted(held)
        }));
        assert!(made.is_ok(), "{made:?}");
        assert_eq!(handed, [(None, None), (None, Some(Count(7)))]);
        assert_eq!(records.kv().holds("a").as_deref(), Some("1"));
        assert_eq!(records.kv().holds("b").as_deref(), Some("8"));
    }

    /// The first batch may still land, whatever the second answer was.
    #[test]
    fn a_list_answered_short_after_a_batch_went_unanswered_is_unsettled() {
        let records = Records::new(Scripted::of([Next::Fail(away())]).writing(4));
        records.kv().put("a", Some("1"));
        let mut asked = 0;
        let made = done(records.update_together(&noted_counts(&["a", "b"]), |held| {
            asked += 1;
            if asked == 1 {
                counted(held)
            } else {
                Vec::new()
            }
        }));
        assert_eq!(made, unsettled());
        assert_eq!(asked, 2);
    }

    #[test]
    fn a_record_is_read_with_its_versionstamp_and_a_change_of_it_held_to_that() {
        let kv = FakeKv::default();
        let records = Records::new(&kv);
        let stock = key("stock");
        assert_eq!(done(records.versioned::<Count>(&stock)), Ok(None));
        done(records.keep(&stock, &Count(5))).unwrap();
        let read = done(sendable(records.versioned::<Count>(&stock))).unwrap();
        let Versioned {
            record,
            versionstamp,
        } = read.unwrap();
        assert_eq!(record, Count(5));
        let held = done(kv.get(&stock)).unwrap().unwrap();
        assert_eq!(versionstamp, held.versionstamp);
        let unreadable = done(records.versioned::<Hold>(&stock)).unwrap_err();
        assert_eq!(unreadable.kind(), "unreadable");

        let at = Some(versionstamp.clone());
        let keep = Change::Keep(Count(6));
        assert_eq!(
            keep.write_at(&stock, at.clone()),
            Ok(Write::Set {
                key: stock.clone(),
                value: b"6".to_vec(),
                expected: at.clone(),
            })
        );
        assert_eq!(keep.write_at(&stock, None).unwrap().expected(), None);
        let (remove, leave) = (Change::<Count>::Remove, Change::<Count>::Leave);
        assert_eq!(
            remove.write_at(&stock, at.clone()),
            Ok(Write::Delete {
                key: stock.clone(),
                expected: versionstamp,
            })
        );
        let check = |expected| {
            Ok(Write::Check {
                key: stock.clone(),
                expected,
            })
        };
        assert_eq!(remove.write_at(&stock, None), check(None));
        assert_eq!(leave.write_at(&stock, None), check(None));
        assert_eq!(leave.write_at(&stock, at.clone()), check(at));
        let large = Change::Keep(Count(100)).write_at(&stock, None);
        assert_eq!(large.unwrap_err().kind(), "unwritable");
    }

    #[test]
    fn neither_a_key_nor_a_record_is_printed() {
        let token = At::<String>::new(key("session-token"));
        assert_eq!(token.key(), key("session-token"));
        assert_eq!(format!("{token:?}"), "At { key: [REDACTED], .. }");
        let read = Versioned {
            record: "a-credential".to_owned(),
            versionstamp: Versionstamp("3".to_owned()),
        };
        assert_eq!(
            format!("{read:?}"),
            r#"Versioned { record: [REDACTED], versionstamp: Versionstamp("3") }"#
        );
    }
}
