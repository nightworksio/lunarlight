//! A sealed store over the key-value store in memory: what reaches the store
//! is sealed, what comes back is opened, and what was moved, changed or
//! sealed by another does not open.

#[cfg(test)]
mod brief;

#[cfg(test)]
mod sealed {
    use std::future::{Future, ready};

    use lunarlight_crypto::{
        Algorithm, CryptoError, NONCE_LENGTH, SEALED_SALT_LENGTH, Sealer, Sealing, SharedKey,
        TAG_LENGTH,
    };
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_secret::Secret;
    use lunarlight_store::{
        Change, Cursor, FailedKind, Kv, MemoryKv, Page, PageSize, Pair, Record, Records, Sealed,
        Stamped, StoreError, Together, Versionstamp, Write,
    };
    use lunarlight_testkit::conformance::{kv_conformance, reads_a_longer_key};
    use lunarlight_testkit::{FakeCrypto, FakeKv, FakeRandom, answered};

    use crate::brief::Brief;

    const PURPOSE: &str = "sessions";
    const PLAIN: &[u8] = b"what the application keeps";

    /// What `future` answers: every store and sealer here answers at once.
    fn done<F: Future>(future: F) -> F::Output {
        answered(future).unwrap()
    }

    fn key() -> Vec<String> {
        vec!["sessions".to_owned(), "a".to_owned()]
    }

    /// What a value under [`key`] is bound to.
    const BOUND: &[u8] = b"\0\0\0\0\0\0\0\x08sessions\0\0\0\0\0\0\0\x01a";

    /// A key of thirty-two bytes that are all `byte`, read from a secret
    /// named `STORE_KEY`.
    fn shared(byte: u8) -> SharedKey {
        SharedKey::new(Secret::named("STORE_KEY", vec![byte; 32])).unwrap()
    }

    /// `kv`, sealed under the key these tests seal with.
    fn sealed(kv: &FakeKv) -> Sealed<&FakeKv, FakeCrypto> {
        Sealed::new(kv, FakeCrypto::new(), shared(7), PURPOSE)
    }

    /// A store that holds [`PLAIN`] sealed under [`key`].
    fn holding() -> FakeKv {
        let kv = FakeKv::default();
        done(sealed(&kv).set_if(&key(), PLAIN.to_vec(), None)).unwrap();
        kv
    }

    /// What `kv` itself holds under `key`.
    fn raw(kv: &FakeKv, key: &[String]) -> Vec<u8> {
        done(kv.get(key)).unwrap().unwrap().value
    }

    /// Why a value does not open under the key these tests seal with.
    fn unopened() -> StoreError {
        StoreError::refused(CryptoError::Unsealed {
            name: Some("STORE_KEY".to_owned()),
        })
    }

    #[test]
    fn a_value_sealed_under_a_longer_key_is_read_moved_and_deleted() {
        let kv = FakeKv::default();
        let longer = vec!["sessions".to_owned(), "k".repeat(200)];
        done(sealed(&kv).set_if(&longer, PLAIN.to_vec(), None)).unwrap();
        let brief = Sealed::new(Brief(&kv), FakeCrypto::new(), shared(7), PURPOSE);
        assert_eq!(
            brief.keeps(&longer).err(),
            lunarlight_store::key_held(&longer, 128).err()
        );
        assert_eq!(done(reads_a_longer_key(&brief, &longer, PLAIN)), Ok(()));
    }

    #[test]
    fn a_sealed_store_is_a_store() {
        let kv = FakeKv::default();
        assert_eq!(done(kv_conformance().run(&sealed(&kv))), Ok(()));
        assert!(sealed(&kv).one_wins());
        assert!(!sealed(&FakeKv::unproven()).one_wins());
        let random = lunarlight_testkit::FakeRandom::seeded(7);
        let pieced = lunarlight_store::Pieced::new(&kv, random, 16, 4).unwrap();
        assert_eq!(
            Sealed::new(&pieced, FakeCrypto::new(), shared(7), PURPOSE).most_key(),
            pieced.most_key()
        );
    }

    /// A store that names no largest value.
    struct Unbounded;

    impl Kv for Unbounded {
        fn get(
            &self,
            _: &[String],
        ) -> impl Future<Output = Result<Option<Stamped>, StoreError>> + Send {
            ready(Ok(None))
        }

