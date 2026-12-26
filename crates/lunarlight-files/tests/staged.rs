//! Files staged in a bucket, as uploads in parts.

#[cfg(test)]
mod staged {
    use std::future::pending;
    use std::sync::Arc;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use lunarlight_files::{
        Below, DynStaged, FilesErrorKind, Kept, Keys, ObjectFiles, Objects, ObjectsError,
        PartedObjects, StagedFiles as _, Unfinished,
    };
    use lunarlight_testkit::conformance::staged_conformance;
    use lunarlight_testkit::{FakeObjects, answered};

    /// Files in a bucket whose parts are four bytes long.
    type Files = ObjectFiles<Arc<FakeObjects>>;

    fn bucket() -> Files {
        ObjectFiles::new(Arc::new(FakeObjects::new().parting(4)))
    }

    fn path(text: &str) -> Below {
        Below::new(text).unwrap()
    }

    /// A file staged for `a`, given `pieces`.
    fn staged(files: &Files, pieces: &[&str]) -> Box<dyn DynStaged> {
        let mut staged = answered(files.stage(&path("a"), Kept::OWNER))
            .unwrap()
            .unwrap();
        for piece in pieces {
            answered(staged.add_boxed((*piece).into()))
                .unwrap()
                .unwrap();
        }
        staged
    }

    /// A bucket whose put, second part and join are never answered.
    #[derive(Clone)]
    struct Mute(Arc<FakeObjects>);

    impl Objects for Mute {
        async fn get(&self, key: &str, most: u64) -> Result<Option<Vec<u8>>, ObjectsError> {
            self.0.get(key, most).await
        }

        async fn exists(&self, key: &str) -> Result<bool, ObjectsError> {
            self.0.exists(key).await
        }

        async fn put(&self, _: &str, _: Vec<u8>) -> Result<(), ObjectsError> {
            pending().await
        }

        async fn put_absent(&self, key: &str, contents: Vec<u8>) -> Result<bool, ObjectsError> {
            self.0.put_absent(key, contents).await
        }

        async fn modified(&self, key: &str) -> Result<Option<SystemTime>, ObjectsError> {
            self.0.modified(key).await
        }

        async fn delete(&self, key: &str) -> Result<(), ObjectsError> {
            self.0.delete(key).await
        }

        async fn list(&self, prefix: &str, after: &str, deep: bool) -> Result<Keys, ObjectsError> {
            self.0.list(prefix, after, deep).await
        }

        fn identity(&self) -> String {
            self.0.identity()
        }
    }

    impl PartedObjects for Mute {
        fn part_bytes(&self) -> usize {
            self.0.part_bytes()
        }

        async fn begin(&self, key: &str) -> Result<String, ObjectsError> {
            self.0.begin(key).await
        }

        async fn put_part(
            &self,
            key: &str,
            upload: &str,
            number: u16,
            contents: Vec<u8>,
        ) -> Result<String, ObjectsError> {
            if number > 1 {
                return pending().await;
            }
            self.0.put_part(key, upload, number, contents).await
        }

        async fn join(&self, _: &str, _: &str, _: &[String]) -> Result<(), ObjectsError> {
            pending().await
        }

        async fn let_go(&self, key: &str, upload: &str) -> Result<(), ObjectsError> {
            self.0.let_go(key, upload).await
        }

        async fn unfinished(
            &self,
            prefix: &str,
            after: Option<Unfinished>,
        ) -> Result<Vec<Unfinished>, ObjectsError> {
            self.0.unfinished(prefix, after).await
        }
    }

