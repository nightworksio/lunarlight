//! A store of pieces over the key-value store in memory, which holds no
//! value longer than a piece: a value is written over numbered keys and read
//! back whole, a write is taken or not as a whole, and nothing of a value
//! that was replaced is left beneath.

#[cfg(test)]
mod brief;

#[cfg(test)]
mod pieced {
    use std::future::Future;
    use std::sync::{Arc, Mutex};

    use lunarlight_store::{
        Cursor, FailedKind, Kv, MOST_KEY_BYTES, NoRoom, Page, PageSize, Pair, Pieced, Stamped,
        StoreError, Together, Versionstamp, Write,
    };
    use lunarlight_testkit::conformance::{kv_conformance, reads_a_longer_key};
    use lunarlight_testkit::{FakeKv, FakeRandom, answered};

    use crate::brief::Brief;

    /// The most bytes a value of the store beneath holds.
    const PIECE: usize = 16;

    /// The most pieces a value is kept in.
    const MOST: u32 = 4;

    /// The generation the chosen bytes of [`chosen`] draw, as a part.
    const GENERATION: &str = "0102030405060708";

    fn done<F: Future>(future: F) -> F::Output {
        answered(future).unwrap()
    }

    /// The key `path` writes, its parts between slashes.
    fn at(path: &str) -> Vec<String> {
        path.split('/').map(str::to_owned).collect()
    }

    fn key() -> Vec<String> {
        at("notes/a")
    }

    /// A value of `pieces` pieces, the last of them one byte, each byte its
    /// place.
    fn long(pieces: usize) -> Vec<u8> {
        (0..=PIECE * (pieces - 1))
            .map(|at| u8::try_from(at % 251).unwrap())
            .collect()
    }

    /// A source that draws [`GENERATION`] and then fails.
    fn chosen() -> FakeRandom {
        FakeRandom::of([1, 2, 3, 4, 5, 6, 7, 8])
    }

