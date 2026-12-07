//! A directory of the host's file system passes the suite every
//! implementation of the files port passes, and passes it again over what a
//! run before left.

#[cfg(test)]
mod conformance {
    use std::path::PathBuf;

    use lunarlight_files_std::Directory;
    use lunarlight_testkit::answered;
    use lunarlight_testkit::conformance::files_conformance;

    /// A directory of its own for the test, taken away when it is done.
    struct Scratch(PathBuf);

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_directory_passes_again_and_again() {
        let made = std::env::temp_dir().join(format!(
            "lunarlight-files-std-conformance-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&made);
        std::fs::create_dir_all(&made).unwrap();
        let scratch = Scratch(made);
        let files = Directory::new(&scratch.0);
        for _ in 0..2 {
            assert_eq!(answered(files_conformance().run(&files)).unwrap(), Ok(()));
        }
    }
}
