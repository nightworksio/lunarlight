//! Reading a day out of the way a format writes it.
//!
//! A date from a bank's file is refused when it is not a day of the
//! calendar. Parsers that roll an impossible component forward book 31
//! February on 3 March without a word, and a year written in two digits
//! where four were asked for lands in the first century.

use jiff::civil::Date;

use crate::error::Flaw;

/// The earliest year a statement is dated in. A four-digit pattern handed
/// `26-05-01` would otherwise book the row in the year 26.
const EARLIEST_YEAR: i16 = 1000;

/// How far a two-digit year may lie from the year the file is read in.
const HALF_A_CENTURY: i16 = 50;

/// How far apart, in months, a value date and its entry date may lie before
/// the calendar must have turned between them.
const HALF_A_YEAR: i16 = 6;

/// The day `year`-`month`-`day`, when the calendar has it.
pub(crate) fn day(year: i16, month: i16, day: i16) -> Result<Date, Flaw> {
    let (Ok(month), Ok(day)) = (i8::try_from(month), i8::try_from(day)) else {
        return Err(Flaw::Date);
    };
    if year < EARLIEST_YEAR {
        return Err(Flaw::Date);
    }
    Date::new(year, month, day).map_err(|_| Flaw::Date)
}

/// The number `text` writes in ASCII digits and nothing else. A sign or a
/// space is not a digit, which is all `str::parse` alone would let through.
pub(crate) fn number<T: std::str::FromStr>(text: &str) -> Option<T> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// The full year a two-digit year means when the file is read in `around`:
/// the one within fifty years of it, and the one in `around`'s own century
/// when both are exactly fifty away.
///
/// SWIFT and CODA dates carry no century. Fixing one would put a statement
/// of 1999 in 2099 or the reverse, so the caller says which year it is.
///
/// The year is the caller's, and may be any `i16`. Near the ends of its
/// range a century may not exist, and the year stops at the end instead
/// of wrapping to the other.
pub(crate) const fn century(two_digits: i16, around: i16) -> i16 {
    let candidate = (around / 100)
        .saturating_mul(100)
        .saturating_add(two_digits);
    if candidate.saturating_sub(around) > HALF_A_CENTURY {
        candidate.saturating_sub(100)
    } else if around.saturating_sub(candidate) > HALF_A_CENTURY {
        candidate.saturating_add(100)
    } else {
        candidate
    }
}

/// How many years the entry date of an MT940 line lies from its value date.
///
/// The entry date is a month and a day without a year. The two dates sit
/// days apart, so a month gap wider than half a year is the calendar turning
/// and a narrower one is not: a value of 31 January booked on 1 February is
/// the same year, and a value of 2 January booked on 31 December is the
/// year before.
pub(crate) const fn entry_year_offset(entry_month: i16, value_month: i16) -> i16 {
    // Months are 1 to 12, so their difference is far inside an `i16`.
    let gap = entry_month.saturating_sub(value_month);
    if gap > HALF_A_YEAR {
        -1
    } else if gap < -HALF_A_YEAR {
        1
    } else {
        0
    }
}

/// The six digits `YYMMDD` of a SWIFT date, in the century `around` gives.
pub(crate) fn swift(text: &str, around: i16) -> Result<Date, Flaw> {
    let (year, rest) = text.split_at_checked(2).ok_or(Flaw::Date)?;
    let (month, date) = rest.split_at_checked(2).ok_or(Flaw::Date)?;
    let year = century(number(year).ok_or(Flaw::Date)?, around);
    day(year, two(month)?, two(date)?)
}

/// Exactly two digits, as a number.
pub(crate) fn two(text: &str) -> Result<i16, Flaw> {
    if text.len() == 2 {
        number(text).ok_or(Flaw::Date)
    } else {
        Err(Flaw::Date)
    }
}

/// The day at the front of an ISO 8601 date or date-time: `2026-02-02`, with
/// or without a time after a `T`. The time and its offset are set aside,
/// because a statement books on the day the bank wrote.
pub(crate) fn iso(text: &str) -> Result<Date, Flaw> {
    let text = text.trim();
    let (date, time) = text.split_at_checked(10).unwrap_or((text, ""));
    if !(time.is_empty() || time.starts_with('T')) {
        return Err(Flaw::Date);
    }
    patterned("YYYY-MM-DD", date)
}

