import { expect, test } from 'vitest';

import { civil, days, daysIn, ERA, leap, weekday } from '../src/index.ts';

/** The milliseconds of a day. */
const DAY = 86_400_000;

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
        [days(-400, 1, 1), days(401, 1, 1)],
        [days(1800, 1, 1), days(2201, 1, 1)],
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
    expect(weekday(days(2026, 12, 21))).toBe(0);
});

test('every date and weekday repeats after an era', () => {
    for (const [year, month, day] of [
        [1970, 1, 1],
        [2000, 2, 29],
        [-1, 12, 31],
        [2024, 7, 15],
    ] as const) {
        const count = days(year, month, day);
        expect(days(year + 400, month, day)).toBe(count + ERA);
        expect(civil(count + ERA)).toEqual([year + 400, month, day]);
        expect(weekday(count + ERA)).toBe(weekday(count));
    }
});
