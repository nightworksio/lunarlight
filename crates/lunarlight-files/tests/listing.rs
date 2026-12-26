//! Files kept in a store of objects are listed and walked by the keys the
//! store names: in the order of their bytes, a page at a time, however few
//! keys the store names in an answer, and only as far as its answers hold
//! to the order they were asked in.

#[cfg(test)]
mod listing {
    use std::future::ready;
    use std::time::SystemTime;

    use lunarlight_files::{
        Below, Cursor, DynObjects, Entry, EntryKind, Files, FilesError, FilesErrorKind, Keys,
        ObjectFiles, Objects, ObjectsError, Place, Walk, Walked,
    };
    use lunarlight_testkit::{FakeObjects, answered};

    /// A store that names the same keys whatever it is asked, and holds
    /// nothing.
    struct Told(Keys);

    impl Objects for Told {
        fn get(
            &self,
            _: &str,
            _: u64,
        ) -> impl Future<Output = Result<Option<Vec<u8>>, ObjectsError>> + Send {
            ready(Ok(None))
        }

        fn exists(&self, _: &str) -> impl Future<Output = Result<bool, ObjectsError>> + Send {
            ready(Ok(false))
        }

        fn put(
            &self,
            _: &str,
            _: Vec<u8>,
        ) -> impl Future<Output = Result<(), ObjectsError>> + Send {
            ready(Ok(()))
        }

        fn delete(&self, _: &str) -> impl Future<Output = Result<(), ObjectsError>> + Send {
            ready(Ok(()))
        }

        fn put_absent(
            &self,
            _: &str,
            _: Vec<u8>,
        ) -> impl Future<Output = Result<bool, ObjectsError>> + Send {
            ready(Ok(true))
        }

        fn modified(
            &self,
            _: &str,
        ) -> impl Future<Output = Result<Option<SystemTime>, ObjectsError>> + Send {
            ready(Ok(None))
        }

        fn list(
            &self,
            _: &str,
            _: &str,
            _: bool,
        ) -> impl Future<Output = Result<Keys, ObjectsError>> + Send {
            ready(Ok(self.0.clone()))
        }

        fn identity(&self) -> String {
            String::new()
        }
    }

    /// A store with no call that names its keys.
    struct Nameless(FakeObjects);

    impl Objects for Nameless {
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

        async fn put_absent(&self, key: &str, contents: Vec<u8>) -> Result<bool, ObjectsError> {
            self.0.put_absent(key, contents).await
        }

        async fn modified(&self, key: &str) -> Result<Option<SystemTime>, ObjectsError> {
            self.0.modified(key).await
        }

        fn list(
            &self,
            _: &str,
            _: &str,
            _: bool,
        ) -> impl Future<Output = Result<Keys, ObjectsError>> + Send {
            ready(Err(ObjectsError::unsupported("the store names no keys")))
        }

        fn identity(&self) -> String {
            self.0.identity()
        }
    }

    fn path(text: &str) -> Below {
        Below::new(text).unwrap()
    }

    /// A bucket that holds an object at each of `keys`.
    fn holding(keys: &[&str]) -> FakeObjects {
        let objects = FakeObjects::new();
        for key in keys {
            objects.hold(key, *b"x");
        }
        objects
    }

    /// A bucket of files beside and below a directory `a` with its marker:
    /// a directory `a/c` another tool filled, an empty one `a/e`, and a key
    /// no path writes.
    fn bucket() -> FakeObjects {
        holding(&[
            "a/", "a/b", "a/c/d", "a/c/e", "a/e/", "a/f", "a.txt", "a0", "a//x",
        ])
    }

    /// The bucket that holds `count` objects at keys that begin with
    /// `prefix` and end as `end`, and names one key an answer.
    fn one_by_one(prefix: &str, count: usize, end: &str) -> ObjectFiles<FakeObjects> {
        let objects = FakeObjects::new().naming(1);
        for at in 0..count {
            objects.hold(&format!("{prefix}{at:02}{end}"), *b"x");
        }
        ObjectFiles::new(objects)
    }

    /// The refusal of the directory at `at`, the root where it is `.`, for
    /// `reason`, the store saying `detail`.
    fn said(reason: FilesErrorKind, at: &str, detail: &str) -> FilesError {
        let directory = Below::or_root(at, lunarlight_files::Names::Any).unwrap();
        FilesError::at(reason, Place::from(directory.as_ref()), detail)
    }

