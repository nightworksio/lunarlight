//! The time a feed writes, in whichever of its formats it is written.

use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::fmt::rfc2822::DateTimeParser;
use jiff::tz::TimeZone;

/// RFC 2822's reader, which reads a date whose day of the week is wrong by
/// its date: a feed's writer gets the day wrong more often than the date,
/// and the date is what is meant.
static RFC2822: DateTimeParser = DateTimeParser::new().relaxed_weekday(true);

/// The instant `text` writes: in RFC 3339, as Atom and JSON Feed write it,
/// in RFC 2822, as RSS writes it, with the names of zones it allows such as
/// `GMT` and `EST`, or as a date, or a date and a time, with no offset, as
/// some RSS 1.0 feeds write Dublin Core's `dc:date`, which is read as UTC.
/// Anything else is no time.
pub(crate) fn when(text: &str) -> Option<Timestamp> {
    let text = text.trim();
    let civil = || {
        let civil = text.parse::<DateTime>().ok()?;
        civil
            .to_zoned_datetime(TimeZone::UTC)
            .ok()
            .map(|zoned| zoned.timestamp())
    };
    text.parse::<Timestamp>()
        .ok()
        .or_else(|| RFC2822.parse_timestamp(text).ok())
        .or_else(civil)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Option<String> {
        when(text).map(|time| time.to_string())
    }

    #[test]
    fn each_format_a_feed_writes_reads_as_its_instant() {
        let cases = [
            ("2026-10-26T00:00:00Z", "2026-10-26T00:00:00Z"),
            (" 2026-10-26T02:00:00+02:00\n", "2026-10-26T00:00:00Z"),
            ("2026-10-26T00:00:00.250Z", "2026-10-26T00:00:00.25Z"),
            ("Wed, 28 Oct 2026 04:00:00 +0000", "2026-10-28T04:00:00Z"),
            ("Sat, 31 Oct 2026 12:00:00 GMT", "2026-10-31T12:00:00Z"),
            ("Sat, 31 Oct 2026 07:00:00 EST", "2026-10-31T12:00:00Z"),
            ("31 Oct 2026 12:00 +0100", "2026-10-31T11:00:00Z"),
            ("Mon, 31 Oct 2026 12:00:00 GMT", "2026-10-31T12:00:00Z"),
            ("2026-09-12", "2026-09-12T00:00:00Z"),
            ("2026-09-12T10:30:00", "2026-09-12T10:30:00Z"),
        ];
        for (text, instant) in cases {
            assert_eq!(read(text).as_deref(), Some(instant), "{text}");
        }
    }

    #[test]
    fn what_is_no_time_reads_as_none() {
        for text in [
            "",
            "yesterday",
            "2026-13-01",
            "Sat, 31 Foo 2026 12:00:00 GMT",
            "12:00",
        ] {
            assert_eq!(read(text), None, "{text}");
        }
    }
}
