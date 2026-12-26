//! Files staged in a bucket, as uploads in parts.

#[cfg(test)]
mod staged {
    use std::sync::Arc;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use lunarlight_files::{
        Below, DynStaged, FilesErrorKind, Kept, ObjectFiles, Objects as _, ObjectsError,
        PartedObjects as _, StagedFiles as _,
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
        let files = ObjectFiles::new(Arc::new(objects));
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
}
