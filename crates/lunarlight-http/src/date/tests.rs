use super::*;

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

#[test]
fn a_moment_is_written_as_the_http_date_it_is_read_back_from() {
    for (moment, date) in [
        ("1970-01-01T00:00:00Z", "Thu, 01 Jan 1970 00:00:00 GMT"),
        ("1994-11-06T08:49:37Z", "Sun, 06 Nov 1994 08:49:37 GMT"),
        ("2000-02-29T23:59:59Z", "Tue, 29 Feb 2000 23:59:59 GMT"),
        ("2100-03-01T00:00:00Z", "Mon, 01 Mar 2100 00:00:00 GMT"),
    ] {
        assert_eq!(write_http_date(at(moment)).as_deref(), Some(date));
        assert_eq!(http_date(date), Some(at(moment)));
    }
    // A part of a second is left out.
    let within = write_http_date(at("1994-11-06T08:49:37.999Z"));
    assert_eq!(within.as_deref(), Some("Sun, 06 Nov 1994 08:49:37 GMT"));
    let host = write_http_date(std::time::SystemTime::UNIX_EPOCH);
    assert_eq!(host.as_deref(), Some("Thu, 01 Jan 1970 00:00:00 GMT"));
}

#[test]
fn a_moment_of_no_year_of_four_digits_is_not_written() {
    let last = write_http_date(Timestamp::MAX);
    assert_eq!(last.as_deref(), Some("Thu, 30 Dec 9999 22:00:00 GMT"));
    let after = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_hours(70_389_528);
    assert_eq!(write_http_date(after), None);
    assert_eq!(write_http_date(at("-000001-12-31T23:59:59Z")), None);
}

/// The examples of RFC 9110, section 5.6.7, and of RFC 8594, section 3.
#[test]
fn an_http_date_is_read_as_the_rfcs_write_it() {
    assert_eq!(
        http_date("Sun, 06 Nov 1994 08:49:37 GMT"),
        Some(at("1994-11-06T08:49:37Z"))
    );
    assert_eq!(
        http_date("Sat, 31 Dec 2018 23:59:59 GMT"),
        Some(at("2018-12-31T23:59:59Z"))
    );
    assert_eq!(
        http_date(" \tSun, 06 Nov 1994 08:49:37 +0100\t "),
        Some(at("1994-11-06T07:49:37Z"))
    );
    assert_eq!(
        http_date("06 Nov 1994 08:49:37 GMT"),
        Some(at("1994-11-06T08:49:37Z"))
    );
}

/// RFC 8594's example names a Saturday, and the date is a Monday.
#[test]
fn a_weekday_is_one_but_not_held_against_the_date() {
    for weekday in ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"] {
        assert_eq!(
            http_date(&format!("{weekday}, 31 Dec 2018 23:59:59 GMT")),
            Some(at("2018-12-31T23:59:59Z")),
            "{weekday}"
        );
    }
    for unread in [
        "Monday, 31 Dec 2018 23:59:59 GMT",
        "mon, 31 Dec 2018 23:59:59 GMT",
        "Mon , 31 Dec 2018 23:59:59 GMT",
        ", 31 Dec 2018 23:59:59 GMT",
        "Mon, Mon, 31 Dec 2018 23:59:59 GMT",
    ] {
        assert_eq!(http_date(unread), None, "{unread:?}");
    }
}

#[test]
fn the_obsolete_forms_and_anything_else_are_not_a_date() {
    for unread in [
        "Sunday, 06-Nov-94 08:49:37 GMT",
        "Sun Nov  6 08:49:37 1994",
        "1994-11-06T08:49:37Z",
        "784111777",
        "",
        "tomorrow",
        "Sun, 06 Nov 1994 25:49:37 GMT",
    ] {
        assert_eq!(http_date(unread), None, "{unread:?}");
    }
}

/// Folding whitespace is part of what RFC 5322 reads, so a date padded to
/// the bound is still one, and a byte more is not.
#[test]
fn an_http_date_longer_than_the_bound_is_not_read() {
    let date = "Sun, 06 Nov 1994 08:49:37 GMT";
    let padded = |width: usize| date.replacen(' ', &" ".repeat(width), 1);
    assert_eq!(padded(36).len(), 64);
    assert_eq!(http_date(&padded(36)), Some(at("1994-11-06T08:49:37Z")));
    assert_eq!(http_date(&padded(37)), None);
    let around = format!("{}{date}{}", " ".repeat(40), "\t".repeat(40));
    assert_eq!(http_date(&around), Some(at("1994-11-06T08:49:37Z")));
}

/// The example of RFC 9745, section 2.1.
#[test]
fn a_structured_date_is_read_as_the_rfc_writes_it() {
    assert_eq!(
        structured_date("@1688169599"),
        Some(at("2023-06-30T23:59:59Z"))
    );
    assert_eq!(structured_date(" @0\t"), Some(at("1970-01-01T00:00:00Z")));
    assert_eq!(structured_date("@-86400"), Some(at("1969-12-31T00:00:00Z")));
    assert_eq!(structured_date("@007"), Some(at("1970-01-01T00:00:07Z")));
    let last = Timestamp::MAX.as_second();
    assert_eq!(
        structured_date(&format!("@{last}")),
        Timestamp::from_second(last).ok()
    );
    assert!(structured_date(&format!("@{last}")).is_some());
    assert_eq!(structured_date(&format!("@{}", last + 1)), None);
}

#[test]
fn a_structured_date_is_whole_seconds_after_an_at_sign_and_nothing_else() {
    for unread in [
        "1688169599",
        "@",
        "@-",
        "@+5",
        "@1.5",
        "@ 5",
        "@1688169599;a=1",
        "@1688169599, @1688169600",
        "@1000000000000000",
        "@999999999999999",
        "@-999999999999999",
        "@99999999999999999999",
        "@--5",
        "@-+5",
        "\"@1688169599\"",
        "Sat, 31 Dec 2018 23:59:59 GMT",
        "true",
    ] {
        assert_eq!(structured_date(unread), None, "{unread:?}");
    }
    assert!(structured_date("@100000000000").is_some());
    assert!(structured_date("@-100000000000").is_some());
}