    #[test]
    fn a_file_whose_call_was_let_go_of_before_it_answered_is_spent() {
        // A piece put as a part, the last bytes put whole, and a join.
        for (pieces, lands) in [
            (&["abcd", "efgh"][..], false),
            (&["ab"], true),
            (&["abcd"], true),
        ] {
            let files = ObjectFiles::new(Mute(Arc::new(FakeObjects::new().parting(4))));
            let mut staged = answered(files.stage(&path("a"), Kept::OWNER))
                .unwrap()
                .unwrap();
            let mut adding = pieces.iter().map(|piece| {
                let adding = answered(staged.add_boxed((*piece).into()));
                adding.ok()
            });
            assert_eq!(adding.next(), Some(Some(Ok(()))));
            assert_eq!(adding.next().is_some_and(|added| added.is_none()), !lands);
            drop(adding);
            if lands {
                assert!(answered(staged.land_boxed()).is_err());
            }
            for refused in [
                answered(staged.add_boxed(b"i".to_vec())),
                answered(staged.land_boxed()),
                answered(staged.abandon_boxed()),
            ] {
                let refused = refused.unwrap().unwrap_err();
                assert_eq!(refused.detail(), "the file is no longer being written");
            }
        }
    }

    /// What the bucket holds at `a`.
    fn held(files: &Files) -> Option<String> {
        let held = answered(files.objects().get("a", 99)).unwrap().unwrap();
        held.map(|held| String::from_utf8(held).unwrap())
    }

    /// The time `seconds` after 1970.
    fn at(seconds: u64) -> SystemTime {
        UNIX_EPOCH
            .checked_add(Duration::from_secs(seconds))
            .unwrap()
    }

    #[test]
    fn files_staged_in_a_bucket_pass_again_and_again() {
        let files = bucket();
        for _ in 0..2 {
            assert_eq!(answered(staged_conformance().run(&files)).unwrap(), Ok(()));
        }
    }

    #[test]
    fn a_file_is_put_in_whole_parts_however_its_pieces_come() {
        for pieces in [
            &["abcdefghij"][..],
            &["abc", "defghi", "j"],
            &["abcd", "efgh", "ij"],
            &["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"],
        ] {
            let files = bucket();
            let mut staged = staged(&files, pieces);
            assert_eq!(files.objects().uploads(), ["a"]);
            assert_eq!(held(&files), None);
            answered(staged.land_boxed()).unwrap().unwrap();
            assert_eq!(held(&files).as_deref(), Some("abcdefghij"), "{pieces:?}");
            assert_eq!(files.objects().uploads(), Vec::<String>::new());
        }
    }

    #[test]
    fn a_file_that_ends_with_a_part_puts_no_empty_one() {
        let files = bucket();
        let mut staged = staged(&files, &["abcdefgh"]);
        answered(staged.land_boxed()).unwrap().unwrap();
        assert_eq!(held(&files).as_deref(), Some("abcdefgh"));
        // Its name's marker, the upload, its two parts, the join and the read.
        assert_eq!(files.objects().asked().len(), 6);
    }

    #[test]
    fn a_file_shorter_than_a_part_is_put_whole() {
        let files = bucket();
        let mut staged = staged(&files, &["ab", "c"]);
        assert_eq!(files.objects().uploads(), Vec::<String>::new());
        answered(staged.land_boxed()).unwrap().unwrap();
        assert_eq!(held(&files).as_deref(), Some("abc"));
    }

    #[test]
    fn a_file_abandoned_lets_go_of_its_upload_and_one_dropped_leaves_it() {
        let files = bucket();
        let mut abandoned = staged(&files, &["abcde"]);
        answered(abandoned.abandon_boxed()).unwrap().unwrap();
        assert_eq!(files.objects().uploads(), Vec::<String>::new());
        drop(staged(&files, &["abcde"]));
        assert_eq!(files.objects().uploads(), ["a"]);
    }

    #[test]
    fn a_file_abandoned_before_it_had_a_part_asks_the_store_nothing() {
        let files = bucket();
        let mut abandoned = staged(&files, &["ab"]);
        let asked = files.objects().asked();
        assert_eq!(answered(abandoned.abandon_boxed()).unwrap(), Ok(()));
        assert_eq!(files.objects().asked(), asked);
        assert_eq!(held(&files), None);
        assert!(answered(abandoned.land_boxed()).unwrap().is_err());
        assert_eq!(held(&files), None);
    }

