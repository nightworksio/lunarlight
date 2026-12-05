use super::*;

/// A cassette of one exchange with `text` in place of its URL.
fn with_url(text: &str) -> String {
    format!(
        r#"{{"version":1,"exchanges":[{{"request":{{"method":"GET","url":{text},"headers":[],"body":{{"text":[]}}}},"failure":"broken"}}]}}"#
    )
}

#[test]
fn an_error_says_where_and_quotes_nothing() {
    assert!(Cassette::from_json(&with_url("\"https://a\"")).is_ok());
    let wrong = Cassette::from_json(&with_url("\"hunter2\"")).unwrap_err();
    assert_eq!(
        wrong.to_string(),
        "exchanges[0].request.url in the cassette is not an absolute URL without a login or a fragment"
    );
    let missing = Cassette::from_json(r#"{"version":1}"#).unwrap_err();
    assert_eq!(
        missing.to_string(),
        "exchanges in the cassette is not a list"
    );
    let other = Cassette::from_json(r#"{"version":1,"exchanges":[1]}"#).unwrap_err();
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
        let error = Cassette::from_json(text).unwrap_err();
        assert_eq!((error.kind(), error.to_string().as_str()), (kind, message));
    }
}

#[test]
fn a_file_has_a_longest_length() {
    let cassette = r#"{"version":1,"exchanges":[]}"#;
    let longest = cassette.to_owned() + &" ".repeat(LONGEST - cassette.len());
    assert!(Cassette::from_json(&longest).is_ok());
    let error = Cassette::from_json(&(longest + " ")).unwrap_err();
    assert_eq!(error.kind(), "too_long");
    assert_eq!(
        error.to_string(),
        "the cassette is longer than 16777216 bytes"
    );
}

/// JavaScript has one kind of number, and other writers may say which it is.
#[test]
fn a_whole_number_may_have_a_point() {
    for (version, read) in [("1.0", true), ("1.5", false), ("-1", false)] {
        let text = format!(r#"{{"version":{version},"exchanges":[]}}"#);
        assert_eq!(Cassette::from_json(&text).is_ok(), read, "{version}");
    }
}

#[test]
fn a_day_that_is_none_is_no_time() {
    let text = r#"{"version":1,"recorded_at":"2027-02-30T08:00:00Z","exchanges":[]}"#;
    assert_eq!(Cassette::from_json(text).unwrap_err().kind(), "invalid");
}