        fn set_if(
            &self,
            _: &[String],
            _: Vec<u8>,
            _: Option<Versionstamp>,
        ) -> impl Future<Output = Result<Option<Versionstamp>, StoreError>> + Send {
            ready(Ok(None))
        }

        fn delete_if(
            &self,
            _: &[String],
            _: Versionstamp,
        ) -> impl Future<Output = Result<bool, StoreError>> + Send {
            ready(Ok(false))
        }

        fn list(&self, _: &[String]) -> impl Future<Output = Result<Vec<Pair>, StoreError>> + Send {
            ready(Ok(Vec::new()))
        }
    }

    #[test]
    fn the_largest_value_is_the_largest_the_store_beneath_holds_sealed() {
        let around = SEALED_SALT_LENGTH + NONCE_LENGTH + TAG_LENGTH;
        let kv = FakeKv::keeping(around + 7);
        let store = sealed(&kv);
        assert_eq!(store.most_value(), 7);
        let whole = done(store.set_if(&key(), vec![1; 7], None)).unwrap();
        let over = done(store.set_if(&key(), vec![1; 8], whole)).unwrap_err();
        assert_eq!(over.failed(), FailedKind::Refused);
        // One that holds less than the seal adds holds no value, and one that
        // names no bound has none here.
        assert_eq!(sealed(&FakeKv::keeping(around - 1)).most_value(), 0);
        let unbounded = Sealed::new(Unbounded, FakeCrypto::new(), shared(7), PURPOSE);
        assert_eq!(unbounded.most_value(), usize::MAX);
    }

    #[test]
    fn what_reaches_the_store_is_sealed_and_what_comes_back_is_opened() {
        let kv = FakeKv::default();
        let store = sealed(&kv);
        assert_eq!(done(store.get(&key())), Ok(None));
        let written = done(store.set_if(&key(), PLAIN.to_vec(), None)).unwrap();

        let beneath = done(kv.get(&key())).unwrap().unwrap();
        assert_eq!(Some(&beneath.versionstamp), written.as_ref());
        let around = SEALED_SALT_LENGTH + NONCE_LENGTH + TAG_LENGTH;
        assert_eq!(beneath.value.len(), around + PLAIN.len());
        assert!(
            !beneath
                .value
                .windows(PLAIN.len())
                .any(|window| window == PLAIN)
        );

        let held = done(store.get(&key())).unwrap().unwrap();
        assert_eq!(held.value, PLAIN);
        assert_eq!(held.versionstamp, beneath.versionstamp);
    }

    #[test]
    fn a_value_is_sealed_for_the_purpose_and_bound_to_its_key() {
        let kv = holding();
        let sealing = Sealing::new(PURPOSE, BOUND);
        let opened = done(FakeCrypto::new().open(&shared(7), sealing, &raw(&kv, &key()))).unwrap();
        assert_eq!(opened.expose(), PLAIN);

        let other = vec!["sessions".to_owned(), "b".to_owned()];
        let bound = b"\0\0\0\0\0\0\0\x08sessions\0\0\0\0\0\0\0\x01b";
        let sealing = Sealing::new(PURPOSE, bound);
        let by_hand =
            done(FakeCrypto::new().seal(&shared(7), sealing, b"sealed elsewhere")).unwrap();
        done(kv.set_if(&other, by_hand, None)).unwrap();
        let held = done(sealed(&kv).get(&other)).unwrap().unwrap();
        assert_eq!(held.value, b"sealed elsewhere");
    }

    #[test]
    fn a_sealed_value_moved_to_another_key_does_not_open() {
        let kv = holding();
        let moved = vec!["sessions".to_owned(), "b".to_owned()];
        done(kv.set_if(&moved, raw(&kv, &key()), None)).unwrap();
        let store = sealed(&kv);
        assert_eq!(done(store.get(&moved)), Err(unopened()));
        assert_eq!(
            done(store.list(&["sessions".to_owned()])),
            Err(unopened()),
            "a listing does not leave out what it cannot open"
        );
        assert_eq!(done(store.get(&key())).unwrap().unwrap().value, PLAIN);
    }

