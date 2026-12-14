/**
 * The proleptic Gregorian calendar as numbers: a date as the days from 1 January 1970 and back,
 * whether a year is a leap year, the days of a month, the day of the week, and the days of the
 * 400-year era after which every date and weekday repeats, as the Rust crate
 * `lunarlight-calendar` counts them.
 *
 * Every package that holds a date to the calendar asks here, so that none counts a leap year
 * apart.
 */

export { civil, days, daysIn, ERA, leap, weekday } from './calendar.ts';
