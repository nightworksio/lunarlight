use lunarlight_said::Says as _;

use super::*;

/// A cassette of one exchange with `text` in place of its URL.
fn with_url(text: &str) -> String {
    format!(
        r#"{{"version":1,"exchanges":[{{"request":{{"method":"GET","url":{text},"headers":[],"body":{{"text":[]}}}},"failure":"broken"}}]}}"#
    )
}

#[test]
fn an_error_says_where_and_quotes_nothing() {
    assert!(Cassette::from_json(&with_url("\"https://a\""), Limits::new()).is_ok());
    let wrong = Cassette::from_json(&with_url("\"hunter2\""), Limits::new()).unwrap_err();
    assert_eq!(
        wrong.to_string(),
        "exchanges[0].request.url in the cassette is not an absolute URL without a login or a fragment"
    );
    let missing = Cassette::from_json(r#"{"version":1}"#, Limits::new()).unwrap_err();
    assert_eq!(
        missing.to_string(),
        "exchanges in the cassette is not a list"
    );
    let other = Cassette::from_json(r#"{"version":1,"exchanges":[1]}"#, Limits::new()).unwrap_err();
    assert_eq!(
        other.to_string(),
        "exchanges[0] in the cassette is not an object"
    );
}

#[test]
fn what_is_no_cassette_is_told_apart() {
    const NONE: &str =
        "the cassette says no version that is a whole number, and this reads version 1 only";
    for (text, kind, message) in [
        ("{", "not_json", "the cassette is not JSON"),
        ("{}", "version", NONE),
        ("[]", "version", NONE),
        (r#"{"version":"1"}"#, "version", NONE),
        (r#"{"version":1.5}"#, "version", NONE),
        (
            r#"{"version":0,"exchanges":[]}"#,
            "version",
            "the cassette is of version 0, and this reads version 1 only",
        ),
        (
            r#"{"version":2}"#,
            "version",
            "the cassette is of version 2, and this reads version 1 only",
        ),
        (
            r#"{"version":4294967297}"#,
            "version",
            "the cassette is of version 4294967297, and this reads version 1 only",
        ),
    ] {
        let error = Cassette::from_json(text, Limits::new()).unwrap_err();
        assert_eq!((error.kind(), error.to_string().as_str()), (kind, message));
    }
}

#[test]
fn a_file_is_read_within_its_limits() {
    let cassette = r#"{"version":1,"exchanges":[]}"#;
    let most = Limits::new().most_bytes();
    let longest = cassette.to_owned() + &" ".repeat(most - cassette.len());
    assert!(Cassette::from_json(&longest, Limits::new()).is_ok());
    let error = Cassette::from_json(&(longest + " "), Limits::new()).unwrap_err();
    assert_eq!(error, ReadError::TooLong { limit: most });
    assert_eq!(error.kind(), "too_long");
    assert_eq!(
        error.to_string(),
        "the cassette is longer than 16777216 bytes"
    );
    let set = Limits::new().bytes(cassette.len());
    assert!(Cassette::from_json(cassette, set).is_ok());
    let error = Cassette::from_json(&format!("{cassette} "), set).unwrap_err();
    assert_eq!(
        error.to_string(),
        format!("the cassette is longer than {} bytes", cassette.len())
    );
    assert_eq!(
        Cassette::from_json("{}", Limits::new().bytes(1))
            .unwrap_err()
            .to_string(),
        "the cassette is longer than 1 byte"
    );
    // The length is checked before the text is read: what is not JSON is
    // refused for its length where it is too long.
    let error = Cassette::from_json("not json", Limits::new().bytes(7)).unwrap_err();
    assert_eq!(error.kind(), "too_long");
}

/// JavaScript has one kind of number, and other writers may say which it is.
#[test]
fn a_whole_number_may_have_a_point() {
    for (version, read) in [("1.0", true), ("1.5", false), ("-1", false)] {
        let text = format!(r#"{{"version":{version},"exchanges":[]}}"#);
        assert_eq!(
            Cassette::from_json(&text, Limits::new()).is_ok(),
            read,
            "{version}"
        );
    }
}

#[test]
fn a_day_that_is_none_is_no_time() {
    let text = r#"{"version":1,"recorded_at":"2027-02-30T08:00:00Z","exchanges":[]}"#;
    assert_eq!(
        Cassette::from_json(text, Limits::new()).unwrap_err().kind(),
        "invalid"
    );
}

#[test]
fn a_name_that_is_not_text_is_refused_with_no_name_it_meant() {
    let failure = r#"{"version":1,"exchanges":[{"request":{"method":"GET","url":"https://a","headers":[],"body":{"text":[]}},"failure":5}]}"#;
    let error = Cassette::from_json(failure, Limits::new()).unwrap_err();
    assert_eq!(
        error,
        ReadError::Invalid {
            at: "exchanges[0].failure".to_owned(),
            wanted: Wanted::Failure,
            meant: None,
        }
    );
}

#[test]
fn what_a_part_has_to_be_has_a_name_of_its_own() {
    let mut names = Wanted::ALL.map(Wanted::name);
    names.sort_unstable();
    assert!(names.windows(2).all(|pair| pair[0] != pair[1]));
    assert_eq!(Wanted::True.name(), "true");
}

#[test]
fn where_a_file_is_wrong_stays_where_it_is_read() {
    let error = ReadError::Invalid {
        at: "exchanges[0].failure".to_owned(),
        wanted: Wanted::Failure,
        meant: Some("timed_out"),
    };
    assert_eq!(
        error.said().json(),
        r#"{"id":"cassette.read.meant","arguments":{"what":{"id":"cassette.read.invalid","arguments":{"place":"exchanges[0].failure","wanted":{"id":"cassette.wanted.failure","arguments":{}}}},"meant":"timed_out"}}"#
    );
}