    #[test]
    fn keys_whose_parts_run_together_alike_are_bound_apart() {
        let kv = FakeKv::default();
        let store = sealed(&kv);
        let one = vec!["ab".to_owned(), "c".to_owned()];
        let other = vec!["a".to_owned(), "bc".to_owned()];
        done(store.set_if(&one, PLAIN.to_vec(), None)).unwrap();
        done(kv.set_if(&other, raw(&kv, &one), None)).unwrap();
        assert_eq!(done(store.get(&other)), Err(unopened()));
    }

    #[test]
    fn a_value_that_was_changed_does_not_open() {
        let kv = holding();
        let held = done(kv.get(&key())).unwrap().unwrap();
        let mut changed = held.value.clone();
        *changed.last_mut().unwrap() ^= 1;
        let stamp = done(kv.set_if(&key(), changed, Some(held.versionstamp)))
            .unwrap()
            .unwrap();
        assert_eq!(done(sealed(&kv).get(&key())), Err(unopened()));

        let cut = held.value.get(..5).unwrap().to_vec();
        let stamp = done(kv.set_if(&key(), cut, Some(stamp))).unwrap().unwrap();
        assert_eq!(done(sealed(&kv).get(&key())), Err(unopened()));

        done(kv.set_if(&key(), PLAIN.to_vec(), Some(stamp))).unwrap();
        assert_eq!(
            done(sealed(&kv).get(&key())),
            Err(unopened()),
            "a value nobody sealed is not handed on"
        );
    }

    #[test]
    fn a_value_does_not_open_under_another_key_or_for_another_purpose() {
        let kv = holding();
        let other_key = Sealed::new(&kv, FakeCrypto::new(), shared(8), PURPOSE);
        assert_eq!(done(other_key.get(&key())), Err(unopened()));
        let other_purpose = Sealed::new(&kv, FakeCrypto::new(), shared(7), "tokens");
        assert_eq!(done(other_purpose.get(&key())), Err(unopened()));
    }

    #[test]
    fn what_does_not_open_is_a_refusal_that_quotes_no_value() {
        let error = unopened();
        assert_eq!(error.failed(), FailedKind::Refused);
        assert_eq!(
            error.reason(),
            "what was sealed under the key STORE_KEY cannot be opened: it was sealed under another key, for another purpose or bound to other data, or changed since"
        );
    }

    #[test]
    fn a_key_whose_value_does_not_open_can_still_be_deleted() {
        let kv = holding();
        let other_key = Sealed::new(&kv, FakeCrypto::new(), shared(8), PURPOSE);
        let stamp = done(kv.get(&key())).unwrap().unwrap().versionstamp;
        assert_eq!(done(other_key.delete_if(&key(), stamp)), Ok(true));
        assert_eq!(done(kv.get(&key())), Ok(None));
    }

    #[test]
    fn the_keys_are_read_without_a_value_opened() {
        let kv = holding();
        let other_key = Sealed::new(&kv, FakeCrypto::new(), shared(8), PURPOSE);
        let prefix = ["sessions".to_owned()];
        assert_eq!(done(other_key.list(&prefix)), Err(unopened()));
        assert_eq!(done(other_key.keys(&prefix)), Ok(vec![key()]));
        let away = StoreError::unavailable("the test took it away");
        kv.fail_next(away.clone());
        assert_eq!(done(other_key.keys(&prefix)), Err(away));
    }

    /// The store in memory, which answers a page and neither a list nor
    /// the keys alone.
    #[derive(Default)]
    struct PagesAlone(FakeKv);

    impl Kv for PagesAlone {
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

        fn list(&self, _: &[String]) -> impl Future<Output = Result<Vec<Pair>, StoreError>> + Send {
            ready(Err(StoreError::unavailable("a page reads no list")))
        }

        async fn page(
            &self,
            prefix: &[String],
            after: Option<Cursor>,
            size: PageSize,
        ) -> Result<Page, StoreError> {
            self.0.page(prefix, after, size).await
        }
    }

