use jiff::civil::{DateTime, date};

use super::{Cron, MOST_BYTES, SHORTCUTS};
use crate::error::{Error, Field};

/// Monday 3 March 2025 at `hour`:`minute`.
fn monday(hour: i8, minute: i8) -> DateTime {
    date(2025, 3, 3).at(hour, minute, 0, 0)
}

fn fires(text: &str, at: DateTime) -> bool {
    Cron::parse(text).is_ok_and(|cron| cron.names(at))
}

fn cron(text: &str) -> Cron {
    Cron::parse(text).unwrap()
}

#[test]
fn a_five_field_expression_fires_in_the_minutes_it_names() {
    assert!(fires("30 4 * * *", monday(4, 30)));
    assert!(!fires("30 4 * * *", monday(4, 31)));
    assert!(fires("*/15 9-17 * * 1-5", monday(9, 45)));
    assert!(!fires("*/15 9-17 * * 1-5", monday(18, 0)));
    assert!(fires("5,35 * * 3 *", monday(12, 35)));
    assert!(fires("10-59/20 * * * *", monday(0, 50)));
    assert!(!fires("10-59/20 * * * *", monday(0, 0)));
    assert!(fires("0-10/5 * * * *", monday(1, 10)));
    assert!(!fires("0-10/5 * * * *", monday(1, 15)));
    assert!(!fires("* * * 4 *", monday(1, 15)));
}

#[test]
fn the_seconds_of_a_wall_clock_are_not_read() {
    assert!(cron("30 4 * * *").names(date(2025, 3, 3).at(4, 30, 59, 999)));
}

#[test]
fn each_shortcut_fires_as_the_expression_it_stands_for() {
    for (shortcut, expression) in SHORTCUTS {
        assert_eq!(Cron::parse(shortcut), Cron::parse(expression), "{shortcut}");
    }
    assert!(fires("@hourly", monday(7, 0)));
    assert!(fires("@daily", monday(0, 0)));
    assert!(!fires("@weekly", monday(0, 0)));
    assert!(!fires("@monthly", monday(0, 0)));
    assert!(fires(" \t@daily\t ", monday(0, 0)));
    assert!(fires("@midnight", monday(0, 0)));
    assert!(!fires("@midnight", monday(0, 1)));
    let new_year = date(2026, 1, 1).at(0, 0, 0, 0);
    assert!(fires("@yearly", new_year));
    assert!(fires("@annually", new_year));
    assert!(!fires("@yearly", date(2026, 2, 1).at(0, 0, 0, 0)));
    assert_eq!(Cron::parse("@yearly"), Cron::parse("0 0 1 1 *"));
    assert_eq!(Cron::parse("@annually"), Cron::parse("0 0 1 1 *"));
    assert_eq!(Cron::parse("@midnight"), Cron::parse("0 0 * * *"));
}

#[test]
fn sunday_is_both_zero_and_seven() {
    let sunday = date(2025, 3, 2).at(0, 0, 0, 0);
    assert!(fires("0 0 * * 7", sunday));
    assert_eq!(Cron::parse("0 0 * * 7"), Cron::parse("0 0 * * 0"));
    assert_eq!(cron("0 0 * * 5-7").values(Field::Weekday), [0, 5, 6]);
    assert_eq!(cron("0 0 * * */7").values(Field::Weekday), [0]);
}

/// Narrowed both ways, either the day of the month or the day of the week is
/// enough.
#[test]
fn a_day_of_the_month_and_a_day_of_the_week_both_narrowed_fire_on_either() {
    assert!(fires("0 0 1 * 1", monday(0, 0)));
    assert!(fires("0 0 3 * 5", monday(0, 0)));
    assert!(!fires("0 0 1 * 5", monday(0, 0)));
    assert!(!fires("0 0 1 * *", monday(0, 0)));
    assert!(cron("0 0 1 * 1").either_day());
    assert!(!cron("0 0 1 * *").either_day());
}

/// A step of a whole hour or a whole day is the longest, and names the first
/// value of what it follows.
#[test]
fn a_step_of_the_whole_field_names_its_first_value() {
    use Field::{Day, Hour, Minute, Month, Weekday};

    let whole = cron("*/60 */24 */31 */12 *");
    assert_eq!(whole.values(Minute), [0]);
    assert_eq!(whole.values(Hour), [0]);
    assert_eq!(whole.values(Day), [1]);
    assert_eq!(whole.values(Month), [1]);
    assert_eq!(cron("15-45/60 * * * *").values(Minute), [15]);
    assert_eq!(cron("* * * * */7").values(Weekday), [0]);
}

