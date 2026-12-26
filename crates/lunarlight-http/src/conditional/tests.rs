use std::time::{Duration, SystemTime};

use super::*;

/// The second the version of these tests was last changed at, the date
/// that names it, and the dates a second before and after.
const SECOND: i64 = 784_111_777;
const AT: &str = "Sun, 06 Nov 1994 08:49:37 GMT";
const BEFORE: &str = "Sun, 06 Nov 1994 08:49:36 GMT";
const AFTER: &str = "Sun, 06 Nov 1994 08:49:38 GMT";

/// The tag `text` is.
fn tag(text: &str) -> EntityTag {
    EntityTag::read(text).unwrap()
}

/// The version tagged `tag` where it is tagged, and last changed at
/// `modified` where that is known.
fn revision(tag: Option<&str>, modified: Option<i64>) -> Revision {
    let held = match tag {
        Some(tag) => Revision::new().tagged(self::tag(tag)),
        None => Revision::new(),
    };
    match modified {
        Some(second) => held
            .modified(Timestamp::from_second(second).unwrap())
            .unwrap(),
        None => held,
    }
}

/// The version tagged `"v1"`, last changed at [`SECOND`].
fn first() -> Revision {
    revision(Some("\"v1\""), Some(SECOND))
}

/// What a request of `method` with `headers` makes of `held`, by its name.
fn weighed(method: &str, headers: &[(&str, &str)], held: Option<&Revision>) -> &'static str {
    let headers = Headers::received(headers.iter().copied());
    Conditions::read(method, &headers).weigh(held).name()
}

/// The same of a `GET` for [`first`].
fn got(headers: &[(&str, &str)]) -> &'static str {
    weighed("GET", headers, Some(&first()))
}

/// The same of a `PUT`.
fn put(headers: &[(&str, &str)]) -> &'static str {
    weighed("PUT", headers, Some(&first()))
}

#[test]
fn a_tag_is_read_as_it_is_written_strong_or_weak() {
    for written in ["\"v1\"", "W/\"v1\"", "\"\"", "W/\"\"", "\"!#~\""] {
        assert_eq!(tag(written).to_string(), written);
        assert_eq!(tag(written).is_weak(), written.starts_with('W'));
    }
    assert_ne!(tag("\"v1\""), tag("W/\"v1\""));
    assert_ne!(tag("\"v1\""), tag("\"v2\""));
}

#[test]
fn a_text_that_is_no_one_tag_is_not_read() {
    for none in [
        "",
        "v1",
        "\"v1",
        "v1\"",
        "w/\"v1\"",
        "W/v1",
        "W/",
        "\"v1\" ",
        " \"v1\"",
        "\"v1\"x",
        "\"a\"b\"",
        "\"a b\"",
        "\"a\tb\"",
        "\"a\u{7f}\"",
        "\"\u{e9}\"",
        "\"a\", \"b\"",
    ] {
        assert_eq!(EntityTag::read(none), None, "{none:?}");
    }
}

#[test]
fn the_tag_of_a_body_is_strong_and_its_digest() {
    let made = EntityTag::of_sha256(&[0xfb; 32]);
    assert_eq!(
        made.to_string(),
        "\"-_v7-_v7-_v7-_v7-_v7-_v7-_v7-_v7-_v7-_v7-_s\""
    );
    assert!(!made.is_weak());
    assert_eq!(EntityTag::read(&made.to_string()), Some(made));
}

#[test]
fn two_tags_are_strongly_the_same_where_neither_is_weak() {
    let (strong, weak) = (tag("\"v1\""), tag("W/\"v1\""));
    assert!(strong.strongly(&strong));
    assert!(!strong.strongly(&weak));
    assert!(!weak.strongly(&strong));
    assert!(!weak.strongly(&weak));
    assert!(!strong.strongly(&tag("\"v2\"")));
}

#[test]
fn two_tags_are_weakly_the_same_where_they_say_the_same() {
    let (strong, weak) = (tag("\"v1\""), tag("W/\"v1\""));
    assert!(strong.weakly(&strong));
    assert!(strong.weakly(&weak));
    assert!(weak.weakly(&strong));
    assert!(weak.weakly(&weak));
    assert!(!strong.weakly(&tag("\"v2\"")));
    assert!(!weak.weakly(&tag("W/\"v2\"")));
}

