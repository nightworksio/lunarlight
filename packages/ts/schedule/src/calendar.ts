// The proleptic Gregorian calendar as numbers, and a time on a wall clock, as the Rust crate's
// `jiff` holds them. A date is counted in days from 1970, and back, and a month's days and a day's
// weekday are counted, by `calendar`, which every package that counts them shares; a date the
// calendar does not have is refused, as `jiff` refuses one, rather than counted as another.

import { civil, days, daysIn, weekday as fromMonday } from '@nightworksio/lunarlight-calendar';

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

/**
 * The days from 1970 to a date, negative before it.
 *
 * @throws {RangeError} where the year has no such month or the month no such day
 */
export function dayOf(year: number, month: number, day: number): number {
    const count = days(year, month, day);
    if (count === undefined) {
        throw new RangeError(`${[year, month, day].map(String).join(' ')} is no date`);
    }
    return count;
}

/**
 * The day of the week of a date, Sunday as 0, as cron counts one: `calendar`'s, from Monday.
 *
 * @throws {RangeError} where the year has no such month or the month no such day
 */
export function weekday(year: number, month: number, day: number): number {
    return (fromMonday(dayOf(year, month, day)) + 1) % 7;
}

/**
 * The wall clock as seconds from 1970, as if it were UTC's.
 *
 * @throws {RangeError} where the year has no such month or the month no such day
 */
export function seconds(wall: Wall): number {
    return (
        dayOf(wall.year, wall.month, wall.day) * DAY +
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

/** Whether `wall` is a time the calendar has, its year aside, which a caller holds to its own. */
export function real(wall: Wall): boolean {
    const second = wall.second ?? 0;
    return (
        [wall.year, wall.month, wall.day, wall.hour, wall.minute, second].every(Number.isInteger) &&
        // A month there is not has no days, so no day of it is one.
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