    /// What the store beneath is asked.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Call {
        Get,
        Set,
        Delete,
        List,
        Keys,
        Page,
        Together,
    }

    type Hook = Box<dyn FnMut(&FakeKv, Call, &[String]) + Send>;

    /// The store in memory, refusing a value longer than [`PIECE`] as a store
    /// of small values does, and running a hook before each call it is asked,
    /// or, of a listing, after it is taken, so that what it changes is not in
    /// the listing.
    #[derive(Default)]
    struct Small {
        kv: FakeKv,
        hook: Mutex<Option<Hook>>,
    }

    impl Small {
        fn hooked(&self, hook: impl FnMut(&FakeKv, Call, &[String]) + Send + 'static) {
            *self.hook.lock().unwrap() = Some(Box::new(hook));
        }

        fn called(&self, call: Call, key: &[String]) {
            if let Some(hook) = self.hook.lock().unwrap().as_mut() {
                hook(&self.kv, call, key);
            }
        }

        /// Every key beneath, with its value, in the order of the keys.
        fn beneath(&self) -> Vec<(Vec<String>, Vec<u8>)> {
            let mut pairs: Vec<_> = done(self.kv.list(&[]))
                .unwrap()
                .into_iter()
                .map(|pair| (pair.key, pair.value))
                .collect();
            pairs.sort();
            pairs
        }

        /// Sets `key` beneath to `value`, whatever is there.
        fn put(&self, key: &[String], value: &[u8]) {
            let held = done(self.kv.get(key)).unwrap();
            let expected = held.map(|held| held.versionstamp);
            done(self.kv.set_if(key, value.to_vec(), expected))
                .unwrap()
                .unwrap();
        }

        /// Deletes `key` beneath.
        fn drop_key(&self, key: &[String]) {
            let held = done(self.kv.get(key)).unwrap().unwrap();
            assert!(done(self.kv.delete_if(key, held.versionstamp)).unwrap());
        }
    }

    impl Kv for Small {
        async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
            self.called(Call::Get, key);
            self.kv.get(key).await
        }

        async fn set_if(
            &self,
            key: &[String],
            value: Vec<u8>,
            expected: Option<Versionstamp>,
        ) -> Result<Option<Versionstamp>, StoreError> {
            self.called(Call::Set, key);
            if value.len() > PIECE {
                return Err(StoreError::refused("a value is longer than a piece"));
            }
            self.kv.set_if(key, value, expected).await
        }

        async fn delete_if(
            &self,
            key: &[String],
            expected: Versionstamp,
        ) -> Result<bool, StoreError> {
            self.called(Call::Delete, key);
            self.kv.delete_if(key, expected).await
        }

        async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
            let listed = self.kv.list(prefix).await;
            self.called(Call::List, prefix);
            listed
        }

        async fn keys(&self, prefix: &[String]) -> Result<Vec<Vec<String>>, StoreError> {
            let keys = self.kv.keys(prefix).await;
            self.called(Call::Keys, prefix);
            keys
        }

        async fn page(
            &self,
            prefix: &[String],
            after: Option<Cursor>,
            size: PageSize,
        ) -> Result<Page, StoreError> {
            let page = self.kv.page(prefix, after, size).await;
            self.called(Call::Page, prefix);
            page
        }

        fn together(&self) -> usize {
            self.kv.together()
        }

        /// The hook is run for each key of the batch, before it is written.
        async fn write_together(&self, writes: Vec<Write>) -> Result<Together, StoreError> {
            for write in &writes {
                self.called(Call::Together, write.key());
                if let Write::Set { value, .. } = write
                    && value.len() > PIECE
                {
                    return Err(StoreError::refused("a value is longer than a piece"));
                }
            }
            self.kv.write_together(writes).await
        }
    }

    fn pieced<K: Kv, R>(kv: K, random: R) -> Pieced<K, R> {
        Pieced::new(kv, random, PIECE, MOST).unwrap()
    }

    /// The head of [`key`] beneath.
    fn head() -> Vec<String> {
        at("notes/a/0")
    }

    /// Piece `number` of [`key`] beneath, of [`GENERATION`].
    fn piece(number: &str) -> Vec<String> {
        at(&format!("notes/a/{GENERATION}/{number}"))
    }

    /// The head of a value of `count` pieces of [`GENERATION`].
    fn split(count: u32) -> Vec<u8> {
        let mut head = vec![1, 1, 2, 3, 4, 5, 6, 7, 8];
        head.extend(count.to_be_bytes());
        head
    }

    #[test]
    fn a_value_in_pieces_under_a_longer_key_is_read_moved_and_deleted() {
        let kv = FakeKv::default();
        let longer = vec!["notes".to_owned(), "k".repeat(200)];
        let value = long(3);
        let whole = pieced(&kv, FakeRandom::seeded(7));
        done(whole.set_if(&longer, value.clone(), None)).unwrap();
        let brief = Pieced::new(Brief(&kv), FakeRandom::seeded(8), PIECE, MOST).unwrap();
        assert_eq!(brief.most_key(), 100);
        assert_eq!(done(reads_a_longer_key(&brief, &longer, &value)), Ok(()));
        // Its pieces went with it.
        assert_eq!(done(kv.keys(&[])), Ok(Vec::new()));
    }

    #[test]
    fn a_store_of_pieces_is_a_store() {
        for piece in [Pieced::<(), ()>::LEAST, PIECE, 1024] {
            let kv = FakeKv::default();
            let store = Pieced::new(&kv, FakeRandom::seeded(7), piece, 64).unwrap();
            assert_eq!(done(kv_conformance().run(&store)), Ok(()), "{piece}");
            assert!(store.one_wins());
            // A piece's key adds two parts, of 17 and up to 11 bytes.
            assert_eq!(store.most_key(), MOST_KEY_BYTES - 28);
            assert_eq!(store.most_value(), piece * 64);
        }
        let unproven = pieced(FakeKv::unproven(), FakeRandom::seeded(7));
        assert!(!unproven.one_wins());
    }

    #[test]
    fn a_piece_larger_than_the_store_beneath_holds_promises_no_more_than_it_does() {
        for (beneath, most) in [(PIECE, PIECE * 4), (PIECE - 1, PIECE - 2)] {
            let kv = FakeKv::keeping(beneath);
            let store = Pieced::new(&kv, FakeRandom::seeded(7), PIECE, 4).unwrap();
            assert_eq!(store.most_value(), most);
            let whole = done(store.set_if(&key(), vec![1; most], None)).unwrap();
            let over = done(store.set_if(&key(), vec![1; most + 1], whole)).unwrap_err();
            assert_eq!(over.failed(), FailedKind::Refused);
        }
    }

    #[test]
    fn the_keys_are_read_from_the_keys_of_the_heads_alone() {
        let small = Small::default();
        let store = pieced(&small, FakeRandom::seeded(7));
        for path in ["notes/b/c", "notes/a", "notes", "other/a"] {
            done(store.set_if(&at(path), long(3), None))
                .unwrap()
                .unwrap();
        }
        let asked = Arc::new(Mutex::new(Vec::new()));
        let noted = Arc::clone(&asked);
        small.hooked(move |_, call, _| noted.lock().unwrap().push(call));
        let keys = done(store.keys(&at("notes")));
        assert_eq!(keys, Ok(vec![at("notes/a"), at("notes/b/c")]));
        assert_eq!(*asked.lock().unwrap(), [Call::Keys]);
        let away = StoreError::unavailable("the test took it away");
        small.kv.fail_next(away.clone());
        assert_eq!(done(store.keys(&at("notes"))), Err(away));
    }

    #[test]
    fn a_page_is_the_page_beneath_with_what_is_no_head_left_out() {
        let small = Small::default();
        let store = pieced(&small, FakeRandom::seeded(7));
        for path in ["notes/b/c", "notes/a", "notes", "other/a"] {
            done(store.set_if(&at(path), long(3), None))
                .unwrap()
                .unwrap();
        }
        let asked = Arc::new(Mutex::new(Vec::new()));
        let noted = Arc::clone(&asked);
        small.hooked(move |_, call, _| noted.lock().unwrap().push(call));
        // Twelve keys lie beneath: a head and three pieces of each of the
        // three values, of which the head of `notes` is not under it.
        let five = PageSize::new(5).unwrap();
        let mut keys = Vec::new();
        let mut after = None;
        for _ in 0..3 {
            let page = done(store.page(&at("notes"), after, five)).unwrap();
            keys.extend(page.keys);
            after = page.next;
            if after.is_none() {
                break;
            }
        }
        assert_eq!(after, None);
        assert_eq!(keys, [at("notes/a"), at("notes/b/c")]);
        assert_eq!(*asked.lock().unwrap(), [Call::Page; 3]);
        let away = StoreError::unavailable("the test took it away");
        small.kv.fail_next(away.clone());
        assert_eq!(done(store.page(&at("notes"), None, five)), Err(away));
    }

    #[test]
    fn a_value_shorter_than_a_piece_is_its_head_alone() {
        let small = Small::default();
        let store = pieced(&small, chosen());
        for value in [&b""[..], b"fifteen bytes.."] {
            let written = done(store.set_if(&key(), value.to_vec(), None))
                .unwrap()
                .unwrap();
            let mut head_bytes = vec![0];
            head_bytes.extend(value);
            assert_eq!(small.beneath(), [(head(), head_bytes)]);
            assert_eq!(
                done(store.get(&key())).unwrap(),
                Some(Stamped {
                    value: value.to_vec(),
                    versionstamp: written.clone(),
                })
            );
            assert!(done(store.delete_if(&key(), written)).unwrap());
        }
    }

    #[test]
    fn a_longer_value_is_kept_over_numbered_keys_and_read_back_whole() {
        let small = Small::default();
        let store = pieced(&small, chosen());
        let value = long(3);
        let written = done(store.set_if(&key(), value.clone(), None))
            .unwrap()
            .unwrap();
        assert_eq!(
            small.beneath(),
            [
                (head(), split(3)),
                (piece("1"), value[..PIECE].to_vec()),
                (piece("2"), value[PIECE..2 * PIECE].to_vec()),
                (piece("3"), value[2 * PIECE..].to_vec()),
            ]
        );
        assert_eq!(
            done(small.kv.get(&head())).unwrap().unwrap().versionstamp,
            written
        );
        assert_eq!(
            done(store.get(&key())).unwrap(),
            Some(Stamped {
                value,
                versionstamp: written,
            })
        );
    }

    #[test]
    fn a_value_of_exactly_a_piece_is_kept_in_one() {
        let small = Small::default();
        let store = pieced(&small, chosen());
        let value = vec![7; PIECE];
        done(store.set_if(&key(), value.clone(), None)).unwrap();
        assert_eq!(
            small.beneath(),
            [(head(), split(1)), (piece("1"), value.clone())]
        );
        assert_eq!(done(store.get(&key())).unwrap().unwrap().value, value);
    }

    #[test]
    fn a_value_replaced_or_deleted_leaves_nothing_of_it_beneath() {
        let small = Small::default();
        let store = pieced(&small, FakeRandom::seeded(1));
        let first = done(store.set_if(&key(), long(4), None)).unwrap().unwrap();
        assert_eq!(small.beneath().len(), 5);
        let second = done(store.set_if(&key(), long(2), Some(first)))
            .unwrap()
            .unwrap();
        assert_eq!(small.beneath().len(), 3);
        let third = done(store.set_if(&key(), b"short".to_vec(), Some(second)))
            .unwrap()
            .unwrap();
        assert_eq!(small.beneath(), [(head(), b"\0short".to_vec())]);
        assert!(done(store.delete_if(&key(), third)).unwrap());
        assert_eq!(small.beneath(), []);
    }

    #[test]
    fn a_value_longer_than_its_pieces_hold_is_refused_and_nothing_is_written() {
        let small = Small::default();
        let store = pieced(&small, chosen());
        let error = done(store.set_if(&key(), vec![0; PIECE * 4 + 1], None)).unwrap_err();
        assert_eq!(error.failed(), FailedKind::Refused);
        assert_eq!(
            error.reason(),
            "the value is larger than the 64 bytes the store keeps"
        );
        assert_eq!(store.most_value(), PIECE * 4);
        assert_eq!(small.beneath(), []);
        done(store.set_if(&key(), vec![0; PIECE * 4], None))
            .unwrap()
            .unwrap();
        assert_eq!(
            done(store.get(&key())).unwrap().unwrap().value,
            vec![0; PIECE * 4]
        );
    }

    #[test]
    fn a_write_that_is_not_taken_writes_nothing() {
        let small = Small::default();
        let store = pieced(&small, chosen());
        let first = done(store.set_if(&key(), b"first".to_vec(), None))
            .unwrap()
            .unwrap();
        for expected in [None, Some(Versionstamp("another".to_owned()))] {
            assert_eq!(done(store.set_if(&key(), long(2), expected)).unwrap(), None);
        }
        assert_eq!(small.beneath(), [(head(), b"\0first".to_vec())]);
        assert!(!done(store.delete_if(&key(), Versionstamp("another".to_owned()))).unwrap());
        assert!(!done(store.delete_if(&at("nowhere"), first)).unwrap());
    }

    #[test]
    fn a_delete_another_writer_came_before_deletes_nothing_of_the_new_value() {
        let small = Small::default();
        let store = pieced(&small, chosen());
        let written = done(store.set_if(&key(), long(2), None)).unwrap().unwrap();
        let mut replaced = false;
        small.hooked(move |kv, call, at| {
            if !replaced && call == Call::Delete && at.last().map(String::as_str) == Some("0") {
                replaced = true;
                let other = pieced(kv, FakeRandom::seeded(3));
                let held = done(kv.get(&head())).unwrap().unwrap();
                done(other.set_if(&key(), b"other".to_vec(), Some(held.versionstamp)))
                    .unwrap()
                    .unwrap();
            }
        });
        assert!(!done(store.delete_if(&key(), written)).unwrap());
        *small.hook.lock().unwrap() = None;
        assert_eq!(small.beneath(), [(head(), b"\0other".to_vec())]);
    }

    #[test]
    fn a_writer_whose_swap_another_came_before_deletes_its_pieces() {
        let small = Small::default();
        let store = pieced(&small, chosen());
        small.hooked(|kv, call, at| {
            if call == Call::Set && at.last().map(String::as_str) == Some("0") {
                let other = pieced(kv, FakeRandom::seeded(3));
                done(other.set_if(&key(), b"other".to_vec(), None))
                    .unwrap()
                    .unwrap();
            }
        });
        assert_eq!(done(store.set_if(&key(), long(3), None)).unwrap(), None);
        *small.hook.lock().unwrap() = None;
        assert_eq!(small.beneath(), [(head(), b"\0other".to_vec())]);
    }

    #[test]
    fn a_swap_the_store_did_not_answer_leaves_its_pieces() {
        let small = Small::default();
        let store = pieced(&small, chosen());
        small.hooked(|kv, call, at| {
            if call == Call::Set && at.last().map(String::as_str) == Some("0") {
                kv.fail_next(StoreError::unavailable("the store went away"));
            }
        });
        let error = done(store.set_if(&key(), long(2), None)).unwrap_err();
        assert_eq!(error.failed(), FailedKind::Unavailable);
        *small.hook.lock().unwrap() = None;
        assert_eq!(
            small
                .beneath()
                .into_iter()
                .map(|(key, _)| key)
                .collect::<Vec<_>>(),
            [piece("1"), piece("2")]
        );
    }

    #[test]
    fn a_piece_that_is_not_written_takes_the_others_with_it() {
        let small = Small::default();
        let store = pieced(&small, chosen());
        small.hooked(|kv, call, at| {
            if call == Call::Set && at.last().map(String::as_str) == Some("3") {
                kv.fail_next(StoreError::unavailable("the store went away"));
            }
        });
        let error = done(store.set_if(&key(), long(3), None)).unwrap_err();
        assert_eq!(error.reason(), "the store went away");
        *small.hook.lock().unwrap() = None;
        assert_eq!(small.beneath(), []);

        let store = pieced(&small, chosen());
        small.put(&piece("2"), b"held");
        let error = done(store.set_if(&key(), long(3), None)).unwrap_err();
        assert_eq!(error.failed(), FailedKind::Refused);
        assert_eq!(
            error.reason(),
            "a piece was to be written at a key another piece holds"
        );
        assert_eq!(small.beneath(), [(piece("2"), b"held".to_vec())]);
    }

    #[test]
    fn a_source_with_no_bytes_writes_nothing() {
        let small = Small::default();
        let store = pieced(&small, FakeRandom::of([]));
        let error = done(store.set_if(&key(), long(2), None)).unwrap_err();
        assert_eq!(error.failed(), FailedKind::Unavailable);
        assert_eq!(small.beneath(), []);
        done(store.set_if(&key(), b"small".to_vec(), None))
            .unwrap()
            .unwrap();
    }

    #[test]
    fn a_piece_gone_while_its_head_stays_is_refused() {
        let small = Small::default();
        let store = pieced(&small, chosen());
        done(store.set_if(&key(), long(3), None)).unwrap();
        small.drop_key(&piece("2"));
        let error = done(store.get(&key())).unwrap_err();
        assert_eq!(error.failed(), FailedKind::Refused);
        assert_eq!(
            error.reason(),
            "a piece of a value is gone, which nothing of this store deletes"
        );
        assert_eq!(
            done(store.list(&at("notes"))).unwrap_err().reason(),
            error.reason()
        );
    }

    #[test]
    fn a_value_replaced_while_it_is_read_is_read_again() {
        let small = Small::default();
        let store = pieced(&small, FakeRandom::seeded(1));
        done(store.set_if(&key(), long(3), None)).unwrap();
        let mut replaced = false;
        small.hooked(move |kv, call, at| {
            if !replaced && call == Call::Get && at.last().map(String::as_str) == Some("2") {
                replaced = true;
                let other = pieced(kv, FakeRandom::seeded(2));
                let held = done(other.get(&key())).unwrap().unwrap();
                done(other.set_if(&key(), long(2), Some(held.versionstamp)))
                    .unwrap()
                    .unwrap();
            }
        });
        assert_eq!(done(store.get(&key())).unwrap().unwrap().value, long(2));
    }

    #[test]
    fn a_value_replaced_each_time_it_is_read_is_not_read() {
        let small = Small::default();
        let store = pieced(&small, FakeRandom::seeded(1));
        done(store.set_if(&key(), long(3), None)).unwrap();
        let mut seed = 10;
        small.hooked(move |kv, call, at| {
            if call == Call::Get && at.last().map(String::as_str) == Some("2") {
                seed += 1;
                let other = pieced(kv, FakeRandom::seeded(seed));
                let held = done(other.get(&key())).unwrap().unwrap();
                done(other.set_if(&key(), long(3), Some(held.versionstamp)))
                    .unwrap()
                    .unwrap();
            }
        });
        let error = done(store.get(&key())).unwrap_err();
        assert_eq!(error.failed(), FailedKind::Unavailable);
        assert_eq!(error.reason(), "a value was replaced each time it was read");
    }

    #[test]
    fn a_head_this_store_does_not_write_is_refused() {
        let unread = "a head is not one this store writes";
        for (written, reason) in [
            (vec![], unread),
            (vec![2], unread),
            (vec![1, 1, 2, 3], unread),
            (split(1)[..12].to_vec(), unread),
            ([split(1), vec![0]].concat(), unread),
            (split(0), unread),
            (
                split(5),
                "a value is kept in 5 pieces, and this store reads at most 4",
            ),
        ] {
            let small = Small::default();
            let store = pieced(&small, chosen());
            small.put(&head(), &written);
            for error in [
                done(store.get(&key())).unwrap_err(),
                done(store.list(&[])).unwrap_err(),
            ] {
                assert_eq!(error.failed(), FailedKind::Refused);
                assert_eq!(error.reason(), reason, "{written:?}");
            }
            // A head it cannot read is replaced and deleted all the same,
            // at its versionstamp, and nothing else is touched.
            small.put(&piece("1"), b"left");
            let held = done(small.kv.get(&head())).unwrap().unwrap();
            let again = done(store.set_if(&key(), b"mine".to_vec(), Some(held.versionstamp)))
                .unwrap()
                .unwrap();
            assert!(done(store.delete_if(&key(), again)).unwrap());
            small.put(&head(), &written);
            let held = done(small.kv.get(&head())).unwrap().unwrap();
            assert!(done(store.delete_if(&key(), held.versionstamp)).unwrap());
            assert_eq!(small.beneath(), [(piece("1"), b"left".to_vec())]);
        }
    }

    #[test]
    fn a_listing_joins_each_value_under_the_prefix_and_nothing_else() {
        let small = Small::default();
        let store = pieced(&small, FakeRandom::seeded(4));
        let made = [
            (at("notes/a"), long(3)),
            (at("notes/a/0"), b"zero".to_vec()),
            (at("notes/b/1"), long(2)),
        ];
        for (key, value) in &made {
            done(store.set_if(key, value.clone(), None))
                .unwrap()
                .unwrap();
        }
        done(store.set_if(&at("notes"), long(2), None)).unwrap();
        done(store.set_if(&at("other"), long(2), None)).unwrap();
        let mut listed = done(store.list(&at("notes"))).unwrap();
        listed.sort_by(|one, other| one.key.cmp(&other.key));
        let expected: Vec<Pair> = made
            .into_iter()
            .map(|(key, value)| Pair { key, value })
            .collect();
        assert_eq!(listed, expected);
        assert_eq!(done(store.list(&at("nowhere"))).unwrap(), []);
    }

    #[test]
    fn a_value_changed_while_it_is_listed_is_read_by_itself_or_left_out() {
        let small = Small::default();
        let store = pieced(&small, chosen());
        let gone = at("notes/b");
        // Two heads whose pieces are not written yet, as a store with no
        // snapshot lists them between a writer's swap and its pieces' read.
        small.put(&head(), &split(3));
        small.put(&at("notes/b/0"), &split(1));
        small.hooked(move |kv, call, _| {
            if call == Call::List {
                let other = pieced(kv, FakeRandom::seeded(6));
                let held = done(kv.get(&head())).unwrap().unwrap();
                done(other.set_if(&key(), long(2), Some(held.versionstamp)))
                    .unwrap()
                    .unwrap();
                let gone = at("notes/b");
                let held = done(kv.get(&at("notes/b/0"))).unwrap().unwrap();
                assert!(done(other.delete_if(&gone, held.versionstamp)).unwrap());
            }
        });
        assert_eq!(
            done(store.list(&at("notes"))).unwrap(),
            [Pair {
                key: key(),
                value: long(2),
            }]
        );
        assert_eq!(done(store.get(&gone)).unwrap(), None);
    }

    #[test]
    fn a_store_needs_room_for_a_head_and_a_piece() {
        assert_eq!(Pieced::<(), ()>::LEAST, 13);
        for (piece, most) in [(12, 4), (0, 4), (13, 0)] {
            assert_eq!(Pieced::new((), (), piece, most).err(), Some(NoRoom));
        }
        let store = Pieced::new((), (), 13, 1).unwrap();
        assert_eq!((store.piece(), store.most()), (13, 1));
        let wider = Pieced::new((), (), 20, 3).unwrap();
        assert_eq!((wider.piece(), wider.most()), (20, 3));
        assert_eq!(NoRoom.kind(), "no_room");
        assert_eq!(
            NoRoom.to_string(),
            "a piece holds at least the 13 bytes of a head, and a value is kept in at least one piece"
        );
        assert_eq!(format!("{store:?}"), "Pieced { piece: 13, most: 1, .. }");
    }

    /// A batch that replaces [`key`] at `was` with a value of two pieces
    /// and makes `notes/b` with one of three.
    fn batch(was: Versionstamp) -> Vec<Write> {
        vec![
            Write::Set {
                key: key(),
                value: long(2),
                expected: Some(was),
            },
            Write::Set {
                key: at("notes/b"),
                value: long(3),
                expected: None,
            },
        ]
    }

    #[test]
    fn a_batch_writes_every_value_in_pieces_and_clears_those_it_replaced() {
        let small = Small::default();
        let store = pieced(&small, FakeRandom::seeded(7));
        assert_eq!(store.together(), small.together());
        let was = done(store.set_if(&key(), long(4), None)).unwrap().unwrap();
        let written = done(store.write_together(batch(was))).unwrap();
        let Together::Written(stamps) = written else {
            panic!("the batch was not written: {written:?}");
        };
        let a = done(store.get(&key())).unwrap().unwrap();
        let b = done(store.get(&at("notes/b"))).unwrap().unwrap();
        assert_eq!((a.value, b.value), (long(2), long(3)));
        assert_eq!(stamps, [Some(a.versionstamp), Some(b.versionstamp)]);
        // Two heads, and two and three pieces: none of the four replaced.
        assert_eq!(small.beneath().len(), 7);
    }

    /// A key that is only checked is held by its head, and keeps its pieces.
    #[test]
    fn a_batch_holds_what_it_checks_by_its_head_and_leaves_its_pieces() {
        let small = Small::default();
        let store = pieced(&small, FakeRandom::seeded(7));
        let was = done(store.set_if(&key(), long(4), None)).unwrap().unwrap();
        let before = small.beneath();
        let batch = |expected: Option<Versionstamp>| {
            vec![
                Write::Check {
                    key: key(),
                    expected,
                },
                Write::Check {
                    key: at("notes/c"),
                    expected: None,
                },
                Write::Set {
                    key: at("notes/b"),
                    value: long(3),
                    expected: None,
                },
            ]
        };
        let moved = done(store.write_together(batch(None))).unwrap();
        assert_eq!(moved, Together::moved(&batch(None), 0).unwrap());
        assert_eq!(small.beneath(), before);
        let Together::Written(stamps) =
            done(store.write_together(batch(Some(was.clone())))).unwrap()
        else {
            panic!("the batch was not written");
        };
        let b = done(store.get(&at("notes/b"))).unwrap().unwrap();
        assert_eq!(stamps, [None, None, Some(b.versionstamp)]);
        let a = done(store.get(&key())).unwrap().unwrap();
        assert_eq!((a.value, a.versionstamp), (long(4), was.clone()));
        // Two heads, and four and three pieces.
        assert_eq!(small.beneath().len(), 9);

        // A head that moves after it was read moves the batch beneath.
        small.hooked(|kv, call, at| {
            if call == Call::Together && at == head() {
                let held = done(kv.get(at)).unwrap().map(|held| held.versionstamp);
                done(kv.set_if(at, vec![0], held)).unwrap().unwrap();
            }
        });
        let raced = vec![
            Write::Check {
                key: key(),
                expected: Some(was.clone()),
            },
            Write::Delete {
                key: at("notes/b"),
                expected: stamps[2].clone().unwrap(),
            },
        ];
        let moved = done(store.write_together(raced.clone())).unwrap();
        assert_eq!(moved, Together::moved(&raced, 0).unwrap());
        assert!(done(store.get(&at("notes/b"))).unwrap().is_some());
    }

    #[test]
    fn a_batch_whose_head_moved_before_it_was_read_writes_no_piece() {
        let small = Small::default();
        let store = pieced(&small, FakeRandom::seeded(7));
        let was = done(store.set_if(&key(), long(2), None)).unwrap().unwrap();
        done(store.set_if(&key(), long(3), Some(was.clone())))
            .unwrap()
            .unwrap();
        let before = small.beneath();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let noted = Arc::clone(&asked);
        small.hooked(move |_, call, _| noted.lock().unwrap().push(call));
        let moved = done(store.write_together(batch(was))).unwrap();
        assert_eq!(
            moved,
            Together::Moved {
                place: 0,
                key: key()
            }
        );
        assert_eq!(small.beneath(), before);
        assert_eq!(*asked.lock().unwrap(), [Call::Get]);
    }

    #[test]
    fn a_batch_whose_head_moved_after_it_was_read_deletes_its_pieces() {
        let small = Small::default();
        let store = pieced(&small, FakeRandom::seeded(7));
        let was = done(store.set_if(&key(), long(2), None)).unwrap().unwrap();
        let before: Vec<Vec<String>> = small.beneath().into_iter().map(|(at, _)| at).collect();
        // Another writer swaps the head as the batch hands its heads on.
        small.hooked(|kv, call, at| {
            if call == Call::Together && at == head() {
                let held = done(kv.get(at)).unwrap().map(|held| held.versionstamp);
                done(kv.set_if(at, vec![0], held)).unwrap().unwrap();
            }
        });
        let moved = done(store.write_together(batch(was))).unwrap();
        assert_eq!(
            moved,
            Together::Moved {
                place: 0,
                key: key()
            }
        );
        let after: Vec<Vec<String>> = small.beneath().into_iter().map(|(at, _)| at).collect();
        assert_eq!(after, before, "a piece of the batch was left beneath");
        assert_eq!(done(store.get(&at("notes/b"))).unwrap(), None);
    }

    #[test]
    fn a_batch_the_store_beneath_refuses_deletes_its_pieces_and_one_it_did_not_answer_keeps_them() {
        let small = Small::default();
        let store = pieced(&small, FakeRandom::seeded(7));
        let was = done(store.set_if(&key(), long(2), None)).unwrap().unwrap();
        let before = small.beneath();
        let batch = || {
            vec![
                Write::Set {
                    key: at("notes/b"),
                    value: long(3),
                    expected: None,
                },
                Write::Delete {
                    key: key(),
                    expected: was.clone(),
                },
            ]
        };
        for (error, left) in [
            (StoreError::refused("the test refused it"), 0),
            (StoreError::unavailable("the test took it away"), 3),
        ] {
            let failed = error.clone();
            small.hooked(move |kv, call, _| {
                if call == Call::Together {
                    kv.fail_next(failed.clone());
                }
            });
            assert_eq!(done(store.write_together(batch())), Err(error));
            // The pieces of a batch the store refused are deleted, and
            // those of one it did not answer, which it may have kept, are
            // left where they are.
            assert_eq!(small.beneath().len(), before.len() + left);
        }
    }

    #[test]
    fn a_batch_whose_piece_cannot_be_written_deletes_the_pieces_of_the_others() {
        let small = Small::default();
        let store = pieced(&small, FakeRandom::seeded(7));
        let was = done(store.set_if(&key(), long(2), None)).unwrap().unwrap();
        let before = small.beneath();
        small.hooked(|kv, call, at| {
            if call == Call::Set && at.get(1).map(String::as_str) == Some("b") {
                kv.fail_next(StoreError::refused("the test refused it"));
            }
        });
        let refused = done(store.write_together(batch(was))).unwrap_err();
        assert_eq!(refused, StoreError::refused("the test refused it"));
        assert_eq!(
            small.beneath(),
            before,
            "a piece of the batch was left beneath"
        );
    }

    #[test]
    fn a_batch_with_a_key_or_a_value_too_long_to_keep_asks_nothing_of_the_store() {
        let small = Small::default();
        let store = pieced(&small, FakeRandom::seeded(7));
        small.hooked(|_, call, at| panic!("the store was asked {call:?} at {at:?}"));
        let long_key = vec!["k".repeat(MOST_KEY_BYTES - 1)];
        for (key, value, why) in [
            (at("notes/b"), long(5), "the value is larger than"),
            (long_key, long(1), "the key is longer than"),
        ] {
            let batch = vec![
                Write::Set {
                    key: self::key(),
                    value: long(2),
                    expected: None,
                },
                Write::Set {
                    key,
                    value,
                    expected: None,
                },
            ];
            let refused = done(store.write_together(batch)).unwrap_err();
            assert_eq!(refused.failed(), FailedKind::Refused);
            assert!(refused.reason().starts_with(why), "{refused}");
        }
    }

    /// The store in memory, whose batches each move at a write they were
    /// not given, as a store written wrong may say.
    struct Astray(FakeKv);

    impl Kv for Astray {
        async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
            self.0.get(key).await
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

        fn together(&self) -> usize {
            self.0.together()
        }

        fn write_together(
            &self,
            writes: Vec<Write>,
        ) -> impl Future<Output = Result<Together, StoreError>> + Send {
            let place = writes.len();
            std::future::ready(Ok(Together::Moved {
                place,
                key: at("elsewhere"),
            }))
        }
    }

    #[test]
    fn a_store_beneath_that_moves_at_a_write_it_was_not_given_is_refused() {
        let store = pieced(Astray(FakeKv::default()), FakeRandom::seeded(7));
        let batch = vec![Write::Set {
            key: key(),
            value: long(2),
            expected: None,
        }];
        let refused = done(store.write_together(batch)).unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Refused);
        assert!(refused.reason().contains("not given"), "{refused}");
    }
}
