//! The port reached as an implementation and through every wrapper of it,
//! over testkit's fake, which implements the port as the crate is built
//! for others.

#[cfg(test)]
mod port {
    use std::future::ready;
    use std::sync::Arc;
    use std::time::SystemTime;

    use lunarlight_files::{
        Below, Cursor, DynFiles, Entry, EntryKind, Files, FilesError, FilesErrorKind, Kept, Place,
        Walk, Walked,
    };
    use lunarlight_testkit::{FakeFiles, answered};

    /// An implementation that says nothing of taking a directory away, and
    /// answers every call it has with nothing there.
    struct Bare;

    impl Files for Bare {
        fn read(
            &self,
            _: &Below,
            _: u64,
        ) -> impl Future<Output = Result<Option<Vec<u8>>, FilesError>> + Send {
            ready(Ok(None))
        }

        fn write(
            &self,
            _: &Below,
            _: Vec<u8>,
            _: Kept,
        ) -> impl Future<Output = Result<(), FilesError>> + Send {
            ready(Ok(()))
        }

        fn remove(&self, _: &Below) -> impl Future<Output = Result<bool, FilesError>> + Send {
            ready(Ok(false))
        }

        fn create(
            &self,
            _: &Below,
            _: Vec<u8>,
            _: Kept,
        ) -> impl Future<Output = Result<bool, FilesError>> + Send {
            ready(Ok(false))
        }

        fn rename(
            &self,
            _: &Below,
            _: &Below,
            _: Kept,
        ) -> impl Future<Output = Result<bool, FilesError>> + Send {
            ready(Ok(false))
        }

        fn exists(&self, _: &Below) -> impl Future<Output = Result<bool, FilesError>> + Send {
            ready(Ok(false))
        }

        fn make_directory(
            &self,
            _: &Below,
            _: Kept,
        ) -> impl Future<Output = Result<bool, FilesError>> + Send {
            ready(Ok(false))
        }

        fn list(
            &self,
            _: Place<'_>,
            _: usize,
        ) -> impl Future<Output = Result<Option<Vec<Entry>>, FilesError>> + Send {
            ready(Ok(None))
        }

        fn walk(
            &self,
            _: Place<'_>,
            _: Walk,
            _: &Cursor,
        ) -> impl Future<Output = Result<Option<Walked>, FilesError>> + Send {
            ready(Ok(None))
        }

        fn modified(
            &self,
            _: &Below,
        ) -> impl Future<Output = Result<Option<SystemTime>, FilesError>> + Send {
            ready(Ok(None))
        }
    }

    /// Writes, reads back and removes through `files`.
    fn round_trip(files: &(impl Files + ?Sized)) {
        let path = Below::new("state/kept.json").unwrap();
        answered(files.write(&path, b"kept".to_vec(), Kept::SHARED))
            .unwrap()
            .unwrap();
        assert_eq!(
            answered(files.read(&path, 4)).unwrap(),
            Ok(Some(b"kept".to_vec()))
        );
        assert_eq!(
            answered(files.read(&path, 3))
                .unwrap()
                .map_err(|e| e.reason()),
            Err(FilesErrorKind::TooLarge)
        );
        assert_eq!(answered(files.remove(&path)).unwrap(), Ok(true));
        assert_eq!(answered(files.remove(&path)).unwrap(), Ok(false));
        assert_eq!(answered(files.read(&path, 4)).unwrap(), Ok(None));
    }

    /// Makes, looks at, moves and lists through `files`, and leaves the
    /// names it used free for the next that does.
    fn beyond(files: &(impl Files + ?Sized)) {
        let below = |path: &str| Below::new(path).unwrap();
        let (at, to, made) = (below("made/kept"), below("moved/kept"), below("made"));
        let create = || answered(files.create(&at, b"kept".to_vec(), Kept::SHARED)).unwrap();
        assert_eq!(create(), Ok(true));
        assert_eq!(create(), Ok(false));
        assert_eq!(answered(files.exists(&at)).unwrap(), Ok(true));
        assert_eq!(answered(files.exists(&to)).unwrap(), Ok(false));
        assert!(answered(files.modified(&at)).unwrap().unwrap().is_some());
        assert_eq!(answered(files.modified(&to)).unwrap(), Ok(None));
        assert_eq!(
            answered(files.make_directory(&made, Kept::SHARED)).unwrap(),
            Ok(false)
        );
        assert_eq!(
            answered(files.rename(&at, &to, Kept::SHARED)).unwrap(),
            Ok(true)
        );
        assert_eq!(
            answered(files.list(Place::Below(&made), 0)).unwrap(),
            Ok(Some(vec![]))
        );
        let moved = Entry::new("moved", EntryKind::Directory);
        let root = answered(files.list(Place::Root, 9)).unwrap().unwrap();
        assert!(root.is_some_and(|root| root.contains(&moved)));
        assert_eq!(answered(files.remove(&to)).unwrap(), Ok(true));
    }

