# @nightworksio/lunarlight-calendar

The proleptic Gregorian calendar as numbers: a date as the days from 1970 and
back, whether a year is a leap year, the days of a month, and the day of the
week. It counts the same days as the Rust crate `lunarlight-calendar`, and the
shared vectors in `vectors/calendar` hold both to that. It runs in Node, in a
browser and in a Cloudflare Worker.

```ts
import { civil, days, daysIn, leap, weekday } from '@nightworksio/lunarlight-calendar';

days(2000, 3, 1); // 11017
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
  negative before it, and `civil(count)` the date a count is, as a year, a
  month and a day, both by Howard Hinnant's algorithms.
- `leap(year)` is whether a year is a leap year: a multiple of 4 and not of
  100, or of 400, the year 0 among them.
- `daysIn(year, month)` is the days of a month, and 0 for a month there is
  not: February has 29 in a leap year.
- `weekday(count)` is the day of the week a count of days is, from 0 for
  Monday to 6 for Sunday, as ISO 8601 orders a week, before 1970 as after
  it.

The days are counted in eras of 400 years, each of the same length, from a
year that starts in March, so a leap day is the last of its year. Each takes
any year and works in whole numbers, so a date far from 1970 is counted as
exactly as one near it. It depends on no other package.
