import { expect, test } from 'vitest';

import { civil, days } from '../src/index.ts';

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

test('every day from the year -400 to 400 and from 1800 to 2200 is the date the platform says', () => {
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
                days(year, month, day) !== count
            ) {
                wrong.push(count);
            }
        }
    }
    expect(wrong).toEqual([]);
});