#[test]
fn a_list_is_any_version_or_tags_parted_by_commas() {
    assert_eq!(Listed::read("*"), Some(Listed::Any));
    assert_eq!(Listed::read(" \t* \t"), Some(Listed::Any));
    let two = Some(Listed::Tags(vec![tag("\"a\""), tag("W/\"b\"")]));
    for written in [
        "\"a\", W/\"b\"",
        "\"a\",W/\"b\"",
        "\"a\" , W/\"b\"",
        " \"a\"\t,\tW/\"b\" ",
    ] {
        assert_eq!(Listed::read(written), two, "{written:?}");
    }
    for none in [
        "",
        " ",
        "a",
        "**",
        "*, \"a\"",
        "\"a\", *",
        "\"a\",",
        ",\"a\"",
        "\"a\",,\"b\"",
        "\"a\" \"b\"",
        "\"a\"; \"b\"",
        "\"a\", b",
    ] {
        assert_eq!(Listed::read(none), None, "{none:?}");
    }
}

#[test]
fn a_version_is_written_by_what_is_known_of_it() {
    assert_eq!(Revision::new().write(), Vec::<(&str, String)>::new());
    assert_eq!(
        revision(Some("W/\"v1\""), None).write(),
        [("etag", "W/\"v1\"".to_owned())]
    );
    assert_eq!(
        revision(None, Some(SECOND)).write(),
        [("last-modified", AT.to_owned())]
    );
    assert_eq!(
        first().write(),
        [
            ("etag", "\"v1\"".to_owned()),
            ("last-modified", AT.to_owned())
        ]
    );
    assert_eq!(first().tag(), Some(&tag("\"v1\"")));
    assert_eq!(Revision::new().tag(), None);
}

#[test]
fn a_version_was_changed_from_1970_on_to_the_second() {
    let at = |nanos| Revision::new().modified(Timestamp::from_nanosecond(nanos).unwrap());
    assert_eq!(at(-1), None);
    assert_eq!(at(0), Some(revision(None, Some(0))));
    assert_eq!(at(1_999_999_999), Some(revision(None, Some(1))));
    let host = SystemTime::UNIX_EPOCH + Duration::from_secs(1);
    assert_eq!(Revision::new().modified(host), at(1_000_000_000));
    let past = SystemTime::UNIX_EPOCH + Duration::from_hours(70_389_528);
    assert_eq!(Revision::new().modified(past), None);
}

#[test]
fn conditions_hold_the_headers_they_are_written_in_and_no_other() {
    let every = [
        ("If-Match", "\"a\""),
        ("if-none-match", "\"b\""),
        ("If-Modified-Since", AT),
        ("If-Unmodified-Since", AT),
        ("If-Range", "\"a\""),
        ("Range", "bytes=0-1"),
        ("Authorization", "Bearer hunter2"),
    ];
    let asked = Conditions::read("GET", &Headers::received(every));
    let names: Vec<String> = asked
        .headers
        .iter()
        .map(|(name, _)| name.to_ascii_lowercase())
        .collect();
    assert_eq!(names, FIELDS);
    assert!(!format!("{asked:?}").contains("hunter2"));
}

#[test]
fn a_request_with_no_condition_holds() {
    assert_eq!(got(&[]), "holds");
    assert_eq!(put(&[]), "holds");
    assert_eq!(weighed("GET", &[], None), "holds");
    assert_eq!(Conditions::default().weigh(Some(&first())), Weighed::Holds);
}

