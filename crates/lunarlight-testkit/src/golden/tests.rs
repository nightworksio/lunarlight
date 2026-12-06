//! What can be held against the fixtures kept under `tests/fixtures`, which
//! nothing here writes: every check is told not to refresh, and the one that
//! is not told would write where a directory is in the way.

use super::*;
use crate::round_trip;

fn fixtures(case: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(case)
}

fn golden(case: &str) -> Golden {
    Golden::new(fixtures(case)).refreshing(false)
}

/// Text, given back as it was read.
fn lines() -> impl RoundTrip<Value = String, Error = std::string::FromUtf8Error> {
    round_trip(
        |bytes: &[u8]| String::from_utf8(bytes.to_vec()),
        |text: &String| Ok(text.clone().into_bytes()),
    )
}

/// Text, written in lower case.
fn lower() -> impl RoundTrip<Value = String, Error = std::string::FromUtf8Error> {
    round_trip(
        |bytes: &[u8]| String::from_utf8(bytes.to_vec()),
        |text: &String| Ok(text.to_lowercase().into_bytes()),
    )
}

/// Text that it refuses, cannot write, or panics on, by what it says.
fn picky() -> impl RoundTrip<Value = String, Error = String> {
    round_trip(
        |bytes: &[u8]| {
            let text = String::from_utf8_lossy(bytes).into_owned();
            assert!(!text.contains("boom"), "it went boom");
            if text.contains("refuse") {
                return Err("it refuses".to_owned());
            }
            Ok(text)
        },
        |text: &String| {
            if text.contains("stuck") {
                return Err("it is stuck".to_owned());
            }
            Ok(text.clone().into_bytes())
        },
    )
}

fn failure(case: &str, why: &str) -> String {
    format!("the fixtures in `{}`: {why}", fixtures(case).display())
}

#[test]
fn every_file_is_a_fixture_but_the_hidden_ones() {
    let found = golden("lines").fixtures().unwrap();
    let names: Vec<&str> = found.iter().map(Fixture::name).collect();
    assert_eq!(names, ["a.txt", "nested/deeper/b.txt"]);
    let [first, second] = &found[..] else {
        panic!("two fixtures")
    };
    assert_eq!(first.bytes(), b"One\ntwo\n");
    assert_eq!(first.golden(), None);
    assert_eq!(
        first.expected(),
        b"One\ntwo\n",
        "without a golden file, itself"
    );
    assert_eq!(second.bytes(), b"b\n");
    assert_eq!(
        format!("{first:?}"),
        r#"Fixture { name: "a.txt", bytes: 8, golden: None, .. }"#
    );
}

#[test]
fn a_fixture_is_given_its_golden_file() {
    let found = golden("normalised").fixtures().unwrap();
    let names: Vec<&str> = found.iter().map(Fixture::name).collect();
    assert_eq!(
        names,
        ["Hello.txt", "plain.txt"],
        "a golden file is no fixture"
    );
    let [hello, plain] = &found[..] else {
        panic!("two fixtures")
    };
    assert_eq!(hello.golden(), Some(b"hello\nworld\n".as_slice()));
    assert_eq!(hello.expected(), b"hello\nworld\n");
    assert_eq!(plain.golden(), None);
    assert_eq!(
        format!("{hello:?}"),
        r#"Fixture { name: "Hello.txt", bytes: 12, golden: Some(12), .. }"#
    );
}

#[test]
fn a_format_that_gives_back_every_fixture_passes() {
    let checked = golden("lines").check(&lines()).unwrap();
    assert_eq!(checked.fixtures(), 2);
    assert_eq!(checked.refreshed(), [] as [String; 0]);
    let checked = golden("normalised").check(&lower()).unwrap();
    assert_eq!(checked.fixtures(), 2, "and one writes its golden file");
}

#[test]
fn a_fixture_written_otherwise_shows_the_first_line_that_differs() {
    assert_eq!(
        golden("lines").check(&lower()).unwrap_err().to_string(),
        failure(
            "lines",
            "1 of 2 fixtures failed\n\
             - a.txt: it was written otherwise than it was read, at line 1, column 1:\n  \
             expected \"One\\n\"\n  written  \"one\\n\""
        )
    );
    assert_eq!(
        golden("normalised")
            .check(&lines())
            .unwrap_err()
            .to_string(),
        failure(
            "normalised",
            "1 of 2 fixtures failed\n\
             - Hello.txt: it was written otherwise than Hello.txt.golden, at line 1, column 1:\n  \
             expected \"hello\\n\"\n  written  \"Hello\\n\""
        )
    );
}

#[test]
fn every_fixture_that_fails_is_named_and_why() {
    let failures = golden("broken").check(&picky()).unwrap_err();
    assert_eq!(failures.kind(), "fixtures_failed");
    assert_eq!(
        failures.to_string(),
        failure(
            "broken",
            "3 of 4 fixtures failed\n\
             - boom.txt: the reader panicked: it went boom\n\
             - refused.txt: it was not read: it refuses\n\
             - stuck.txt: it was read, and not written: it is stuck"
        )
    );
    assert_eq!(format!("{failures:?}"), failures.to_string());
}

#[test]
fn a_golden_file_without_its_fixture_is_stale() {
    assert_eq!(
        golden("stale").fixtures().unwrap_err().to_string(),
        failure("stale", "a golden file has no fixture: gone.txt.golden")
    );
}

#[test]
fn a_directory_without_a_fixture_fails() {
    assert_eq!(
        golden("empty").check(&lines()).unwrap_err().to_string(),
        failure("empty", "there is no fixture")
    );
}

#[test]
fn a_directory_that_is_not_there_fails() {
    let missing = fixtures("missing");
    let failure = golden("missing").fixtures().unwrap_err().to_string();
    let start = format!(
        "the fixtures in `{0}`: `{0}` cannot be read: ",
        missing.display()
    );
    assert!(failure.starts_with(&start), "{failure}");
}

/// Where the golden file would go is a directory, so not even a refresh can
/// write it.
#[test]
fn a_golden_file_that_cannot_be_written_fails() {
    let refreshed = Golden::new(fixtures("blocked"))
        .refreshing(true)
        .check(&lower())
        .unwrap_err()
        .to_string();
    let start = failure(
        "blocked",
        "1 of 1 fixtures failed\n- a.txt: its golden file was not refreshed: ",
    );
    assert!(refreshed.starts_with(&start), "{refreshed}");
}

/// The tests run without [`REFRESH`], as CI does.
#[test]
fn a_golden_file_is_refreshed_only_when_asked() {
    assert_eq!(
        Golden::new(fixtures("blocked"))
            .check(&lower())
            .unwrap_err()
            .to_string(),
        failure(
            "blocked",
            "1 of 1 fixtures failed\n\
             - a.txt: it was written otherwise than it was read, at line 1, column 1:\n  \
             expected \"A\\n\"\n  written  \"a\\n\""
        )
    );
    assert!(asks_refresh(Some(OsStr::new("1"))));
    for value in ["", "0", "11", "true", "yes"] {
        assert!(!asks_refresh(Some(OsStr::new(value))), "{value:?}");
    }
    assert!(!asks_refresh(None));
}

#[test]
fn a_golden_file_sits_beside_its_fixture() {
    assert_eq!(
        golden_path(Path::new("a/b.po")),
        PathBuf::from("a/b.po.golden")
    );
}
