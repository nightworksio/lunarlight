use lunarlight_said::Says as _;

use super::*;

#[test]
fn every_error_says_its_counts_in_words_that_agree_with_them() {
    let said = [
        (
            Error::TooLong { bytes: 9, most: 4 },
            "the file is 9 bytes long, and at most 4 are read",
        ),
        (
            Error::TooLong { bytes: 1, most: 0 },
            "the file is 1 byte long, and at most 0 are read",
        ),
        (
            Error::TooLong { bytes: 2, most: 1 },
            "the file is 2 bytes long, and at most 1 is read",
        ),
        (
            Error::TooLong { bytes: 1, most: 1 },
            "the file is 1 byte long, and at most 1 is read",
        ),
        (
            Error::TooManyLines { lines: 3, most: 2 },
            "the file has 3 lines, and at most 2 are read",
        ),
        (
            Error::TooManyLines { lines: 1, most: 0 },
            "the file has 1 line, and at most 0 are read",
        ),
        (
            Error::TooManyLines { lines: 2, most: 1 },
            "the file has 2 lines, and at most 1 is read",
        ),
        (
            Error::TooManyLines { lines: 1, most: 1 },
            "the file has 1 line, and at most 1 is read",
        ),
        (
            Error::Compiled { most: 7 },
            "the file's expressions compile to more than 7 bytes together",
        ),
        (
            Error::Compiled { most: 1 },
            "the file's expressions compile to more than 1 byte together",
        ),
        (
            Error::PathTooLong { bytes: 9, most: 4 },
            "the path is 9 bytes long, and at most 4 are read",
        ),
        (
            Error::PathTooLong { bytes: 1, most: 0 },
            "the path is 1 byte long, and at most 0 are read",
        ),
        (
            Error::PathTooLong { bytes: 2, most: 1 },
            "the path is 2 bytes long, and at most 1 is read",
        ),
        (
            Error::PathTooLong { bytes: 1, most: 1 },
            "the path is 1 byte long, and at most 1 is read",
        ),
    ];
    for (error, sentence) in said {
        assert_eq!(error.to_string(), sentence, "{}", error.kind());
        assert_eq!(error.said().id(), format!("codeowners.{}", error.kind()));
    }
    assert_eq!(
        Error::TooLong { bytes: 9, most: 4 }.said().json(),
        r#"{"id":"codeowners.too_long","arguments":{"bytes":9,"most":4}}"#
    );
}

#[test]
fn every_error_names_the_limit_it_passed() {
    let errors = [
        Error::TooLong { bytes: 9, most: 4 },
        Error::TooManyLines { lines: 9, most: 5 },
        Error::Compiled { most: 6 },
        Error::PathTooLong { bytes: 9, most: 7 },
    ];
    assert_eq!(errors.map(Error::most), [4, 5, 6, 7]);
}