    #[test]
    fn an_implementation_is_reached_as_itself_and_through_every_wrapper() {
        let fake = Arc::new(FakeFiles::new());
        round_trip(&*fake);
        round_trip(&&*fake);
        round_trip(&Arc::clone(&fake));
        round_trip(&Box::new(FakeFiles::new()));
        let chosen: Box<dyn DynFiles> = Box::new(FakeFiles::new());
        round_trip(&chosen);
        round_trip(&*chosen);
        beyond(&*fake);
        beyond(&&*fake);
        beyond(&Arc::clone(&fake));
        beyond(&Box::new(FakeFiles::new()));
        beyond(&chosen);
        beyond(&*chosen);
    }

    #[test]
    fn the_twin_hands_every_argument_on_unchanged() {
        let fake = FakeFiles::new();
        let twin: &dyn DynFiles = &fake;
        let path = Below::new("kept").unwrap();
        let kept = Kept::OWNER.with_file_mode(0o640);
        answered(twin.write_boxed(&path, b"x".to_vec(), kept))
            .unwrap()
            .unwrap();
        assert_eq!(fake.kept(&path), Some(kept));
        assert_eq!(
            answered(twin.read_boxed(&path, 1)).unwrap(),
            Ok(Some(b"x".to_vec()))
        );
        assert_eq!(answered(twin.remove_boxed(&path)).unwrap(), Ok(true));
        assert_eq!(fake.kept(&path), None);
    }

    #[test]
    fn the_twin_hands_every_argument_of_the_rest_on_unchanged() {
        let fake = FakeFiles::new();
        let twin: &dyn DynFiles = &fake;
        let below = |path: &str| Below::new(path).unwrap();
        let (at, to, made) = (below("a/kept"), below("b/moved"), below("c/made"));
        let kept = Kept::OWNER.with_file_mode(0o640).with_directory_mode(0o750);
        assert_eq!(
            answered(twin.create_boxed(&at, b"x".to_vec(), kept)).unwrap(),
            Ok(true)
        );
        assert_eq!(fake.kept(&at), Some(kept));
        assert_eq!(fake.directory_mode(&below("a")), Some(0o750));
        assert_eq!(
            answered(twin.read_boxed(&at, 1)).unwrap(),
            Ok(Some(b"x".to_vec()))
        );
        assert_eq!(answered(twin.exists_boxed(&at)).unwrap(), Ok(true));
        assert_eq!(answered(twin.exists_boxed(&to)).unwrap(), Ok(false));
        let told = answered(twin.modified_boxed(&at)).unwrap();
        assert_eq!(told, answered(fake.modified(&at)).unwrap());
        assert!(told.unwrap().is_some());
        assert_eq!(answered(twin.modified_boxed(&to)).unwrap(), Ok(None));

        // The two names are not taken for each other, nor the two modes.
        let other = Kept::SHARED.with_directory_mode(0o711);
        assert_eq!(
            answered(twin.rename_boxed(&at, &to, other)).unwrap(),
            Ok(true)
        );
        assert_eq!(fake.kept(&to), Some(kept));
        assert_eq!(fake.kept(&at), None);
        assert_eq!(fake.directory_mode(&below("b")), Some(0o711));
        assert_eq!(
            answered(twin.make_directory_boxed(&made, other)).unwrap(),
            Ok(true)
        );
        assert_eq!(fake.directory_mode(&made), Some(0o711));

        let c = below("c");
        assert_eq!(
            answered(twin.list_boxed(Place::Below(&c), 1)).unwrap(),
            Ok(Some(vec![Entry::new("made", EntryKind::Directory)]))
        );
        assert_eq!(
            answered(twin.list_boxed(Place::Root, 2)).unwrap(),
            Err(FilesError::too_many(Place::Root, 2))
        );
        let root = answered(twin.list_boxed(Place::Root, 3)).unwrap().unwrap();
        assert_eq!(root.as_ref().map(Vec::len), Some(3));
    }

    #[test]
    fn an_implementation_that_takes_no_directory_away_refuses_it_changing_nothing() {
        let path = Below::new("made").unwrap();
        let twin: &dyn DynFiles = &Bare;
        for refused in [
            answered(Bare.remove_directory(&path)).unwrap(),
            answered(twin.remove_directory_boxed(&path)).unwrap(),
        ] {
            assert_eq!(
                refused,
                Err(FilesError::new(
                    FilesErrorKind::Unsupported,
                    &path,
                    "the implementation takes no directory away"
                ))
            );
        }
    }
}
