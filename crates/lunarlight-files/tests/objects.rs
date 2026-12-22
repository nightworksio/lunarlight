//! Files kept in a store of objects pass the suite every implementation of
//! the files port passes, over a store held in memory, and keep each
//! directory as a marker the store holds.

#[cfg(test)]
mod objects {
    use std::future::ready;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use lunarlight_files::{
        Below, DynObjects, Files, FilesError, FilesErrorKind, Kept, ObjectFiles, Objects,
        ObjectsError, Place,
    };
    use lunarlight_testkit::conformance::{files_conformance, together};
    use lunarlight_testkit::{FakeObjects, answered};

    /// A store with no put that it decides, and no time it tells.
    struct Plain(FakeObjects);

    impl Objects for Plain {
        async fn get(&self, key: &str, most: u64) -> Result<Option<Vec<u8>>, ObjectsError> {
            self.0.get(key, most).await
        }

        async fn exists(&self, key: &str) -> Result<bool, ObjectsError> {
            self.0.exists(key).await
        }

        async fn put(&self, key: &str, contents: Vec<u8>) -> Result<(), ObjectsError> {
            self.0.put(key, contents).await
        }

        async fn delete(&self, key: &str) -> Result<(), ObjectsError> {
            self.0.delete(key).await
        }

        fn put_absent(
            &self,
            _: &str,
            _: Vec<u8>,
        ) -> impl Future<Output = Result<bool, ObjectsError>> + Send {
            ready(Err(ObjectsError::unsupported(
                "it puts over whatever is there",
            )))
        }

        fn modified(
            &self,
            _: &str,
        ) -> impl Future<Output = Result<Option<SystemTime>, ObjectsError>> + Send {
            ready(Err(ObjectsError::unsupported("it tells no time")))
        }
    }

    /// Why `answer` was refused, of which path, and what was said.
    fn refusal<T: std::fmt::Debug>(
        answer: Result<T, FilesError>,
    ) -> (FilesErrorKind, String, String) {
        let refused = answer.unwrap_err();
        (
            refused.reason(),
            refused.path().to_owned(),
            refused.detail().to_owned(),
        )
    }

    fn said(reason: FilesErrorKind, path: &str, detail: &str) -> (FilesErrorKind, String, String) {
        (reason, path.to_owned(), detail.to_owned())
    }

    /// Fails the next call of the store of `files`, as a bucket that is not
    /// there does.
    fn refuse(files: &ObjectFiles<FakeObjects>) {
        let absent = ObjectsError::refused("the bucket is not there");
        files.objects().fail_next(absent);
    }

    /// The keys `objects` was asked after its first `from` calls, in order.
    fn asked_since(objects: &FakeObjects, from: usize) -> Vec<String> {
        objects.asked().split_off(from)
    }

    fn path(text: &str) -> Below {
        Below::new(text).unwrap()
    }

    #[test]
    fn files_in_a_bucket_pass_again_and_again() {
        let files = ObjectFiles::new(FakeObjects::new());
        for _ in 0..2 {
            assert_eq!(answered(files_conformance().run(&files)).unwrap(), Ok(()));
        }
    }

    #[test]
    fn a_store_reached_through_its_twin_passes_too() {
        let chosen: Box<dyn DynObjects> = Box::new(FakeObjects::new());
        let files = ObjectFiles::new(chosen);
        assert_eq!(answered(files_conformance().run(&files)).unwrap(), Ok(()));
    }

    #[test]
    fn each_directory_is_a_marker_that_outlives_its_files() {
        let files = ObjectFiles::new(FakeObjects::new());
        let kept = path("state/deep/kept.json");
        answered(files.write(&kept, b"kept".to_vec(), Kept::OWNER))
            .unwrap()
            .unwrap();
        assert_eq!(
            files.objects().keys(),
            ["state/", "state/deep/", "state/deep/kept.json"]
        );
        assert!(answered(files.remove(&kept)).unwrap().unwrap());
        assert_eq!(files.objects().keys(), ["state/", "state/deep/"]);
    }

