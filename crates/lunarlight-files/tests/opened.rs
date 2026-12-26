//! Files read from a bucket a piece at a time.

#[cfg(test)]
#[path = "support/bucket.rs"]
mod support;

#[cfg(test)]
mod opened {
    use lunarlight_files::{Below, FilesError, ObjectsError, OpenedFiles as _};
    use lunarlight_testkit::answered;
    use lunarlight_testkit::conformance::opened_conformance;

    use super::support::bucket;

    fn path(text: &str) -> Below {
        Below::new(text).unwrap()
    }

    #[test]
    fn files_in_a_bucket_pass_again_and_again() {
        let files = bucket();
        for _ in 0..2 {
            assert_eq!(answered(opened_conformance().run(&files)).unwrap(), Ok(()));
        }
    }

    #[test]
    fn a_piece_is_as_long_as_the_store_answers_at_once_and_as_is_left() {
        let files = bucket();
        files.objects().hold("a", *b"abcdefghij");
        let mut file = answered(files.open(&path("a"))).unwrap().unwrap().unwrap();
        assert_eq!(file.version_erased().length, 10);
        for (first, most, read) in [
            (0, 99, "abcd"),
            (0, 3, "abc"),
            (8, 99, "ij"),
            (10, 99, ""),
            (11, 99, ""),
            (2, 0, ""),
        ] {
            let piece = answered(file.read_boxed(first, most)).unwrap();
            assert_eq!(piece, Ok(read.into()), "{first} {most}");
        }
        // The look, and the three pieces that hold anything.
        assert_eq!(files.objects().asked().len(), 4);
    }

    #[test]
    fn a_store_s_refusal_is_said_of_the_file() {
        let files = bucket();
        files.objects().hold("a", *b"abcdefghij");
        files.objects().fail_next(ObjectsError::refused("down"));
        let down = |refused: Option<FilesError>| {
            let refused = refused.unwrap();
            assert_eq!((refused.path(), refused.detail()), ("a", "down"));
        };
        down(answered(files.open(&path("a"))).unwrap().err());
        let mut file = answered(files.open(&path("a"))).unwrap().unwrap().unwrap();
        files.objects().fail_next(ObjectsError::refused("down"));
        down(answered(file.read_boxed(0, 9)).unwrap().err());
    }
}
