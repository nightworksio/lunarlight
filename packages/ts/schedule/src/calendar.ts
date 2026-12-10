// The proleptic Gregorian calendar as numbers, and a time on a wall clock, as the Rust crate's
// `jiff` holds them. Each count takes any year and works in whole numbers, so a date far from 1970
// is counted as exactly as one near it. A date is counted in days from 1970, and back, by `bytes`,
// which every package that counts them shares.

import { civil, days } from '@nightworksio/lunarlight-bytes';

export { civil, days };

/** The seconds in a day. */
const DAY = 86_400;

/** The first and the last year a wall clock is read in, as `jiff` holds them. */
export const FIRST_YEAR = -9999;
export const LAST_YEAR = 9999;

/** A time on a wall clock, with no zone, to the second: a missing second is the minute's first. */
export interface Wall {
    readonly year: number;
    readonly month: number;
    readonly day: number;
    readonly hour: number;
    readonly minute: number;
    readonly second?: number;
}

/** Whether `year` has a 29th of February. */
export function leap(year: number): boolean {
    return year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0);
}

/** The days of `month` in `year`. */
export function daysIn(year: number, month: number): number {
    if (month === 2) {
        return leap(year) ? 29 : 28;
    }
    return [4, 6, 9, 11].includes(month) ? 30 : 31;
}

/** The day of the week of a date, Sunday as 0. 1 January 1970 was a Thursday. */
export function weekday(year: number, month: number, day: number): number {
    return (((days(year, month, day) + 4) % 7) + 7) % 7;
}

/** The wall clock as seconds from 1970, as if it were UTC's. */
export function seconds(wall: Wall): number {
    return (
        days(wall.year, wall.month, wall.day) * DAY +
        wall.hour * 3600 +
        wall.minute * 60 +
        (wall.second ?? 0)
    );
}

/** The wall clock `count` seconds from 1970, as if it were UTC's, or nothing outside its years. */
export function fromSeconds(count: number): Wall | undefined {
    const day = Math.floor(count / DAY);
    const rest = count - day * DAY;
    const [year, month, date] = civil(day);
    if (year < FIRST_YEAR || year > LAST_YEAR) {
        return undefined;
    }
    return {
        year,
        month,
        day: date,
        hour: Math.floor(rest / 3600),
        minute: Math.floor((rest % 3600) / 60),
        second: rest % 60,
    };
}

/** The same day as `wall` at `minute` minutes past midnight, on the minute. */
export function at(wall: Wall, minute: number): Wall {
    return { ...wall, hour: Math.floor(minute / 60), minute: minute % 60, second: 0 };
}

/** Whether `wall` is a time the calendar has, in the years it is read in. */
export function real(wall: Wall): boolean {
    const second = wall.second ?? 0;
    return (
        [wall.year, wall.month, wall.day, wall.hour, wall.minute, second].every(Number.isInteger) &&
        wall.year >= FIRST_YEAR &&
        wall.year <= LAST_YEAR &&
        wall.month >= 1 &&
        wall.month <= 12 &&
        wall.day >= 1 &&
        wall.day <= daysIn(wall.year, wall.month) &&
        wall.hour >= 0 &&
        wall.hour <= 23 &&
        wall.minute >= 0 &&
        wall.minute <= 59 &&
        second >= 0 &&
        second <= 59
    );
}