    #[test]
    fn a_write_into_a_directory_there_looks_at_its_marker_and_its_name_s() {
        let files = ObjectFiles::new(FakeObjects::new());
        let kept = path("state/kept.json");
        answered(files.write(&kept, b"1".to_vec(), Kept::OWNER))
            .unwrap()
            .unwrap();
        let before = files.objects().asked().len();
        answered(files.write(&kept, b"2".to_vec(), Kept::OWNER))
            .unwrap()
            .unwrap();
        assert_eq!(
            asked_since(files.objects(), before),
            ["state/", "state/kept.json/", "state/kept.json"]
        );
        let before = files.objects().asked().len();
        answered(files.read(&kept, 1)).unwrap().unwrap();
        assert_eq!(asked_since(files.objects(), before), ["state/kept.json"]);
    }

    #[test]
    fn a_removal_of_a_file_that_is_not_there_looks_at_each_key_once() {
        let files = ObjectFiles::new(FakeObjects::new());
        let gone = path("state/deep/gone.json");
        assert!(!answered(files.remove(&gone)).unwrap().unwrap());
        assert_eq!(
            files.objects().asked(),
            [
                "state/deep/gone.json",
                "state/deep/gone.json/",
                "state",
                "state/deep"
            ]
        );
    }

    #[test]
    fn a_file_another_tool_wrote_with_no_marker_is_read_and_written_beside() {
        let bucket = FakeObjects::new();
        bucket.hold("in/kept", *b"theirs");
        let files = ObjectFiles::new(bucket);
        assert_eq!(
            answered(files.read(&path("in/kept"), 6)).unwrap(),
            Ok(Some(b"theirs".to_vec()))
        );
        let beside = path("in/beside");
        let unmade = answered(files.write(&beside, b"x".to_vec(), Kept::OWNER.making(false)))
            .unwrap()
            .unwrap_err();
        assert_eq!(unmade.reason(), FilesErrorKind::Absent);
        assert_eq!(unmade.detail(), "the directory `in` is not there");
        answered(files.write(&beside, b"x".to_vec(), Kept::OWNER))
            .unwrap()
            .unwrap();
        assert!(files.objects().keys().contains(&"in/".to_owned()));
    }

    #[test]
    fn a_refusal_of_the_store_is_said_of_the_path() {
        let files = ObjectFiles::new(FakeObjects::new());
        let refuse = || {
            let absent = ObjectsError::refused("the bucket is not there");
            files.objects().fail_next(absent);
        };
        let kept = path("kept");
        refuse();
        let refused = answered(files.read(&kept, 1)).unwrap().unwrap_err();
        assert_eq!(
            (refused.reason(), refused.path(), refused.detail()),
            (FilesErrorKind::Refused, "kept", "the bucket is not there")
        );
        refuse();
        let write = answered(files.write(&kept, vec![], Kept::OWNER)).unwrap();
        assert_eq!(write.unwrap_err().reason(), FilesErrorKind::Refused);
        refuse();
        let remove = answered(files.remove(&kept)).unwrap();
        assert_eq!(remove.unwrap_err().reason(), FilesErrorKind::Refused);
    }

    #[test]
    fn a_file_on_the_way_and_a_directory_at_the_name_are_said() {
        let files = ObjectFiles::new(FakeObjects::new());
        answered(files.write(&path("a/b"), vec![], Kept::OWNER))
            .unwrap()
            .unwrap();
        let through = answered(files.read(&path("a/b/c"), 1))
            .unwrap()
            .unwrap_err();
        assert_eq!(through.detail(), "`a/b` is a file, not a directory");
        let directory = answered(files.read(&path("a"), 1)).unwrap().unwrap_err();
        assert_eq!(directory.detail(), "a directory stands at its name");
        assert_eq!(files.into_objects().keys(), ["a/", "a/b"]);
    }

    #[test]
    fn a_file_is_made_by_the_one_put_the_store_decides_after_a_write_s_looks() {
        let files = ObjectFiles::new(FakeObjects::new());
        let kept = path("state/kept.json");
        let create = |contents: &[u8]| {
            answered(files.create(&kept, contents.to_vec(), Kept::OWNER)).unwrap()
        };
        assert_eq!(create(b"first"), Ok(true));
        assert_eq!(
            files.objects().asked(),
            [
                "state/",
                "state",
                "state/",
                "state/",
                "state/kept.json/",
                "state/kept.json"
            ]
        );
        let before = files.objects().asked().len();
        assert_eq!(create(b"second"), Ok(false));
        assert_eq!(
            asked_since(files.objects(), before),
            ["state/", "state/kept.json/", "state/kept.json"]
        );
        assert_eq!(
            answered(files.read(&kept, 9)).unwrap(),
            Ok(Some(b"first".to_vec()))
        );
        assert_eq!(files.objects().keys(), ["state/", "state/kept.json"]);
    }

