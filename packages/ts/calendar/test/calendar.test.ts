import { expect, test } from 'vitest';

import { FIRST, LAST, YEARS } from '../src/calendar.ts';
import { civil, days, daysIn, ERA, leap, weekday } from '../src/index.ts';

/** The milliseconds of a day. */
const DAY = 86_400_000;

/** The count of a date the test knows the calendar has. */
function count(year: number, month: number, day: number): number {
    const counted = days(year, month, day);
    if (counted === undefined) {
        throw new TypeError(`${String(year)}-${String(month)}-${String(day)} is no date`);
    }
    return counted;
}

test('the calendar counts days both ways across every century', () => {
    for (const [year, month, day, count] of [
        [1970, 1, 1, 0],
        [1969, 12, 31, -1],
        [2000, 2, 29, 11_016],
        [2000, 3, 1, 11_017],
        [0, 3, 1, -719_468],
        [0, 2, 29, -719_469],
        [-1, 12, 31, -719_529],
        [-400, 3, 1, -865_565],
        [-9999, 1, 1, -4_371_587],
        [9999, 12, 31, 2_932_896],
    ] as const) {
        expect(days(year, month, day)).toBe(count);
        expect(civil(count)).toEqual([year, month, day]);
    }
});

test('every day from the year -400 to 400 and from 1800 to 2200 is the date and the weekday the platform says', () => {
    const wrong: number[] = [];
    for (const [from, until] of [
        [count(-400, 1, 1), count(401, 1, 1)],
        [count(1800, 1, 1), count(2201, 1, 1)],
    ] as const) {
        for (let count = from; count < until; count += 1) {
            const date = new Date(count * DAY);
            const [year, month, day] = civil(count);
            if (
                year !== date.getUTCFullYear() ||
                month !== date.getUTCMonth() + 1 ||
                day !== date.getUTCDate() ||
                days(year, month, day) !== count ||
                weekday(count) !== (date.getUTCDay() + 6) % 7
            ) {
                wrong.push(count);
            }
        }
    }
    expect(wrong).toEqual([]);
});

test("a month's days are the Gregorian calendar's, run back past the year it was taken up in", () => {
    expect([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12].map((month) => daysIn(2023, month))).toEqual([
        31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31,
    ]);
    for (const [year, february] of [
        [2024, 29],
        [2000, 29],
        [1900, 28],
        [2100, 28],
        [0, 29],
        [-4, 29],
        [-1, 28],
        [-100, 28],
        [-400, 29],
        [1, 28],
    ] as const) {
        expect(daysIn(year, 2), String(year)).toBe(february);
        expect(leap(year), String(year)).toBe(february === 29);
    }
    expect([leap(2000), leap(2100), leap(2028), leap(2026)]).toEqual([true, false, true, false]);
    for (const month of [0, 13, -1, 1.5, Number.NaN]) {
        expect(daysIn(2024, month), String(month)).toBe(0);
    }
});

test('a weekday is Monday as 0, a week each side of 1970, and never a negative zero', () => {
    expect([0, 1, 2, 3, 4, 5, 6, 7].map(weekday)).toEqual([3, 4, 5, 6, 0, 1, 2, 3]);
    expect([-1, -2, -3, -4, -7, -10].map(weekday)).toEqual([2, 1, 0, 6, 3, 0]);
    expect(Object.is(weekday(-10), 0)).toBe(true);
    expect(weekday(count(2026, 12, 21))).toBe(0);
});

test('every date and weekday repeats after an era', () => {
    for (const [year, month, day] of [
        [1970, 1, 1],
        [2000, 2, 29],
        [-1, 12, 31],
        [2024, 7, 15],
    ] as const) {
        const counted = count(year, month, day);
        expect(days(year + 400, month, day)).toBe(counted + ERA);
        expect(civil(counted + ERA)).toEqual([year + 400, month, day]);
        expect(weekday(counted + ERA)).toBe(weekday(counted));
    }
});

test('a month or a day the year does not have is no date, and the last day of a month is one', () => {
    for (const [year, month, day] of [
        [2024, 0, 1],
        [2024, 13, 1],
        [2024, -1, 1],
        [2024, 2, 30],
        [2024, 2, 31],
        [2023, 2, 29],
        [1900, 2, 29],
        [2024, 4, 31],
        [2024, 1, 0],
        [2024, 1, -1],
        [2024, 1, 32],
        [2024, 1.5, 1],
        [2024, Number.NaN, 1],
        [2024, 1, 1.5],
        [2024, 1, Number.NaN],
    ] as const) {
        expect(days(year, month, day), `${String(year)}-${String(month)}-${String(day)}`).toBe(
            undefined,
        );
    }
    for (const [year, month, last] of [
        [2024, 2, 29],
        [2000, 2, 29],
        [2023, 2, 28],
        [2024, 12, 31],
        [2024, 4, 30],
    ] as const) {
        expect(civil(count(year, month, last))).toEqual([year, month, last]);
        expect(days(year, month, last + 1)).toBe(undefined);
    }
    expect(days(2024, 1, 1)).toBe(19_723);
    expect(() => count(2024, 2, 30)).toThrow('2024-2-30 is no date');
});

test('the years counted are those within 24 trillion of the year 0, and the rest are refused', () => {
    expect(YEARS).toBe(24_000_000_000_000);
    expect(days(YEARS, 12, 31)).toBe(LAST);
    expect(days(-YEARS, 1, 1)).toBe(FIRST);
    expect(civil(LAST)).toEqual([YEARS, 12, 31]);
    expect(civil(FIRST)).toEqual([-YEARS, 1, 1]);
    expect(Number.isSafeInteger(LAST + 719_468 + ERA)).toBe(true);
    expect(Number.isSafeInteger(FIRST - ERA)).toBe(true);
    for (const year of [YEARS + 1, -YEARS - 1, 2000.5, Number.NaN, Infinity]) {
        expect(() => days(year, 1, 1), String(year)).toThrow(
            `${String(year)} is no year within 24000000000000 years of the year 0`,
        );
        expect(() => days(year, 1, 1)).toThrow(RangeError);
    }
    for (const count of [LAST + 1, FIRST - 1, 0.5, Number.NaN, -Infinity]) {
        expect(() => civil(count), String(count)).toThrow(
            `${String(count)} is no count of a day within 24000000000000 years of the year 0`,
        );
        expect(() => civil(count)).toThrow(RangeError);
    }
    // The edges of the years a double counts are each a day after the one before.
    expect(civil(LAST - 1)).toEqual([YEARS, 12, 30]);
    expect(civil(FIRST + 1)).toEqual([-YEARS, 1, 2]);
});