/// The day `text` writes in `pattern`.
///
/// A pattern is read a character at a time: `Y`, `M` and `D` each stand for
/// one digit of the year, the month and the day, `#` for a digit that is
/// not part of the day (the time of a timestamp), and anything else for
/// itself. `text` has to be exactly as long as the pattern, so `1-5-2026`
/// is not `DD-MM-YYYY`.
pub(crate) fn patterned(pattern: &str, text: &str) -> Result<Date, Flaw> {
    let (mut year, mut month, mut date) = (0i16, 0i16, 0i16);
    let mut written = text.chars();
    for expected in pattern.chars() {
        let found = written.next().ok_or(Flaw::Date)?;
        let digit = found
            .to_digit(10)
            .and_then(|digit| i16::try_from(digit).ok());
        let (part, digit) = match (expected, digit) {
            ('Y', Some(digit)) => (&mut year, digit),
            ('M', Some(digit)) => (&mut month, digit),
            ('D', Some(digit)) => (&mut date, digit),
            ('#', Some(_)) => continue,
            ('Y' | 'M' | 'D' | '#', None) => return Err(Flaw::Date),
            (literal, _) if literal == found => continue,
            _ => return Err(Flaw::Date),
        };
        *part = part
            .checked_mul(10)
            .and_then(|shifted| shifted.checked_add(digit))
            .ok_or(Flaw::Date)?;
    }
    if written.next().is_some() {
        return Err(Flaw::Date);
    }
    day(year, month, date)
}

/// The day a PayPal export writes: `4/3/2026`, the month first and
/// neither it nor the day padded, or an ISO date in the exports that
/// write one.
pub(crate) fn slashed(text: &str) -> Result<Date, Flaw> {
    let text = text.trim();
    let mut parts = text.split('/');
    let (Some(month), Some(date), Some(year), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return iso(text);
    };
    if month.len() > 2 || date.len() > 2 || year.len() != 4 {
        return Err(Flaw::Date);
    }
    let part = |digits: &str| number::<i16>(digits).ok_or(Flaw::Date);
    day(part(year)?, part(month)?, part(date)?)
}

