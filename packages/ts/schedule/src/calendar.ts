// The proleptic Gregorian calendar as numbers, and a minute on a wall clock, as the Rust crate's
// `jiff` holds them.

/** The seconds in a day. */
const DAY = 86_400;

/** The days of a 400-year cycle. */
const CYCLE = 146_097;

/** The first and the last year a wall clock is read in, as `jiff` holds them. */
export const FIRST_YEAR = -9999;
export const LAST_YEAR = 9999;

/** A minute on a wall clock, with no zone. */
export interface Wall {
    readonly year: number;
    readonly month: number;
    readonly day: number;
    readonly hour: number;
    readonly minute: number;
}

/** Whether `year` has a 29th of February. */
function leap(year: number): boolean {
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
function civil(count: number): readonly [number, number, number] {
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
    return days(wall.year, wall.month, wall.day) * DAY + wall.hour * 3600 + wall.minute * 60;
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
    };
}

/** The same day as `wall` at `minute` minutes past midnight. */
export function at(wall: Wall, minute: number): Wall {
    return { ...wall, hour: Math.floor(minute / 60), minute: minute % 60 };
}