    #[test]
    fn a_page_is_the_store_s_beneath_without_a_value_opened() {
        let beneath = PagesAlone::default();
        let store = Sealed::new(&beneath, FakeCrypto::new(), shared(7), PURPOSE);
        let session = |name: &str| vec!["sessions".to_owned(), name.to_owned()];
        for name in ["c", "a"] {
            done(store.set_if(&session(name), PLAIN.to_vec(), None)).unwrap();
        }
        // A value that does not open is at a key all the same.
        done(beneath.set_if(&session("b"), b"sealed by nobody".to_vec(), None)).unwrap();
        let prefix = ["sessions".to_owned()];
        let two = PageSize::new(2).unwrap();
        let first = done(store.page(&prefix, None, two)).unwrap();
        assert_eq!(first.keys, [session("a"), session("b")]);
        assert_eq!(first.next, Cursor::after(&prefix, &session("b")).ok());
        assert!(first.next.is_some());
        let last = done(store.page(&prefix, first.next, two)).unwrap();
        assert_eq!(
            last,
            Page {
                keys: vec![session("c")],
                next: None,
            }
        );
        let away = StoreError::unavailable("the test took it away");
        beneath.0.fail_next(away.clone());
        assert_eq!(done(store.page(&prefix, None, two)), Err(away));
    }

    #[test]
    fn a_listing_opens_every_value_under_the_prefix() {
        let kv = FakeKv::default();
        let store = sealed(&kv);
        let under = |name: &str| vec!["sessions".to_owned(), name.to_owned()];
        done(store.set_if(&under("a"), b"one".to_vec(), None)).unwrap();
        done(store.set_if(&under("b"), b"two".to_vec(), None)).unwrap();
        done(store.set_if(&["elsewhere".to_owned()], b"three".to_vec(), None)).unwrap();
        let mut listed: Vec<(Vec<String>, Vec<u8>)> = done(store.list(&["sessions".to_owned()]))
            .unwrap()
            .into_iter()
            .map(|pair| (pair.key, pair.value))
            .collect();
        listed.sort();
        assert_eq!(
            listed,
            [(under("a"), b"one".to_vec()), (under("b"), b"two".to_vec())]
        );
    }