/// A field that starts with `*` is not narrowed, a step after it included, so
/// both days have to fit.
#[test]
fn a_day_written_from_a_star_is_not_narrowed() {
    assert!(!cron("0 0 */2 * 1").either_day());
    assert!(!cron("0 0 1 * */2").either_day());
    // The 3rd is odd and a Monday, so both fit; the 4th is a Tuesday.
    assert!(fires("0 0 */2 * 1", monday(0, 0)));
    assert!(!fires("0 0 */2 * 1", date(2025, 3, 5).at(0, 0, 0, 0)));
    assert!(!fires("0 0 */2 * 2", date(2025, 3, 4).at(0, 0, 0, 0)));
}

#[test]
fn a_field_reads_its_values_from_the_least() {
    let read = cron("59,0,30-31 23 31 12 0");
    assert_eq!(read.values(Field::Minute), [0, 30, 31, 59]);
    assert_eq!(read.values(Field::Hour), [23]);
    assert_eq!(read.values(Field::Day), [31]);
    assert_eq!(read.values(Field::Month), [12]);
    assert_eq!(read.values(Field::Weekday), [0]);
    assert_eq!(cron("* * * * *").values(Field::Day).len(), 31);
    assert_eq!(cron("05 004 * * *").values(Field::Hour), [4]);
}

#[test]
fn it_is_read_from_a_text_as_any_value_is() {
    assert_eq!("@daily".parse::<Cron>(), Cron::parse("0 0 * * *"));
}

#[test]
fn each_way_a_text_is_no_schedule_has_its_reason() {
    use Field::{Day, Hour, Minute, Month, Weekday};
    let refused = [
        ("", Error::Fields { found: 0 }),
        ("   ", Error::Fields { found: 0 }),
        ("* * * *", Error::Fields { found: 4 }),
        ("* * * * * *", Error::Fields { found: 6 }),
        ("@Yearly", Error::Shortcut),
        ("@reboot", Error::Shortcut),
        ("@Daily", Error::Shortcut),
        ("60 * * * *", Error::OutOfBounds { field: Minute }),
        ("* 24 * * *", Error::OutOfBounds { field: Hour }),
        ("* * 0 * *", Error::OutOfBounds { field: Day }),
        ("* * * 13 *", Error::OutOfBounds { field: Month }),
        ("* * * * 8", Error::OutOfBounds { field: Weekday }),
        ("99999999999 * * * *", Error::OutOfBounds { field: Minute }),
        ("60-1 * * * *", Error::OutOfBounds { field: Minute }),
        ("70-80/5 * * * *", Error::OutOfBounds { field: Minute }),
        ("70/5 * * * *", Error::Step { field: Minute }),
        ("10/20 * * * *", Error::Step { field: Minute }),
        ("5/1 * * * *", Error::Step { field: Minute }),
        ("0 0 1/2 * *", Error::Step { field: Day }),
        ("*/2,5/2 * * * *", Error::Step { field: Minute }),
        ("* * 0-5 * *", Error::OutOfBounds { field: Day }),
        ("*/0 * * * *", Error::Step { field: Minute }),
        ("*/61 * * * *", Error::Step { field: Minute }),
        ("* */25 * * *", Error::Step { field: Hour }),
        ("* * */32 * *", Error::Step { field: Day }),
        ("* * * */13 *", Error::Step { field: Month }),
        ("* * * * */8", Error::Step { field: Weekday }),
        ("*/x * * * *", Error::Name { field: Minute }),
        ("*/ * * * *", Error::Value { field: Minute }),
        ("5-1 * * * *", Error::Backwards { field: Minute }),
        ("1,,2 * * * *", Error::Value { field: Minute }),
        ("-1 * * * *", Error::Value { field: Minute }),
        ("+5 * * * *", Error::Value { field: Minute }),
        ("1/2/3 * * * *", Error::Value { field: Minute }),
        ("*-5 * * * *", Error::Value { field: Minute }),
        ("1-2-3 * * * *", Error::Value { field: Minute }),
        ("MON * * * *", Error::Name { field: Minute }),
        ("0 0 * JAN *", Error::Name { field: Month }),
        ("0 0 * * mon-fri", Error::Name { field: Weekday }),
        ("0 0 L * *", Error::Special { field: Day }),
        ("0 0 15W * *", Error::Special { field: Day }),
        ("0 0 LW * *", Error::Special { field: Day }),
        ("0 0 * * 5L", Error::Special { field: Weekday }),
        ("0 0 * * 1#2", Error::Special { field: Weekday }),
        ("0 0 ? * 1", Error::Special { field: Day }),
        ("0 0 30 2 *", Error::Never),
        ("0 0 31 4,6,9,11 *", Error::Never),
        ("0 0 30,31 2 *", Error::Never),
        ("0\u{a0}0 * * *", Error::Fields { found: 4 }),
        ("0 0 * * *\n", Error::Value { field: Weekday }),
    ];
    for (text, error) in refused {
        assert_eq!(Cron::parse(text), Err(error), "{text:?}");
    }
}

