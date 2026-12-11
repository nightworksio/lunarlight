import { expect, test } from 'vitest';

import {
    civil,
    days,
    EARLIEST_TIMESTAMP,
    EARLIEST_TIMESTAMP_MILLIS,
    HOST_RANDOM,
    LATEST_TIMESTAMP,
    LATEST_TIMESTAMP_MILLIS,
    secondsOf,
} from '../src/index.ts';

/** The seconds of a day. */
const DAY = 86_400;

test('the bounds are the second the Rust crate holds first and last', () => {
    expect(EARLIEST_TIMESTAMP).toBe(days(-9999, 1, 2) * DAY + 3600 + 59 * 60 + 59);
    expect(civil(Math.floor(EARLIEST_TIMESTAMP / DAY))).toEqual([-9999, 1, 2]);
    expect(LATEST_TIMESTAMP).toBe(days(9999, 12, 30) * DAY + 22 * 3600);
});

test('the millisecond bounds span the first second and the whole of the last', () => {
    expect(EARLIEST_TIMESTAMP_MILLIS).toBe(EARLIEST_TIMESTAMP * 1000);
    expect(LATEST_TIMESTAMP_MILLIS).toBe(LATEST_TIMESTAMP * 1000 + 999);
});

test("the host's random source fills the bytes it is given", () => {
    const bytes = new Uint8Array(32);
    HOST_RANDOM(bytes);
    expect(bytes.some((byte) => byte !== 0)).toBe(true);
});

test('a date is its whole seconds from 1970, where a timestamp holds it', () => {
    expect(secondsOf(new Date(1_800_000_000_999))).toBe(1_800_000_000);
    expect(secondsOf(new Date(-1500))).toBe(-1);
    expect(secondsOf(new Date(0))).toBe(0);
    expect(secondsOf(new Date(EARLIEST_TIMESTAMP_MILLIS))).toBe(EARLIEST_TIMESTAMP);
    expect(secondsOf(new Date(LATEST_TIMESTAMP_MILLIS))).toBe(LATEST_TIMESTAMP);
    expect(secondsOf(new Date(EARLIEST_TIMESTAMP_MILLIS - 1))).toBeUndefined();
    expect(secondsOf(new Date(LATEST_TIMESTAMP_MILLIS + 1))).toBeUndefined();
    expect(secondsOf(new Date(Number.NaN))).toBeUndefined();
});
