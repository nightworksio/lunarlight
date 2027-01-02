# lunarlight-calendar

Layer 0, base: the proleptic Gregorian calendar as numbers, a date as
the days from 1 January 1970 and back, whether a year is a leap year, the
days of a month, and the day of the week.

A date is checked, compared and stepped through as a count of days:

- `days` counts the days from 1 January 1970 to a date, negative before
  it, or answers `None` for a month or a day the year does not have, and
  `civil` is the date a count is, both by Howard Hinnant's algorithms.
- `leap` is whether a year has a 29 February, and `days_in` the days
  of a month in a year, and 0 for a month there is not: the one leap-year
  rule every component that holds a date to the calendar asks, `ident` a
  birth date in a personal number and `ical` the days a recurrence walks
  through.
- `weekday` is the day of the week a count is, Monday as 0, the one rule
  `ical` walks a week by, and `ERA` the days of 400 years, after which
  every date and weekday repeats.
- `is_date`, `is_time` and `is_date_time` are whether a text is a
  date, a time or a moment as RFC 3339 writes one, its day held to
  `days_in`: the one grammar `schema`'s formats and `cloudevents`'
  `time` read a moment by.

```rust
use lunarlight_calendar::{civil, days, days_in, leap, weekday};

assert_eq!(days(2000, 3, 1), Some(11_017));
assert_eq!(days(2100, 2, 29), None);
assert_eq!(civil(11_017), (2000, 3, 1));
assert_eq!(days_in(2100, 2), 28);
assert_eq!(days_in(2000, 2), 29);
assert!(leap(2000) && !leap(2100));
assert_eq!(weekday(11_017), 2);
```

The days are counted in eras of 400 years, each of the same length, from
a year that starts in March, so that a leap day is the last of its year
and the months before it never move.

Each count takes any year, the year 0 and those before it among them, and
works in whole numbers, so a date far from 1970 is counted as exactly as
one near it. A date within the years a calendar holds comes nowhere near
the bounds of an `i64`; each sum saturates rather than wraps all the same,
so a year past about 2.5 × 10¹⁶ counts to the bound and not past it.

A month or a day the year does not have, such as month 13 or 31
February, is no date, and `days` answers `None` for it rather than the
count of the date the formula would roll it into, so a caller cannot
take a date that is not there for the one after it.

The TypeScript package counts in doubles, so it answers the years
within 24 trillion of the year 0, whose days are all counted below
2⁵³, and refuses the rest; the vectors past them are this crate's alone.

Each count is a `const fn`, and the crate names nothing. The answers are in
`vectors/calendar/`, for every implementation that reads them.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