    /// The listing of the directory at `at`, the root where it is `.`, as
    /// names and kinds.
    fn listed<O: Objects>(
        files: &ObjectFiles<O>,
        at: &str,
        most: usize,
    ) -> Result<Option<Vec<(String, EntryKind)>>, FilesError> {
        let directory = Below::or_root(at, lunarlight_files::Names::Any).unwrap();
        let place = Place::from(directory.as_ref());
        let shown = |entry: &Entry| (entry.name().to_owned(), entry.kind());
        answered(files.list(place, most))
            .unwrap()
            .map(|listed| listed.map(|entries| entries.iter().map(shown).collect()))
    }

    /// One page of the walk of the directory at `at`, the root where it is
    /// `.`.
    fn page<O: Objects>(
        files: &ObjectFiles<O>,
        at: &str,
        walk: Walk,
        after: &Cursor,
    ) -> Result<Option<Walked>, FilesError> {
        let directory = Below::or_root(at, lunarlight_files::Names::Any).unwrap();
        answered(files.walk(Place::from(directory.as_ref()), walk, after)).unwrap()
    }

    /// The paths of the page of a walk from its start, and whether it goes
    /// on.
    fn walked<O: Objects>(files: &ObjectFiles<O>, at: &str, walk: Walk) -> (Vec<String>, bool) {
        let page = page(files, at, walk, &Cursor::start()).unwrap().unwrap();
        (paths(&page), page.next().is_some())
    }

    fn paths(page: &Walked) -> Vec<String> {
        let path = |found: &lunarlight_files::Found| found.path().as_str().to_owned();
        page.found().iter().map(path).collect()
    }

    fn names(pairs: &[(&str, EntryKind)]) -> Vec<(String, EntryKind)> {
        pairs
            .iter()
            .map(|(name, kind)| ((*name).to_owned(), *kind))
            .collect()
    }

    const FILE: EntryKind = EntryKind::File;
    const DIRECTORY: EntryKind = EntryKind::Directory;

    #[test]
    fn a_directory_is_listed_by_the_keys_and_the_prefixes_below_it() {
        let files = ObjectFiles::new(bucket());
        let below_a = [("b", FILE), ("c", DIRECTORY), ("e", DIRECTORY), ("f", FILE)];
        assert_eq!(listed(&files, "a", 4), Ok(Some(names(&below_a))));
        // The directory was named by its keys, and nothing else was asked.
        assert_eq!(files.objects().asked(), ["a/"]);
        assert_eq!(
            listed(&files, ".", 3),
            Ok(Some(names(&[
                ("a", DIRECTORY),
                ("a.txt", FILE),
                ("a0", FILE)
            ])))
        );
        let a = path("a");
        assert_eq!(
            listed(&files, "a", 3),
            Err(FilesError::too_many(Place::Below(&a), 3))
        );
        assert_eq!(
            listed(&files, ".", 2),
            Err(FilesError::too_many(Place::Root, 2))
        );
        assert_eq!(
            listed(&files, "a/c", 2),
            Ok(Some(names(&[("d", FILE), ("e", FILE)])))
        );
    }

    #[test]
    fn a_directory_the_store_names_in_parts_is_listed_whole_and_each_name_once() {
        let files = ObjectFiles::new(bucket().naming(1));
        let below_a = [("b", FILE), ("c", DIRECTORY), ("e", DIRECTORY), ("f", FILE)];
        assert_eq!(listed(&files, "a", 4), Ok(Some(names(&below_a))));
        // Its marker, the key no path writes, and each of the four.
        assert_eq!(files.objects().asked(), ["a/"; 6]);
        assert_eq!(
            listed(&files, "a", 3),
            Err(FilesError::too_many(Place::Below(&path("a")), 3))
        );
    }

    #[test]
    fn a_listing_asks_the_store_as_often_as_it_may_and_is_then_refused() {
        let within = one_by_one("d/", 16, "");
        let all = listed(&within, "d", 99).unwrap().unwrap();
        assert_eq!(all.len(), 16);
        assert_eq!(within.objects().asked().len(), 16);
        assert_eq!(ObjectFiles::<FakeObjects>::MOST_ASKS, 16);

        let beyond = one_by_one("d/", 17, "");
        assert_eq!(
            listed(&beyond, "d", 99).unwrap_err(),
            said(
                FilesErrorKind::Refused,
                "d",
                "the store named the directory in more than 16 answers"
            )
        );
        assert_eq!(beyond.objects().asked().len(), 16);
    }

