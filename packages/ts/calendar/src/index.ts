/**
 * The proleptic Gregorian calendar as numbers: a date as the days from 1 January 1970 and back,
 * whether a year is a leap year, the days of a month, the day of the week, and the days of the
 * 400-year era after which every date and weekday repeats, as the Rust crate
 * `lunarlight-calendar` counts them; and whether a text is a date, a time or a moment as RFC 3339
 * writes one, as it tells them.
 *
 * Every package that holds a date to the calendar asks here, so that none counts a leap year
 * apart.
 *
 * A date the year does not have, such as month 13 or 31 February, counts to `undefined`, as the
 * crate answers `None`. A count is a double, so the years counted are those within 24 trillion of
 * the year 0, every day of which is counted below 2^53, and a year or a count past them is refused
 * with a `RangeError`, where the crate counts on in an `i64`.
 */

export { civil, days, daysIn, ERA, leap, weekday } from './calendar.ts';
export { isDate, isDateTime, isTime } from './rfc3339.ts';