#[test]
fn an_if_match_holds_for_a_strong_tag_of_the_version() {
    for (named, answer) in [
        ("\"v1\"", "holds"),
        ("\"v2\", \"v1\"", "holds"),
        ("*", "holds"),
        ("\"v2\"", "failed"),
        ("W/\"v1\"", "failed"),
        ("\"v2\", W/\"v1\"", "failed"),
    ] {
        assert_eq!(got(&[("If-Match", named)]), answer, "{named}");
        assert_eq!(put(&[("If-Match", named)]), answer, "{named}");
    }
    // Several lines of it are one list.
    let lines = [("If-Match", "\"v2\""), ("If-Match", "\"v1\"")];
    assert_eq!(got(&lines), "holds");
    // A weak tag of the version's is the tag of no bytes, and a version
    // with no tag has none to name, but is one all the same.
    let of = |tag, named| weighed("GET", &[("If-Match", named)], Some(&revision(tag, None)));
    assert_eq!(of(Some("W/\"v1\""), "\"v1\""), "failed");
    assert_eq!(of(Some("W/\"v1\""), "W/\"v1\""), "failed");
    assert_eq!(of(None, "\"v1\""), "failed");
    assert_eq!(of(None, "*"), "holds");
    // Where there is no version, none is named.
    for named in ["*", "\"v1\""] {
        assert_eq!(weighed("PUT", &[("If-Match", named)], None), "failed");
    }
}

#[test]
fn a_list_that_cannot_be_read_fails_a_change_and_is_passed_over_by_a_read() {
    for field in ["If-Match", "If-None-Match"] {
        for named in ["v1", "\"v1\",", "\"caf\u{e9}\""] {
            assert_eq!(got(&[(field, named)]), "holds", "{field}: {named}");
            assert_eq!(put(&[(field, named)]), "failed", "{field}: {named}");
            assert_eq!(weighed("HEAD", &[(field, named)], None), "holds");
            assert_eq!(weighed("POST", &[(field, named)], None), "failed");
        }
    }
}

#[test]
fn an_if_unmodified_since_holds_for_a_version_not_changed_after_it() {
    for (since, answer) in [
        (AT, "holds"),
        (AFTER, "holds"),
        (BEFORE, "failed"),
        ("yesterday", "holds"),
        ("", "holds"),
    ] {
        assert_eq!(got(&[("If-Unmodified-Since", since)]), answer, "{since}");
        assert_eq!(put(&[("If-Unmodified-Since", since)]), answer, "{since}");
    }
    let since = ("If-Unmodified-Since", BEFORE);
    assert_eq!(got(&[since, since]), "holds");
    let undated = revision(None, None);
    assert_eq!(weighed("PUT", &[since], Some(&undated)), "holds");
    assert_eq!(weighed("PUT", &[since], None), "holds");
    // It is not asked beside an `If-Match`, read or not.
    assert_eq!(got(&[("If-Match", "\"v1\""), since]), "holds");
    assert_eq!(got(&[("If-Match", "unread"), since]), "holds");
    let matched = [("If-Match", "\"v2\""), ("If-Unmodified-Since", AFTER)];
    assert_eq!(got(&matched), "failed");
}

#[test]
fn an_if_none_match_names_a_version_by_its_tag_weak_or_not() {
    for (named, read, changed) in [
        ("\"v1\"", "not_modified", "failed"),
        ("W/\"v1\"", "not_modified", "failed"),
        ("\"v2\", W/\"v1\"", "not_modified", "failed"),
        ("*", "not_modified", "failed"),
        ("\"v2\"", "holds", "holds"),
        ("W/\"v2\", \"v3\"", "holds", "holds"),
    ] {
        let named = [("If-None-Match", named)];
        assert_eq!(got(&named), read, "{named:?}");
        assert_eq!(weighed("HEAD", &named, Some(&first())), read, "{named:?}");
        assert_eq!(put(&named), changed, "{named:?}");
    }
    let any = [("If-None-Match", "*")];
    let of = |tag, named| {
        let held = revision(tag, None);
        weighed("GET", &[("If-None-Match", named)], Some(&held))
    };
    assert_eq!(of(Some("W/\"v1\""), "\"v1\""), "not_modified");
    assert_eq!(of(None, "\"v1\""), "holds");
    assert_eq!(of(None, "*"), "not_modified");
    // What is not there yet may be made.
    assert_eq!(weighed("PUT", &any, None), "holds");
    assert_eq!(weighed("GET", &any, None), "holds");
}

