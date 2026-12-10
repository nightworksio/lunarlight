// The proleptic Gregorian calendar as numbers, and a time on a wall clock, as the Rust crate's
// `jiff` holds them. Each count takes any year and works in whole numbers, so a date far from 1970
// is counted as exactly as one near it.

/** The seconds in a day. */
const DAY = 86_400;

/** The days of a 400-year cycle. */
const CYCLE = 146_097;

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

/** The days from 1 January 1970 to a date, negative before it, by Howard Hinnant's algorithm. */
export function days(year: number, month: number, day: number): number {
    const shifted = month <= 2 ? year - 1 : year;
    const era = Math.floor(shifted / 400);
    const ofEra = shifted - era * 400;
    const ofYear = Math.floor((153 * (month > 2 ? month - 3 : month + 9) + 2) / 5) + day - 1;
    const ofCycle = ofEra * 365 + Math.floor(ofEra / 4) - Math.floor(ofEra / 100) + ofYear;
    return era * CYCLE + ofCycle - 719_468;
}

/** The date `count` days from 1 January 1970, as a year, a month and a day. */
export function civil(count: number): readonly [number, number, number] {
    const shifted = count + 719_468;
    const era = Math.floor(shifted / CYCLE);
    const ofCycle = shifted - era * CYCLE;
    const ofEra = Math.floor(
        (ofCycle -
            Math.floor(ofCycle / 1460) +
            Math.floor(ofCycle / 36_524) -
            Math.floor(ofCycle / (CYCLE - 1))) /
            365,
    );
    const ofYear = ofCycle - (365 * ofEra + Math.floor(ofEra / 4) - Math.floor(ofEra / 100));
    const moved = Math.floor((5 * ofYear + 2) / 153);
    const day = ofYear - Math.floor((153 * moved + 2) / 5) + 1;
    const month = moved < 10 ? moved + 3 : moved - 9;
    return [ofEra + era * 400 + (month <= 2 ? 1 : 0), month, day];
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
