# @nightworksio/lunarlight-calendar

The proleptic Gregorian calendar as numbers: a date as the days from 1970 and
back, whether a year is a leap year, the days of a month, and the day of the
week. It counts the same days as the Rust crate `lunarlight-calendar`, and the
shared vectors in `vectors/calendar` hold both to that. It runs in Node, in a
browser and in a Cloudflare Worker.

```ts
import { civil, days, daysIn, leap, weekday } from '@nightworksio/lunarlight-calendar';

days(2000, 3, 1); // 11017
days(2100, 2, 29); // undefined, as 2100 is no leap year
civil(11_017); // [2000, 3, 1]
daysIn(2100, 2); // 28
leap(2000); // true
weekday(11_017); // 2, a Wednesday
```

A date is checked, compared and stepped through as a count of days, and a
`Date` holds a moment, not a date, within years it bounds, so each package
that holds a date to the calendar asks here, and none counts a leap year
apart.

- `days(year, month, day)` is the days from 1 January 1970 to a date,
  negative before it, or `undefined` for a month or a day the year does
  not have, such as month 13 or 31 February, and `civil(count)` the date
  a count is, as a year, a month and a day, both by Howard Hinnant's
  algorithms.
- `leap(year)` is whether a year is a leap year: a multiple of 4 and not of
  100, or of 400, the year 0 among them.
- `daysIn(year, month)` is the days of a month, and 0 for a month there is
  not: February has 29 in a leap year.
- `weekday(count)` is the day of the week a count of days is, from 0 for
  Monday to 6 for Sunday, as ISO 8601 orders a week, before 1970 as after
  it.
- `isDate(text)`, `isTime(text)` and `isDateTime(text)` are whether a text
  is a date, a time or a moment as RFC 3339 writes one, its day held to
  `daysIn`: the one grammar the schema's formats and an event's `time` are
  read by.

The days are counted in eras of 400 years, each of the same length, from a
year that starts in March, so a leap day is the last of its year. It
depends on no other package.

A count is a double, which holds every whole number up to 2⁵³. So the
years counted are those within 24 trillion of the year 0, every day of
which counts below 2⁵³, and within them each count is exactly the Rust
crate's. A year that is no whole number or is past them, and a count
that is no day of them, is refused with a `RangeError`, where the crate
counts on in an `i64` until it saturates.
