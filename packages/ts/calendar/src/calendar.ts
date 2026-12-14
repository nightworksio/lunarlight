// The proleptic Gregorian calendar as a count of days from 1 January 1970, by Howard Hinnant's
// algorithm. Each count takes any year and works in whole numbers, so a date far from 1970 is
// counted as exactly as one near it, and a date before it is a negative count.
//
// The days are counted in eras of 400 years, each of the same length, from a year that starts in
// March, so that a leap day is the last of its year and the months before it never move.

/**
 * The days of a 400-year era, after which the calendar's dates and weekdays repeat: a walk through
 * dates that has met no day it looks for within one era will meet none, as a recurrence that names
 * no day the calendar holds does not.
 */
export const ERA = 146_097;

/** The days from 1 March of the year 0 to 1 January 1970. */
const EPOCH = 719_468;

/** The days from 1 January 1970 to a date, negative before it. */
export function days(year: number, month: number, day: number): number {
    const shifted = month <= 2 ? year - 1 : year;
    const era = Math.floor(shifted / 400);
    const yearOfEra = shifted - era * 400;
    const dayOfYear = Math.floor((153 * (month > 2 ? month - 3 : month + 9) + 2) / 5) + day - 1;
    const dayOfEra =
        yearOfEra * 365 + Math.floor(yearOfEra / 4) - Math.floor(yearOfEra / 100) + dayOfYear;
    return era * ERA + dayOfEra - EPOCH;
}

/** The date `count` days from 1 January 1970, as a year, a month and a day. */
export function civil(count: number): readonly [number, number, number] {
    const shifted = count + EPOCH;
    const era = Math.floor(shifted / ERA);
    const dayOfEra = shifted - era * ERA;
    const yearOfEra = Math.floor(
        (dayOfEra -
            Math.floor(dayOfEra / 1460) +
            Math.floor(dayOfEra / 36_524) -
            Math.floor(dayOfEra / (ERA - 1))) /
            365,
    );
    const dayOfYear =
        dayOfEra - (365 * yearOfEra + Math.floor(yearOfEra / 4) - Math.floor(yearOfEra / 100));
    const moved = Math.floor((5 * dayOfYear + 2) / 153);
    const day = dayOfYear - Math.floor((153 * moved + 2) / 5) + 1;
    const month = moved < 10 ? moved + 3 : moved - 9;
    return [yearOfEra + era * 400 + (month <= 2 ? 1 : 0), month, day];
}

/**
 * Whether `year` is a leap year, whose February has 29 days: a multiple of 4 and not of 100, or of
 * 400, the year 0 among them. Each package that holds a date to the calendar asks here, so that
 * none counts a leap year apart.
 */
export function leap(year: number): boolean {
    return year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0);
}

/** The days of `month`, from 1 to 12, in `year`, or 0 where there is no such month. */
export function daysIn(year: number, month: number): number {
    return [31, leap(year) ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][month - 1] ?? 0;
}

/**
 * The day of the week of the day `count` days from 1 January 1970, from 0 for Monday to 6 for
 * Sunday, in the order ISO 8601 counts a week in: 1 January 1970 was a Thursday, 3. A week is seven
 * days before 1970 as after it, so a count before it is a weekday too.
 */
export function weekday(count: number): number {
    return (((count + 3) % 7) + 7) % 7;
}