    #[test]
    fn a_directory_is_there_by_what_is_below_it_or_by_its_marker() {
        let files = ObjectFiles::new(holding(&["empty/", "other", "theirs/x", "nested/sub/y"]));
        let start = Cursor::start();
        assert_eq!(listed(&files, "empty", 0), Ok(Some(names(&[]))));
        assert_eq!(listed(&files, "theirs", 9), Ok(Some(names(&[("x", FILE)]))));
        assert_eq!(
            listed(&files, "nested", 9),
            Ok(Some(names(&[("sub", DIRECTORY)])))
        );
        let nothing = Walked::new(vec![], None);
        for (directory, shallow, deep) in [
            ("empty", vec![], vec![]),
            ("theirs", vec!["theirs/x"], vec!["theirs/x"]),
            ("nested", vec![], vec!["nested/sub/y"]),
        ] {
            assert_eq!(
                walked(&files, directory, Walk::shallow()),
                (shallow.into_iter().map(str::to_owned).collect(), false),
                "{directory}"
            );
            assert_eq!(
                walked(&files, directory, Walk::deep()),
                (deep.into_iter().map(str::to_owned).collect(), false),
                "{directory}"
            );
        }
        for absent in ["absent", "empty/absent", "theirs/x0"] {
            assert_eq!(listed(&files, absent, 9), Ok(None), "{absent}");
            assert_eq!(
                page(&files, absent, Walk::deep(), &start),
                Ok(None),
                "{absent}"
            );
        }
        let no_directory = "a file stands at its name, and is no directory";
        assert_eq!(
            listed(&files, "other", 9).unwrap_err(),
            said(FilesErrorKind::Escaped, "other", no_directory)
        );
        assert_eq!(
            page(&files, "other", Walk::deep(), &start).unwrap_err(),
            said(FilesErrorKind::Escaped, "other", no_directory)
        );
        for below in ["other/below", "theirs/x/below"] {
            let reason = |refused: FilesError| (refused.reason(), refused.path().to_owned());
            assert_eq!(
                reason(listed(&files, below, 9).unwrap_err()),
                (FilesErrorKind::Escaped, below.to_owned())
            );
            assert_eq!(
                reason(page(&files, below, Walk::shallow(), &start).unwrap_err()),
                (FilesErrorKind::Escaped, below.to_owned())
            );
        }
        // The root is there with nothing in it, and is asked for once.
        let bare = ObjectFiles::new(FakeObjects::new());
        assert_eq!(listed(&bare, ".", 0), Ok(Some(names(&[]))));
        assert_eq!(page(&bare, ".", Walk::deep(), &start), Ok(Some(nothing)));
        assert_eq!(bare.objects().asked(), ["", ""]);
    }

    #[test]
    fn a_walk_names_the_files_and_no_marker_in_the_order_of_their_keys() {
        let files = ObjectFiles::new(bucket());
        let all = ["a.txt", "a/b", "a/c/d", "a/c/e", "a/f", "a0"];
        assert_eq!(
            walked(&files, ".", Walk::deep()),
            (all.map(str::to_owned).to_vec(), false)
        );
        assert_eq!(files.objects().asked(), [""]);
        let page = page(&files, ".", Walk::deep(), &Cursor::start())
            .unwrap()
            .unwrap();
        assert!(page.found().iter().all(|found| found.kind() == FILE));
        assert_eq!(
            walked(&files, ".", Walk::shallow()),
            (vec!["a.txt".to_owned(), "a0".to_owned()], false)
        );
        assert_eq!(
            walked(&files, "a", Walk::shallow()),
            (vec!["a/b".to_owned(), "a/f".to_owned()], false)
        );
        assert_eq!(
            walked(&files, "a", Walk::deep()).0,
            ["a/b", "a/c/d", "a/c/e", "a/f"]
        );
        // However few keys the store names in an answer.
        let parted = ObjectFiles::new(bucket().naming(2));
        assert_eq!(
            walked(&parted, ".", Walk::deep()),
            (all.map(str::to_owned).to_vec(), false)
        );
        assert_eq!(parted.objects().asked(), [""; 5]);
        let singly = ObjectFiles::new(bucket().naming(1));
        assert_eq!(
            walked(&singly, ".", Walk::shallow()),
            (vec!["a.txt".to_owned(), "a0".to_owned()], false)
        );
        assert_eq!(singly.objects().asked(), [""; 3]);
    }