    #[test]
    fn no_file_is_made_at_a_directory_s_name_through_a_file_or_with_no_way() {
        let files = ObjectFiles::new(FakeObjects::new());
        let create = |at: &str, kept| answered(files.create(&path(at), vec![], kept)).unwrap();
        assert_eq!(create("state/kept.json", Kept::OWNER), Ok(true));

        // A directory at the name is something there: the store is asked
        // for its marker, and for no put.
        let before = files.objects().asked().len();
        assert_eq!(create("state", Kept::OWNER), Ok(false));
        assert_eq!(asked_since(files.objects(), before), ["state/"]);

        assert_eq!(
            refusal(create("state/kept.json/below", Kept::OWNER)),
            said(
                FilesErrorKind::Escaped,
                "state/kept.json/below",
                "`state/kept.json` is a file, not a directory"
            )
        );
        assert_eq!(
            refusal(create("never/kept", Kept::OWNER.making(false))),
            said(
                FilesErrorKind::Absent,
                "never/kept",
                "the directory `never` is not there"
            )
        );
        refuse(&files);
        assert_eq!(
            refusal(create("kept", Kept::OWNER)),
            said(FilesErrorKind::Refused, "kept", "the bucket is not there")
        );
        assert_eq!(files.objects().keys(), ["state/", "state/kept.json"]);
    }

    #[test]
    fn what_stands_is_an_object_or_a_marker_and_else_the_way_is_looked_at() {
        let files = ObjectFiles::new(FakeObjects::new());
        answered(files.write(&path("a/b"), vec![], Kept::OWNER))
            .unwrap()
            .unwrap();
        let each: [(&str, bool, &[&str]); 4] = [
            ("a/b", true, &["a/b"]),
            ("a", true, &["a", "a/"]),
            ("a/none", false, &["a/none", "a/none/", "a"]),
            (
                "none/deep/x",
                false,
                &["none/deep/x", "none/deep/x/", "none", "none/deep"],
            ),
        ];
        for (at, stands, asked) in each {
            let before = files.objects().asked().len();
            assert_eq!(answered(files.exists(&path(at))).unwrap(), Ok(stands));
            assert_eq!(asked_since(files.objects(), before), asked, "{at}");
        }
        assert_eq!(
            refusal(answered(files.exists(&path("a/b/c"))).unwrap()),
            said(
                FilesErrorKind::Escaped,
                "a/b/c",
                "`a/b` is a file, not a directory"
            )
        );
        refuse(&files);
        assert_eq!(
            refusal(answered(files.exists(&path("kept"))).unwrap()),
            said(FilesErrorKind::Refused, "kept", "the bucket is not there")
        );
    }

    #[test]
    fn a_path_was_changed_when_its_object_or_its_marker_was_put() {
        let files = ObjectFiles::new(FakeObjects::new());
        answered(files.write(&path("a/b"), vec![], Kept::OWNER))
            .unwrap()
            .unwrap();
        let at = |seconds| Some(UNIX_EPOCH + Duration::from_secs(seconds));
        let each: [(&str, Option<SystemTime>, &[&str]); 4] = [
            ("a/b", at(2), &["a/b"]),
            ("a", at(1), &["a", "a/"]),
            ("a/none", None, &["a/none", "a/none/", "a"]),
            (
                "none/deep/x",
                None,
                &["none/deep/x", "none/deep/x/", "none", "none/deep"],
            ),
        ];
        for (asked_of, told, asked) in each {
            let before = files.objects().asked().len();
            let modified = answered(files.modified(&path(asked_of))).unwrap();
            assert_eq!(modified, Ok(told), "{asked_of}");
            assert_eq!(asked_since(files.objects(), before), asked, "{asked_of}");
        }
        assert_eq!(
            refusal(answered(files.modified(&path("a/b/c"))).unwrap()),
            said(
                FilesErrorKind::Escaped,
                "a/b/c",
                "`a/b` is a file, not a directory"
            )
        );
        refuse(&files);
        assert_eq!(
            refusal(answered(files.modified(&path("kept"))).unwrap()),
            said(FilesErrorKind::Refused, "kept", "the bucket is not there")
        );
    }

