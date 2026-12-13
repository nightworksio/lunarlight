//! The port reached as an implementation and through every wrapper of it,
//! over testkit's fake, which implements the port as the crate is built
//! for others.

#[cfg(test)]
mod port {
    use std::sync::Arc;

    use lunarlight_files::{Below, DynFiles, Files, FilesErrorKind, Kept};
    use lunarlight_testkit::{FakeFiles, answered};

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
}