    #[test]
    fn a_walk_goes_on_a_page_at_a_time_after_the_cursor_of_the_one_before() {
        let files = ObjectFiles::new(bucket());
        let walk = Walk::deep().by(2);
        let first = page(&files, ".", walk, &Cursor::start()).unwrap().unwrap();
        assert_eq!(paths(&first), ["a.txt", "a/b"]);
        let next = first.next().unwrap();
        assert_eq!(next.as_str(), "w1.objects.d.2.612f62..16a6694ae5094f3a");
        let second = page(&files, ".", walk, next).unwrap().unwrap();
        assert_eq!(paths(&second), ["a/c/d", "a/c/e"]);
        let third = page(&files, ".", walk, second.next().unwrap())
            .unwrap()
            .unwrap();
        assert_eq!(paths(&third), ["a/f", "a0"]);
        assert_eq!(third.next(), None);
        // Each page asked the store once, from where the one before ended.
        assert_eq!(files.objects().asked(), ["", "", ""]);

        // The files are counted over the pages, and the bound is on all.
        let few = walk.at_most(5);
        let third = page(&files, ".", few, second.next().unwrap());
        assert_eq!(third, Err(FilesError::too_many(Place::Root, 5)));
        let enough = page(&files, ".", walk.at_most(6), second.next().unwrap());
        assert_eq!(enough.map(|page| page.is_some()), Ok(true));

        // A directory that went away is, to a listing that goes on, at its
        // end, as one whose files were taken away is.
        let gone = ObjectFiles::new(FakeObjects::new());
        let a = path("a");
        let shallow = Walk::shallow().by(1);
        let begun = answered(files.walk(Place::Below(&a), shallow, &Cursor::start()));
        let begun = begun.unwrap().unwrap().unwrap();
        assert_eq!(paths(&begun), ["a/b"]);
        assert_eq!(
            page(&gone, "a", shallow, begun.next().unwrap()),
            Ok(Some(Walked::new(vec![], None)))
        );
    }

    #[test]
    fn a_walk_goes_no_deeper_than_it_is_told_by_a_file_or_by_a_marker() {
        let files = ObjectFiles::new(bucket());
        let start = Cursor::start();
        let deep = |depth| page(&files, ".", Walk::deep().within_depth(depth), &start);
        assert_eq!(
            deep(2).unwrap_err(),
            said(
                FilesErrorKind::TooDeep,
                "a/c/d",
                "the listing goes 2 levels deep"
            )
        );
        assert_eq!(deep(3).map(|page| page.is_some()), Ok(true));
        let marked = ObjectFiles::new(holding(&["x/", "x/y/"]));
        let deep = |depth| page(&marked, ".", Walk::deep().within_depth(depth), &start);
        assert_eq!(deep(1).unwrap_err().path(), "x");
        assert_eq!(
            deep(2).unwrap_err(),
            said(
                FilesErrorKind::TooDeep,
                "x/y",
                "the listing goes 2 levels deep"
            )
        );
        assert_eq!(deep(3), Ok(Some(Walked::new(vec![], None))));
        // Listed itself, a directory's own marker is not below it.
        let x = page(&marked, "x", Walk::deep().within_depth(2), &start);
        assert_eq!(x, Ok(Some(Walked::new(vec![], None))));
    }

    #[test]
    fn a_page_asks_the_store_as_often_as_it_may_and_goes_on_from_its_last_file() {
        let start = Cursor::start();
        // Sixteen markers are named in sixteen answers, and the last says so.
        let within = one_by_one("m", 16, "/");
        assert_eq!(walked(&within, ".", Walk::deep()), (vec![], false));
        assert_eq!(within.objects().asked().len(), 16);

        let beyond = one_by_one("m", 17, "/");
        assert_eq!(
            page(&beyond, ".", Walk::deep(), &start).unwrap_err(),
            said(
                FilesErrorKind::TooLarge,
                ".",
                "the store named no file in 16 answers of keys"
            )
        );
        assert_eq!(beyond.objects().asked().len(), 16);

        // With a file on the page, it goes on after that file.
        beyond.objects().hold("a", *b"x");
        let paused = page(&beyond, ".", Walk::deep(), &start).unwrap().unwrap();
        assert_eq!(paths(&paused), ["a"]);
        assert_eq!(
            paused.next().map(Cursor::as_str),
            Some("w1.objects.d.1.61..58ebfeef7834e363")
        );
    }

