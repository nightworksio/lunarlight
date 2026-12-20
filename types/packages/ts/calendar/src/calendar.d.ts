/**
 * The days of a 400-year era, after which the calendar's dates and weekdays repeat: a walk through
 * dates that has met no day it looks for within one era will meet none, as a recurrence that names
 * no day the calendar holds does not.
 */
export declare const ERA = 146097;
/** The days from 1 January 1970 to a date, negative before it. */
export declare function days(year: number, month: number, day: number): number;
/** The date `count` days from 1 January 1970, as a year, a month and a day. */
export declare function civil(count: number): readonly [number, number, number];
/**
 * Whether `year` is a leap year, whose February has 29 days: a multiple of 4 and not of 100, or of
 * 400, the year 0 among them. Each package that holds a date to the calendar asks here, so that
 * none counts a leap year apart.
 */
export declare function leap(year: number): boolean;
/** The days of `month`, from 1 to 12, in `year`, or 0 where there is no such month. */
export declare function daysIn(year: number, month: number): number;
/**
 * The day of the week of the day `count` days from 1 January 1970, from 0 for Monday to 6 for
 * Sunday, in the order ISO 8601 counts a week in: 1 January 1970 was a Thursday, 3. A week is seven
 * days before 1970 as after it, so a count before it is a weekday too.
 */
export declare function weekday(count: number): number;
