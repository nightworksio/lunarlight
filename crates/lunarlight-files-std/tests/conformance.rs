//! A directory of the host's file system passes the suite every
//! implementation of the files port passes, and passes it again over what a
//! run before left.

#[cfg(test)]
mod conformance {
    use lunarlight_files_std::Directory;
    use lunarlight_testkit::conformance::{
        files_conformance, opened_conformance, staged_conformance,
    };
    use lunarlight_testkit::{Scratch, answered};

    #[test]
    fn a_directory_passes_again_and_again() {
        let made = Scratch::new("lunarlight-files-std-conformance").unwrap();
        let files = Directory::new(made.path());
        for _ in 0..2 {
            assert_eq!(answered(files_conformance().run(&files)).unwrap(), Ok(()));
            assert_eq!(answered(staged_conformance().run(&files)).unwrap(), Ok(()));
            assert_eq!(answered(opened_conformance().run(&files)).unwrap(), Ok(()));
        }
    }
}