/// The six digits `DDMMYY` of a CODA date, in the century `around` gives.
pub(crate) fn coda(text: &str, around: i16) -> Result<Date, Flaw> {
    let (date, rest) = text.split_at_checked(2).ok_or(Flaw::Date)?;
    let (month, year) = rest.split_at_checked(2).ok_or(Flaw::Date)?;
    let year = century(two(year)?, around);
    day(year, two(month)?, two(date)?)
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn a_day_the_calendar_does_not_have_is_refused() {
        assert_eq!(day(2026, 2, 28), Ok(date(2026, 2, 28)));
        assert_eq!(day(2028, 2, 29), Ok(date(2028, 2, 29)));
        assert_eq!(day(2026, 2, 29), Err(Flaw::Date));
        assert_eq!(day(2026, 2, 31), Err(Flaw::Date));
        assert_eq!(day(2026, 13, 1), Err(Flaw::Date));
        assert_eq!(day(2026, 0, 1), Err(Flaw::Date));
        assert_eq!(day(2026, 1, 0), Err(Flaw::Date));
        assert_eq!(day(2026, 300, 1), Err(Flaw::Date));
        assert_eq!(day(2026, 1, 300), Err(Flaw::Date));
    }

    #[test]
    fn a_year_before_the_first_millennium_is_refused() {
        assert_eq!(day(1000, 1, 1), Ok(date(1000, 1, 1)));
        assert_eq!(day(999, 12, 31), Err(Flaw::Date));
        assert_eq!(day(26, 5, 1), Err(Flaw::Date));
    }

    #[test]
    fn a_number_is_digits_and_nothing_else() {
        assert_eq!(number::<i16>("0042"), Some(42));
        assert_eq!(number::<i16>("+42"), None);
        assert_eq!(number::<i16>("-42"), None);
        assert_eq!(number::<i16>(" 42"), None);
        assert_eq!(number::<i16>(""), None);
        assert_eq!(number::<i8>("999"), None);
    }

    #[test]
    fn a_two_digit_year_is_the_one_within_fifty_years_of_the_reading() {
        assert_eq!(century(26, 2026), 2026);
        assert_eq!(century(99, 2026), 1999);
        assert_eq!(century(76, 2026), 2076);
        assert_eq!(century(77, 2026), 1977);
        assert_eq!(century(0, 1999), 2000);
        assert_eq!(century(48, 1999), 2048);
        assert_eq!(century(49, 1999), 1949);
        assert_eq!(century(50, 1999), 1950);
        assert_eq!(century(1, 2099), 2101);
    }

    #[test]
    fn an_entry_date_is_in_another_year_only_across_more_than_half_a_year() {
        assert_eq!(entry_year_offset(2, 1), 0);
        assert_eq!(entry_year_offset(1, 2), 0);
        assert_eq!(entry_year_offset(12, 1), -1);
        assert_eq!(entry_year_offset(1, 12), 1);
        assert_eq!(entry_year_offset(7, 1), 0);
        assert_eq!(entry_year_offset(8, 1), -1);
        assert_eq!(entry_year_offset(1, 7), 0);
        assert_eq!(entry_year_offset(1, 8), 1);
    }

    #[test]
    fn a_swift_date_is_year_month_day_in_two_digits_each() {
        assert_eq!(swift("260205", 2026), Ok(date(2026, 2, 5)));
        assert_eq!(swift("991231", 2026), Ok(date(1999, 12, 31)));
        assert_eq!(swift("260230", 2026), Err(Flaw::Date));
        assert_eq!(swift("2602", 2026), Err(Flaw::Date));
        assert_eq!(swift("2", 2026), Err(Flaw::Date));
        assert_eq!(swift("26020", 2026), Err(Flaw::Date));
        assert_eq!(swift("2602055", 2026), Err(Flaw::Date));
        assert_eq!(swift("26o205", 2026), Err(Flaw::Date));
        assert_eq!(swift("2602é", 2026), Err(Flaw::Date));
        assert_eq!(swift("é60205", 2026), Err(Flaw::Date));
    }

    #[test]
    fn an_iso_day_is_read_off_the_front_of_a_date_or_a_date_time() {
        assert_eq!(iso("2026-02-02"), Ok(date(2026, 2, 2)));
        assert_eq!(iso(" 2026-02-02\n"), Ok(date(2026, 2, 2)));
        assert_eq!(iso("2026-02-04T21:12:27.273+02:00"), Ok(date(2026, 2, 4)));
        assert_eq!(iso("2026-02-02 21:12:27"), Err(Flaw::Date));
        assert_eq!(iso("2026-02-30"), Err(Flaw::Date));
        assert_eq!(iso("2026-2-2"), Err(Flaw::Date));
        assert_eq!(iso("02-02-2026"), Err(Flaw::Date));
        assert_eq!(iso(""), Err(Flaw::Date));
    }

    #[test]
    fn a_pattern_reads_exactly_the_shape_it_spells() {
        assert_eq!(patterned("DD-MM-YYYY", "02-03-2026"), Ok(date(2026, 3, 2)));
        assert_eq!(patterned("YYYYMMDD", "20260501"), Ok(date(2026, 5, 1)));
        assert_eq!(
            patterned("YYYY-MM-DD ##:##:##", "2026-05-02 12:00:00"),
            Ok(date(2026, 5, 2))
        );
        assert_eq!(patterned("DD-MM-YYYY", "2-3-2026"), Err(Flaw::Date));
        assert_eq!(patterned("DD-MM-YYYY", "02-03-26"), Err(Flaw::Date));
        assert_eq!(patterned("DD-MM-YYYY", "02-03-2026 "), Err(Flaw::Date));
        assert_eq!(patterned("DD-MM-YYYY", "02/03/2026"), Err(Flaw::Date));
        // A letter of the pattern stands for a digit, and never for itself.
        assert_eq!(patterned("YYYY-MM-DD", "Y026-01-05"), Err(Flaw::Date));
        assert_eq!(patterned("YYYY-MM-DD ##", "2026-01-05 #1"), Err(Flaw::Date));
        assert_eq!(patterned("DD-MM-YYYY", "31-02-2026"), Err(Flaw::Date));
        assert_eq!(patterned("DD-MM-YYYY", "aa-03-2026"), Err(Flaw::Date));
        assert_eq!(
            patterned("YYYY-MM-DD ##:##:##", "2026-05-02 1x:00:00"),
            Err(Flaw::Date)
        );
        assert_eq!(patterned("DD-MM-YY", "02-03-26"), Err(Flaw::Date));
        assert_eq!(patterned("YYYYYY-MM-DD", "999999-03-02"), Err(Flaw::Date));
        assert_eq!(patterned("DDDD-MM-YYYY", "9999-03-2026"), Err(Flaw::Date));
        assert_eq!(patterned("DD-MMMM-YYYY", "02-9999-2026"), Err(Flaw::Date));
        assert_eq!(patterned("DD-MM-YYYY", "02-03"), Err(Flaw::Date));
    }

    #[test]
    fn a_slashed_day_puts_the_month_first_and_pads_nothing() {
        assert_eq!(slashed("4/3/2026"), Ok(date(2026, 4, 3)));
        assert_eq!(slashed(" 12/31/2026 "), Ok(date(2026, 12, 31)));
        assert_eq!(slashed("04/03/2026"), Ok(date(2026, 4, 3)));
        assert_eq!(slashed("2026-04-03"), Ok(date(2026, 4, 3)));
        for wrong in [
            "13/1/2026",
            "4/31/2026",
            "4/3/26",
            "4/3/02026",
            "004/3/2026",
            "4/003/2026",
            "4/3",
            "4/3/2026/1",
            "a/3/2026",
            "4/b/2026",
            "4/3/year",
            "+4/3/2026",
            "",
            "3-4-2026",
        ] {
            assert_eq!(slashed(wrong), Err(Flaw::Date), "{wrong}");
        }
    }

    #[test]
    fn a_coda_date_is_day_month_year_in_two_digits_each() {
        assert_eq!(coda("050226", 2026), Ok(date(2026, 2, 5)));
        assert_eq!(coda("311299", 2026), Ok(date(1999, 12, 31)));
        assert_eq!(coda("300226", 2026), Err(Flaw::Date));
        assert_eq!(coda("0502", 2026), Err(Flaw::Date));
        assert_eq!(coda("0", 2026), Err(Flaw::Date));
        assert_eq!(coda("05022é", 2026), Err(Flaw::Date));
        assert_eq!(coda("0502260", 2026), Err(Flaw::Date));
    }
}