    #[test]
    fn what_the_store_refuses_or_names_out_of_order_is_refused_of_the_directory() {
        let files = ObjectFiles::new(bucket());
        let start = Cursor::start();
        let absent = || ObjectsError::refused("the bucket is not there");
        files.objects().fail_next(absent());
        assert_eq!(
            listed(&files, "a", 9).unwrap_err(),
            said(FilesErrorKind::Refused, "a", "the bucket is not there")
        );
        files.objects().fail_next(absent());
        assert_eq!(
            page(&files, ".", Walk::deep(), &start).unwrap_err(),
            said(FilesErrorKind::Refused, ".", "the bucket is not there")
        );

        let disordered = "the store named its keys out of their order, or did not go on";
        let elsewhere = Keys::new(vec!["b/x".to_owned()], vec![], None);
        let lying = ObjectFiles::new(Told(elsewhere));
        assert_eq!(
            listed(&lying, "a", 9).unwrap_err(),
            said(FilesErrorKind::Refused, "a", disordered)
        );
        assert_eq!(
            page(&lying, "a", Walk::deep(), &start).unwrap_err(),
            said(FilesErrorKind::Refused, "a", disordered)
        );
        // A store that says there is more after where it was asked from
        // would be asked the same again, and is not.
        let stuck = Keys::new(vec![], vec![], Some(String::new()));
        let stuck = ObjectFiles::new(Told(stuck));
        assert_eq!(listed(&stuck, ".", 9).unwrap_err().detail(), disordered);
        assert_eq!(
            page(&stuck, ".", Walk::deep(), &start)
                .unwrap_err()
                .detail(),
            disordered
        );
    }

    #[test]
    fn a_cursor_of_another_kind_of_listing_is_refused_before_the_store_is_asked() {
        let files = ObjectFiles::new(bucket());
        for text in [
            "w1.std.d.2.612f62..68421ce151cdce4f",
            "w1.objects.s.2.612f62..c11ace3a57fa8163",
            "next",
        ] {
            let refused = page(&files, ".", Walk::deep(), &Cursor::new(text));
            assert_eq!(
                refused.unwrap_err(),
                said(FilesErrorKind::BadCursor, ".", ""),
                "{text}"
            );
        }
        assert_eq!(files.objects().asked(), Vec::<String>::new());
    }

    #[test]
    fn a_cursor_is_taken_by_a_walk_of_the_bucket_and_the_directory_it_was_made_for() {
        let notes = ObjectFiles::new(bucket().called("notes"));
        let walk = Walk::deep().by(1);
        let first = page(&notes, "a", walk, &Cursor::start()).unwrap().unwrap();
        assert_eq!(paths(&first), ["a/b"]);
        let next = first.next().unwrap();
        assert_eq!(next.as_str(), "w1.objects.d.1.612f62..a5c22e8843fc2a39");
        let second = page(&notes, "a", walk, next).unwrap().unwrap();
        assert_eq!(paths(&second), ["a/c/d"]);
        let asked = notes.objects().asked().len();
        // `a/b` lies below the root too, and the cursor is of `a` alone.
        let above = page(&notes, ".", walk, next);
        assert_eq!(above.unwrap_err(), said(FilesErrorKind::BadCursor, ".", ""));
        assert_eq!(notes.objects().asked().len(), asked);
        // The same keys in a bucket called otherwise, or nothing.
        for other in [bucket().called("drafts"), bucket()] {
            let other = ObjectFiles::new(other);
            let refused = page(&other, "a", walk, next);
            assert_eq!(
                refused.unwrap_err(),
                said(FilesErrorKind::BadCursor, "a", "")
            );
            assert_eq!(other.objects().asked(), Vec::<String>::new());
        }
    }

    #[test]
    fn a_store_that_names_no_keys_lists_nothing_and_says_so() {
        let files = ObjectFiles::new(Nameless(bucket()));
        let unnamed = "the store names no keys";
        assert_eq!(
            listed(&files, "a", 9).unwrap_err(),
            said(FilesErrorKind::Unsupported, "a", unnamed)
        );
        assert_eq!(
            page(&files, ".", Walk::deep(), &Cursor::start()).unwrap_err(),
            said(FilesErrorKind::Unsupported, ".", unnamed)
        );
    }

    #[test]
    fn a_store_reached_through_its_twin_is_listed_and_walked_too() {
        let chosen: Box<dyn DynObjects> = Box::new(bucket());
        let files = ObjectFiles::new(chosen);
        assert_eq!(
            listed(&files, "a/c", 2),
            Ok(Some(names(&[("d", FILE), ("e", FILE)])))
        );
        assert_eq!(
            walked(&files, "a", Walk::shallow()),
            (vec!["a/b".to_owned(), "a/f".to_owned()], false)
        );
    }
}