    #[test]
    fn a_directory_is_made_as_its_marker_by_the_put_the_store_decides() {
        let files = ObjectFiles::new(FakeObjects::new());
        let make = |at: &str, kept| answered(files.make_directory(&path(at), kept)).unwrap();
        assert_eq!(make("a/b", Kept::OWNER), Ok(true));
        assert_eq!(
            files.objects().asked(),
            ["a/", "a", "a/", "a/", "a/b", "a/b/"]
        );
        let before = files.objects().asked().len();
        assert_eq!(make("a/b", Kept::OWNER), Ok(false));
        assert_eq!(asked_since(files.objects(), before), ["a/", "a/b", "a/b/"]);
        assert_eq!(make("a", Kept::OWNER), Ok(false));
        assert_eq!(files.objects().keys(), ["a/", "a/b/"]);

        answered(files.write(&path("a/file"), vec![], Kept::OWNER))
            .unwrap()
            .unwrap();
        assert_eq!(
            refusal(make("a/file", Kept::OWNER)),
            said(
                FilesErrorKind::Escaped,
                "a/file",
                "a file stands at its name"
            )
        );
        assert_eq!(
            refusal(make("a/file/below", Kept::OWNER)),
            said(
                FilesErrorKind::Escaped,
                "a/file/below",
                "`a/file` is a file, not a directory"
            )
        );
        assert_eq!(
            refusal(make("never/made", Kept::OWNER.making(false))),
            said(
                FilesErrorKind::Absent,
                "never/made",
                "the directory `never` is not there"
            )
        );
        refuse(&files);
        assert_eq!(
            refusal(make("made", Kept::OWNER)),
            said(FilesErrorKind::Refused, "made", "the bucket is not there")
        );
        assert_eq!(files.objects().keys(), ["a/", "a/b/", "a/file"]);
    }

    #[test]
    fn of_several_that_make_a_directory_at_once_one_is_answered_that_it_did() {
        let files = ObjectFiles::new(FakeObjects::new());
        let made = path("made");
        let makers = (0..4).map(|_| files.make_directory(&made, Kept::OWNER));
        let answers = answered(together(makers)).unwrap();
        let made: Vec<bool> = answers.into_iter().map(Result::unwrap).collect();
        assert_eq!(made, [true, false, false, false]);
    }

    #[test]
    fn a_move_and_a_listing_are_refused_and_the_store_is_asked_nothing() {
        let files = ObjectFiles::new(FakeObjects::new());
        let (from, to) = (path("a/b"), path("a/c"));
        answered(files.write(&from, vec![], Kept::OWNER))
            .unwrap()
            .unwrap();
        let before = files.objects().asked().len();
        assert_eq!(
            refusal(answered(files.rename(&from, &to, Kept::OWNER)).unwrap()),
            said(
                FilesErrorKind::Unsupported,
                "a/b",
                "a store of objects copies and then deletes, which is two steps"
            )
        );
        let unlisted = "a store of objects is asked for one key at a time";
        let directory = path("a");
        for (place, named) in [(Place::Below(&directory), "a"), (Place::Root, ".")] {
            assert_eq!(
                refusal(answered(files.list(place, 9)).unwrap()),
                said(FilesErrorKind::Unsupported, named, unlisted)
            );
        }
        assert_eq!(asked_since(files.objects(), before), Vec::<String>::new());
        assert_eq!(files.objects().keys(), ["a/", "a/b"]);
    }

    #[test]
    fn what_a_store_has_no_step_for_is_refused_of_the_path_it_was_asked_for() {
        let files = ObjectFiles::new(Plain(FakeObjects::new()));
        let kept = path("state/kept.json");
        let puts_over = "it puts over whatever is there";
        assert_eq!(
            refusal(answered(files.create(&kept, vec![], Kept::OWNER)).unwrap()),
            said(FilesErrorKind::Unsupported, "state/kept.json", puts_over)
        );
        let made = path("state/made");
        assert_eq!(
            refusal(answered(files.make_directory(&made, Kept::OWNER)).unwrap()),
            said(FilesErrorKind::Unsupported, "state/made", puts_over)
        );
        assert_eq!(
            refusal(answered(files.modified(&kept)).unwrap()),
            said(
                FilesErrorKind::Unsupported,
                "state/kept.json",
                "it tells no time"
            )
        );
        // The way was made by puts it has, and nothing else was.
        assert_eq!(files.objects().0.keys(), ["state/"]);
        assert_eq!(answered(files.exists(&kept)).unwrap(), Ok(false));
    }
}