    #[test]
    fn a_part_the_store_refuses_gives_the_file_up() {
        let files = bucket();
        let mut staged = staged(&files, &["abcd"]);
        files.objects().fail_next(ObjectsError::refused("full"));
        let full = answered(staged.add_boxed(b"efgh".to_vec()))
            .unwrap()
            .unwrap_err();
        assert_eq!((full.path(), full.detail()), ("a", "full"));
        assert_eq!(files.objects().uploads(), Vec::<String>::new());
        let spent = answered(staged.land_boxed()).unwrap().unwrap_err();
        assert_eq!(spent.detail(), "the file is no longer being written");
        assert_eq!(held(&files), None);
    }

    #[test]
    fn an_upload_has_ten_thousand_parts_at_most() {
        let files = ObjectFiles::new(Arc::new(FakeObjects::new().parting(1)));
        let mut staged = staged(&files, &["a".repeat(10_000).as_str()]);
        let more = answered(staged.add_boxed(b"a".to_vec()));
        let more = more.unwrap().unwrap_err();
        assert_eq!(more.reason(), FilesErrorKind::TooLarge);
        assert_eq!(more.detail(), "an upload has at most 10000 parts");
    }

    #[test]
    fn a_file_is_staged_at_no_directory_s_name() {
        let files = bucket();
        files.objects().hold("a/", *b"");
        let refused = answered(files.stage(&path("a"), Kept::OWNER)).unwrap();
        assert_eq!(refused.err().unwrap().reason(), FilesErrorKind::Refused);
    }

    #[test]
    fn uploads_a_crash_left_are_swept_by_their_age_over_every_answer() {
        let objects = FakeObjects::new().naming(2);
        for key in ["a", "b", "c", "d", "e"] {
            answered(objects.begin(key)).unwrap().unwrap();
        }
        let files = ObjectFiles::new(Arc::new(objects)).sweeping_the_whole_store();
        let sweep = |before, most| answered(files.sweep(at(before), most)).unwrap();
        assert_eq!(sweep(1, 9), Ok(0));
        assert_eq!(sweep(5, 1), Ok(1));
        assert_eq!(files.objects().uploads(), ["b", "c", "d", "e"]);
        assert_eq!(sweep(5, 9), Ok(3));
        assert_eq!(files.objects().uploads(), ["e"]);
        files.objects().fail_next(ObjectsError::refused("down"));
        let down = sweep(9, 9).unwrap_err();
        assert_eq!((down.path(), down.detail()), (".", "down"));
    }

    #[test]
    fn a_sweep_asks_a_store_so_often_and_leaves_the_rest_to_the_next() {
        let objects = FakeObjects::new().naming(1);
        let most = ObjectFiles::<FakeObjects>::MOST_ASKS;
        for _ in 0..most + 2 {
            answered(objects.begin("a")).unwrap().unwrap();
        }
        let files = ObjectFiles::new(Arc::new(objects)).sweeping_the_whole_store();
        let sweep = || answered(files.sweep(at(99), 99)).unwrap();
        assert_eq!(sweep(), Ok(most));
        assert_eq!(files.objects().uploads(), ["a", "a"]);
        assert_eq!(sweep(), Ok(2));
    }

    #[test]
    fn a_sweep_takes_away_what_its_maker_said_is_the_program_s_and_nothing_else() {
        let begun = || {
            let objects = FakeObjects::new();
            for key in ["ours/a", "ours/b/c", "ours", "oursome", "theirs/a"] {
                answered(objects.begin(key)).unwrap().unwrap();
            }
            ObjectFiles::new(Arc::new(objects))
        };
        let sweep = |files: &Files| answered(files.sweep(at(99), 9)).unwrap();
        let files = begun().sweeping_below(&path("ours"));
        assert_eq!(sweep(&files), Ok(2));
        assert_eq!(files.objects().uploads(), ["ours", "oursome", "theirs/a"]);
        let files = begun();
        let refused = sweep(&files).unwrap_err();
        assert_eq!(refused.reason(), FilesErrorKind::Unsupported);
        assert_eq!(files.objects().uploads().len(), 5);
        assert_eq!(files.objects().asked().len(), 5);
    }
}