#[test]
fn a_day_its_month_sometimes_has_is_a_schedule() {
    assert!(Cron::parse("0 0 29 2 *").is_ok());
    assert!(Cron::parse("0 0 31 2,3 *").is_ok());
    // Either day is enough, and every month has Mondays.
    assert!(Cron::parse("0 0 30 2 1").is_ok());
    // From a star, the day of the week narrows the 29th of February further,
    // and some years it falls on a Sunday.
    assert!(Cron::parse("0 0 29 2 */7").is_ok());
}

#[test]
fn a_text_past_the_bound_is_refused_before_it_is_read() {
    let long = format!("{} * * * *", "0,".repeat(MOST_BYTES));
    assert_eq!(
        Cron::parse(&long),
        Err(Error::TooLong { limit: MOST_BYTES })
    );
    let at_the_bound = format!("{:<width$}", "* * * * *", width = MOST_BYTES);
    assert!(Cron::parse(&at_the_bound).is_ok());
}

#[test]
fn the_next_minute_is_found_field_by_field() {
    let wall = |year, month, day, hour, minute| date(year, month, day).at(hour, minute, 0, 0);
    let next = |text: &str, from| cron(text).next_wall(from);
    // The minute itself, where it fires.
    assert_eq!(
        next("30 4 * * *", wall(2025, 3, 3, 4, 30)),
        Some(wall(2025, 3, 3, 4, 30))
    );
    // Later the same hour, a later hour, the next day.
    assert_eq!(
        next("*/20 * * * *", wall(2025, 3, 3, 4, 31)),
        Some(wall(2025, 3, 3, 4, 40))
    );
    assert_eq!(
        next("10 */6 * * *", wall(2025, 3, 3, 4, 31)),
        Some(wall(2025, 3, 3, 6, 10))
    );
    assert_eq!(
        next("10 3 * * *", wall(2025, 3, 3, 4, 31)),
        Some(wall(2025, 3, 4, 3, 10))
    );
    // An hour that fires but has no minute left moves to the next hour.
    assert_eq!(
        next("10 4,5 * * *", wall(2025, 3, 3, 4, 31)),
        Some(wall(2025, 3, 3, 5, 10))
    );
    assert_eq!(
        next("10 4 * * *", wall(2025, 3, 3, 4, 31)),
        Some(wall(2025, 3, 4, 4, 10))
    );
    assert_eq!(
        next("10 23 * * *", wall(2025, 3, 3, 23, 31)),
        Some(wall(2025, 3, 4, 23, 10))
    );
    // The next month that fires, and the next year.
    assert_eq!(
        next("0 0 1 6 *", wall(2025, 3, 3, 4, 31)),
        Some(wall(2025, 6, 1, 0, 0))
    );
    assert_eq!(
        next("0 0 1 1 *", wall(2025, 3, 3, 4, 31)),
        Some(wall(2026, 1, 1, 0, 0))
    );
    assert_eq!(
        next("0 0 31 * *", wall(2025, 4, 1, 0, 0)),
        Some(wall(2025, 5, 31, 0, 0))
    );
    // The 29th of February comes once in four years, and in 2100 not at all.
    assert_eq!(
        next("0 0 29 2 *", wall(2025, 3, 3, 0, 0)),
        Some(wall(2028, 2, 29, 0, 0))
    );
    assert_eq!(
        next("0 0 29 2 *", wall(2097, 1, 1, 0, 0)),
        Some(wall(2104, 2, 29, 0, 0))
    );
    // On a Sunday, which a 29th of February is in 2032 and next in 2060.
    assert_eq!(
        next("0 0 29 2 */7", wall(2025, 1, 1, 0, 0)),
        Some(wall(2032, 2, 29, 0, 0))
    );
    assert_eq!(
        next("0 0 29 2 */7", wall(2032, 3, 1, 0, 0)),
        Some(wall(2060, 2, 29, 0, 0))
    );
    // Either day: the 13th or a Friday, whichever is first.
    assert_eq!(
        next("0 0 13 * 5", wall(2025, 3, 3, 0, 0)),
        Some(wall(2025, 3, 7, 0, 0))
    );
}

#[test]
fn there_is_no_next_minute_past_the_year_9999() {
    let wall = date(9999, 12, 31).at(23, 59, 0, 0);
    assert_eq!(cron("* * * * *").next_wall(wall), Some(wall));
    assert_eq!(cron("0 0 * * *").next_wall(wall), None);
    assert_eq!(
        cron("0 0 29 2 *").next_wall(date(9997, 3, 1).at(0, 0, 0, 0)),
        None
    );
}
