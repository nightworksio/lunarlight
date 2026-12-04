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
pub(crate) const fn century(two_digits: i16, around: i16) -> i16 {
    let candidate = around / 100 * 100 + two_digits;
    if candidate - around > HALF_A_CENTURY {
        candidate - 100
    } else if around - candidate > HALF_A_CENTURY {
        candidate + 100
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
    let gap = entry_month - value_month;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn ymd(year: i16, month: i8, date: i8) -> Date {
        Date::new(year, month, date).unwrap()
    }

    #[test]
    fn a_day_the_calendar_does_not_have_is_refused() {
        assert_eq!(day(2026, 2, 28), Ok(ymd(2026, 2, 28)));
        assert_eq!(day(2028, 2, 29), Ok(ymd(2028, 2, 29)));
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
        assert_eq!(day(1000, 1, 1), Ok(ymd(1000, 1, 1)));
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
        assert_eq!(swift("260205", 2026), Ok(ymd(2026, 2, 5)));
        assert_eq!(swift("991231", 2026), Ok(ymd(1999, 12, 31)));
        assert_eq!(swift("260230", 2026), Err(Flaw::Date));
        assert_eq!(swift("2602", 2026), Err(Flaw::Date));
        assert_eq!(swift("2", 2026), Err(Flaw::Date));
        assert_eq!(swift("26020", 2026), Err(Flaw::Date));
        assert_eq!(swift("2602055", 2026), Err(Flaw::Date));
        assert_eq!(swift("26o205", 2026), Err(Flaw::Date));
        assert_eq!(swift("2602é", 2026), Err(Flaw::Date));
        assert_eq!(swift("é60205", 2026), Err(Flaw::Date));
    }
}