#[test]
fn an_if_modified_since_is_not_modified_for_a_read_of_a_version_not_changed_after_it() {
    for (since, answer) in [
        (AT, "not_modified"),
        (AFTER, "not_modified"),
        (BEFORE, "holds"),
        ("yesterday", "holds"),
        ("", "holds"),
    ] {
        assert_eq!(got(&[("If-Modified-Since", since)]), answer, "{since}");
        assert_eq!(put(&[("If-Modified-Since", since)]), "holds", "{since}");
    }
    let since = ("If-Modified-Since", AT);
    assert_eq!(got(&[since, since]), "holds");
    assert_eq!(
        weighed("GET", &[since], Some(&revision(None, None))),
        "holds"
    );
    assert_eq!(weighed("GET", &[since], None), "holds");
    // It is not asked beside an `If-None-Match`, read or not.
    assert_eq!(got(&[("If-None-Match", "\"v2\""), since]), "holds");
    assert_eq!(got(&[("If-None-Match", "unread"), since]), "holds");
    let named = [("If-None-Match", "\"v1\""), ("If-Modified-Since", BEFORE)];
    assert_eq!(got(&named), "not_modified");
}

#[test]
fn a_request_for_another_version_fails_before_it_is_not_modified() {
    let both = [("If-None-Match", "\"v1\""), ("If-Match", "\"v2\"")];
    assert_eq!(got(&both), "failed");
    let times = [("If-Unmodified-Since", BEFORE), ("If-Modified-Since", AT)];
    assert_eq!(got(&times), "failed");
    let one = [("If-Match", "\"v1\""), ("If-None-Match", "\"v1\"")];
    assert_eq!(got(&one), "not_modified");
}

#[test]
fn a_part_is_let_of_the_version_an_if_range_names() {
    let of = |named: &[&str], held: &Revision| {
        let headers = Headers::received(named.iter().map(|named| ("If-Range", *named)));
        Conditions::read("GET", &headers).lets_a_part_of(held)
    };
    for (named, part) in [
        ("\"v1\"", true),
        ("\"v2\"", false),
        ("W/\"v1\"", false),
        (AT, false),
        ("yesterday", false),
        ("", false),
        ("\"v1\", \"v1\"", false),
        ("*", false),
    ] {
        assert_eq!(of(&[named], &first()), part, "{named:?}");
    }
    assert!(of(&[], &first()));
    assert!(of(&[], &Revision::new()));
    assert!(!of(&["\"v1\"", "\"v1\""], &first()));
    let weak = revision(Some("W/\"v1\""), None);
    assert!(!of(&["\"v1\""], &weak));
    assert!(!of(&["W/\"v1\""], &weak));
    // A version with no tag or no time has none to be named by, and a date
    // that cannot be read is no time either.
    let dated = revision(None, Some(SECOND));
    assert!(!of(&["\"v1\""], &dated));
    assert!(of(&[AT], &dated));
    assert!(!of(&[BEFORE], &dated));
    assert!(!of(&[AFTER], &dated));
    assert!(!of(&[AT], &revision(Some("\"v1\""), None)));
    assert!(!of(&["yesterday"], &Revision::new()));
    assert!(!of(&["Wed, 31 Dec 1969 23:59:59 GMT"], &Revision::new()));
}

#[test]
fn a_304_leaves_out_what_a_body_is_and_a_time_a_tag_tells_better() {
    for name in OF_A_BODY {
        assert!(!not_modified_keeps(name, false), "{name}");
        assert!(!not_modified_keeps(name, true), "{name}");
    }
    assert!(!not_modified_keeps("Content-Type", false));
    for name in [
        "cache-control",
        "content-location",
        "content-security-policy",
        "date",
        "etag",
        "expires",
        "set-cookie",
        "vary",
    ] {
        assert!(not_modified_keeps(name, false), "{name}");
        assert!(not_modified_keeps(name, true), "{name}");
    }
    assert!(not_modified_keeps("Last-Modified", false));
    assert!(!not_modified_keeps("Last-Modified", true));
}