    #[test]
    fn a_value_that_cannot_be_sealed_does_not_reach_the_store() {
        let kv = FakeKv::default();
        // A host with no cipher.
        let crypto = FakeCrypto::new();
        crypto.fail_next(CryptoError::Unsealable {
            name: Some("STORE_KEY".to_owned()),
        });
        let store = Sealed::new(&kv, &crypto, shared(7), PURPOSE);
        let refused = done(store.set_if(&key(), PLAIN.to_vec(), None)).unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Refused);
        assert_eq!(
            refused.reason(),
            "nothing can be sealed under the key STORE_KEY here"
        );
        assert_eq!(done(kv.get(&key())), Ok(None));
    }

    #[test]
    fn a_store_that_fails_fails_the_sealed_store_as_it_failed() {
        let away = StoreError::unavailable("the test took it away");
        let kv = holding();
        let store = sealed(&kv);
        kv.fail_next(away.clone());
        assert_eq!(done(store.get(&key())), Err(away.clone()));
        kv.fail_next(away.clone());
        assert_eq!(
            done(store.set_if(&key(), PLAIN.to_vec(), None)),
            Err(away.clone())
        );
        kv.fail_next(away.clone());
        assert_eq!(done(store.list(&[])), Err(away.clone()));
        let stamp = done(kv.get(&key())).unwrap().unwrap().versionstamp;
        kv.fail_next(away.clone());
        assert_eq!(done(store.delete_if(&key(), stamp)), Err(away));
        assert_eq!(done(store.get(&key())).unwrap().unwrap().value, PLAIN);
    }

    #[test]
    fn a_write_is_made_only_at_the_versionstamp_it_names() {
        let kv = holding();
        let store = sealed(&kv);
        assert_eq!(done(store.set_if(&key(), b"late".to_vec(), None)), Ok(None));
        assert_eq!(done(store.get(&key())).unwrap().unwrap().value, PLAIN);
    }

    #[test]
    fn a_sealed_store_prints_the_name_of_its_key_and_never_its_bytes() {
        let kv = FakeKv::default();
        let key = SharedKey::new(Secret::named("STORE_KEY", b"0123456789abcdef".to_vec())).unwrap();
        let store = Sealed::new(&kv, FakeCrypto::new(), key, PURPOSE);
        let printed = format!("{store:?}");
        assert_eq!(
            printed,
            "Sealed { key: SharedKey([REDACTED:STORE_KEY]), purpose: \"sessions\", .. }"
        );
        assert!(!printed.contains("0123456789abcdef"));

        let unnamed = SharedKey::new(Secret::new(b"0123456789abcdef".to_vec())).unwrap();
        let printed = format!(
            "{:#?}",
            Sealed::new(&kv, FakeCrypto::new(), unnamed, PURPOSE)
        );
        assert!(printed.contains("[REDACTED]"), "{printed}");
        assert!(!printed.contains("0123456789abcdef"), "{printed}");
    }

    /// A number kept as its decimal digits.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct Count(u64);

    impl Record for Count {
        fn to_bytes(&self) -> Result<Vec<u8>, lunarlight_store::Unfit> {
            Ok(self.0.to_string().into_bytes())
        }

        fn from_bytes(bytes: &[u8]) -> Result<Self, lunarlight_store::Unfit> {
            std::str::from_utf8(bytes)
                .ok()
                .and_then(|digits| digits.parse().ok())
                .map(Self)
                .ok_or_else(|| lunarlight_store::Unfit::new("a count is written in digits"))
        }
    }

    #[test]
    fn typed_records_are_kept_sealed() {
        let kv = FakeKv::default();
        let records = Records::new(sealed(&kv));
        let one_more = |held: Option<Count>| Change::Keep(Count(held.map_or(1, |held| held.0 + 1)));
        assert_eq!(
            done(records.update(&key(), one_more)),
            Ok(Change::Keep(Count(1)))
        );
        assert_eq!(
            done(records.update(&key(), one_more)),
            Ok(Change::Keep(Count(2)))
        );
        assert_eq!(done(records.get(&key())), Ok(Some(Count(2))));
        let around = SEALED_SALT_LENGTH + NONCE_LENGTH + TAG_LENGTH;
        assert_eq!(raw(&kv, &key()).len(), around + 1);
        assert_eq!(done(records.remove(&key())), Ok(true));
        assert_eq!(done(kv.get(&key())), Ok(None));
    }

    #[test]
    fn a_batch_reaches_the_store_sealed_each_value_for_its_key() {
        let kv = MemoryKv::new();
        let store = Sealed::new(&kv, FakeCrypto::new(), shared(7), PURPOSE);
        assert_eq!(store.together(), kv.together());
        let other = vec!["sessions".to_owned(), "b".to_owned()];
        let made = done(store.set_if(&other, b"gone".to_vec(), None)).unwrap();
        let batch = vec![
            Write::Set {
                key: key(),
                value: PLAIN.to_vec(),
                expected: None,
            },
            Write::Delete {
                key: other.clone(),
                expected: made.unwrap(),
            },
        ];
        let Together::Written(written) = done(store.write_together(batch)).unwrap() else {
            panic!("the batch was not written");
        };
        let beneath = done(kv.get(&key())).unwrap().unwrap();
        assert_eq!(written, [Some(beneath.versionstamp.clone()), None]);
        let around = SEALED_SALT_LENGTH + NONCE_LENGTH + TAG_LENGTH;
        assert_eq!(beneath.value.len(), around + PLAIN.len());
        let sealing = Sealing::new(PURPOSE, BOUND);
        let opened = done(FakeCrypto::new().open(&shared(7), sealing, &beneath.value)).unwrap();
        assert_eq!(opened.expose(), PLAIN);
        assert_eq!(done(store.get(&other)), Ok(None));
        // A key that is only checked is handed on as it is.
        let checks = vec![
            Write::Check {
                key: key(),
                expected: None,
            },
            Write::Check {
                key: other,
                expected: None,
            },
        ];
        let moved = Together::moved(&checks, 0).unwrap();
        assert_eq!(done(store.write_together(checks.clone())), Ok(moved));
        let rest = checks[1..].to_vec();
        assert_eq!(
            done(store.write_together(rest)),
            Ok(Together::Written(vec![None]))
        );
    }

    /// [`PLAIN`] as a store held it at [`key`] in the earlier form, sealed
    /// by Node's OpenSSL under [`shared`]'s key of sevens for [`PURPOSE`],
    /// bound to [`BOUND`].
    const EARLIER: [u8; 54] = [
        0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x03, 0xf6, 0x9c,
        0xf4, 0x9d, 0x32, 0x83, 0xca, 0xf9, 0x30, 0xc0, 0xcb, 0xb3, 0x85, 0x7b, 0xd2, 0x64, 0xfc,
        0x06, 0xbf, 0xc9, 0x73, 0xad, 0xa8, 0x38, 0x02, 0x7a, 0x38, 0xcc, 0xc8, 0x6c, 0xf6, 0xa0,
        0xce, 0xbc, 0x79, 0x86, 0x3a, 0xb9, 0x9b, 0xaf, 0xfa,
    ];

    /// `two`, so held at `sessions`, `b`.
    const EARLIER_OF_B: [u8; 31] = [
        0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b, 0xce, 0x6d, 0xf0,
        0x9f, 0xf0, 0xaf, 0x19, 0x5f, 0x44, 0xca, 0xc9, 0x0f, 0xef, 0x6c, 0x6c, 0xb3, 0x61, 0x85,
        0x0f,
    ];

    /// A store over `kv` that seals with `key`, with the cryptography done.
    fn real(kv: &FakeKv, key: SharedKey) -> Sealed<&FakeKv, RustCrypto<FakeRandom>> {
        Sealed::new(kv, RustCrypto::new(FakeRandom::seeded(3)), key, PURPOSE)
    }

    #[test]
    fn a_value_of_the_earlier_form_is_read_where_the_store_is_told_so_and_written_anew() {
        let kv = FakeKv::default();
        let other = vec!["sessions".to_owned(), "b".to_owned()];
        done(kv.set_if(&key(), EARLIER.to_vec(), None)).unwrap();
        done(kv.set_if(&other, EARLIER_OF_B.to_vec(), None)).unwrap();
        let store = real(&kv, shared(7)).opening_earlier();
        let held = done(store.get(&key())).unwrap().unwrap();
        assert_eq!(held.value, PLAIN);
        let mut listed: Vec<Vec<u8>> = done(store.list(&["sessions".to_owned()]))
            .unwrap()
            .into_iter()
            .map(|pair| pair.value)
            .collect();
        listed.sort();
        assert_eq!(listed, [b"two".to_vec(), PLAIN.to_vec()]);
        assert_eq!(
            raw(&kv, &key()),
            EARLIER,
            "a value only read stays as it is"
        );

        // What is written is opened by a store that is not told.
        done(store.set_if(&key(), held.value, Some(held.versionstamp)))
            .unwrap()
            .unwrap();
        let strict = real(&kv, shared(7));
        assert_eq!(done(strict.get(&key())).unwrap().unwrap().value, PLAIN);
        assert_eq!(done(store.get(&key())).unwrap().unwrap().value, PLAIN);
        assert_eq!(done(strict.get(&other)), Err(unopened()));
        assert_eq!(done(strict.list(&["sessions".to_owned()])), Err(unopened()));
    }

    #[test]
    fn a_value_of_the_earlier_form_opens_under_its_key_at_its_place_alone() {
        let kv = FakeKv::default();
        done(kv.set_if(&key(), EARLIER.to_vec(), None)).unwrap();
        let moved = vec!["sessions".to_owned(), "b".to_owned()];
        done(kv.set_if(&moved, EARLIER.to_vec(), None)).unwrap();
        let told = |key| real(&kv, key).opening_earlier();
        assert_eq!(done(told(shared(8)).get(&key())), Err(unopened()));
        assert_eq!(done(told(shared(7)).get(&moved)), Err(unopened()));
        let crypto = RustCrypto::new(FakeRandom::seeded(3));
        let tokens = Sealed::new(&kv, crypto, shared(7), "tokens").opening_earlier();
        assert_eq!(done(tokens.get(&key())), Err(unopened()));
        assert_eq!(raw(&kv, &key()), EARLIER);
    }

    #[test]
    fn a_host_that_does_not_open_is_not_asked_for_the_earlier_form() {
        let kv = FakeKv::default();
        let earlier = FakeCrypto::sealed_earlier(&shared(7), Sealing::new(PURPOSE, BOUND), PLAIN);
        done(kv.set_if(&key(), earlier, None)).unwrap();
        let crypto = FakeCrypto::new();
        let store = Sealed::new(&kv, &crypto, shared(7), PURPOSE).opening_earlier();
        let told = CryptoError::Unsupported {
            algorithm: Algorithm::Ed25519,
        };
        crypto.fail_next(told.clone());
        assert_eq!(done(store.get(&key())), Err(StoreError::refused(told)));
        assert_eq!(done(store.get(&key())).unwrap().unwrap().value, PLAIN);
    }
}
