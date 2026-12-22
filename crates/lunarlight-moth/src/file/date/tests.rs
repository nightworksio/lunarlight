use lunarlight_http::http_date;

use super::*;

#[test]
fn a_second_is_written_as_the_http_date_it_is() {
    for (second, date) in [
        (0, "Thu, 01 Jan 1970 00:00:00 GMT"),
        (1, "Thu, 01 Jan 1970 00:00:01 GMT"),
        (59, "Thu, 01 Jan 1970 00:00:59 GMT"),
        (60, "Thu, 01 Jan 1970 00:01:00 GMT"),
        (3599, "Thu, 01 Jan 1970 00:59:59 GMT"),
        (3600, "Thu, 01 Jan 1970 01:00:00 GMT"),
        (86_399, "Thu, 01 Jan 1970 23:59:59 GMT"),
        (86_400, "Fri, 02 Jan 1970 00:00:00 GMT"),
        // The last day of a year that begins in March, and the first.
        (5_097_599, "Sat, 28 Feb 1970 23:59:59 GMT"),
        (5_097_600, "Sun, 01 Mar 1970 00:00:00 GMT"),
        // A fourth year has a day more.
        (68_255_999, "Tue, 29 Feb 1972 23:59:59 GMT"),
        (68_256_000, "Wed, 01 Mar 1972 00:00:00 GMT"),
        (784_111_777, "Sun, 06 Nov 1994 08:49:37 GMT"),
        // The last day of an era of 400 years, and the first of the next.
        (951_782_400, "Tue, 29 Feb 2000 00:00:00 GMT"),
        (951_868_800, "Wed, 01 Mar 2000 00:00:00 GMT"),
        // A hundredth year has no day more.
        (4_107_542_399, "Sun, 28 Feb 2100 23:59:59 GMT"),
        (4_107_542_400, "Mon, 01 Mar 2100 00:00:00 GMT"),
        (LAST, "Fri, 31 Dec 9999 23:59:59 GMT"),
    ] {
        assert_eq!(written(second).as_deref(), Some(date), "{second}");
    }
}

#[test]
fn a_second_past_the_year_9999_is_not_written() {
    assert_eq!(written(LAST.saturating_add(1)), None);
    assert_eq!(written(u64::MAX), None);
}

#[test]
fn a_date_written_is_read_as_the_second_it_was_written_of() {
    // Each step is a day less than 37 and an hour, a minute and a second
    // more, so every month, weekday, hour, minute and second comes by.
    let mut second = 0_u64;
    while second < 200_000_000_000 {
        let date = written(second).unwrap();
        let read = http_date(&date).unwrap().as_second();
        assert_eq!(Some(read), i64::try_from(second).ok(), "{date}");
        second = second.saturating_add(3_193_261);
    }
}
