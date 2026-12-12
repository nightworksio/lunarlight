// An instant to the nanosecond, as the Rust crates' `jiff` cuts one to its whole seconds and writes
// one on a clock.
import { expect, test } from 'vitest';

import {
    asSecond,
    dateAt,
    epochNanos,
    LATEST_INSTANT,
    LATEST_TIMESTAMP,
    nanosAt,
    nanosPast,
    secondBefore,
    secondIn,
    secondInDate,
} from '../src/index.ts';

test('an instant is made from a date or a whole second', () => {
    expect(nanosAt(-2)).toBe(-2_000_000_000n);
    expect(nanosAt(0)).toBe(0n);
    expect(epochNanos(new Date(-1))).toBe(-1_000_000n);
    expect(epochNanos(new Date(1_500))).toBe(1_500_000_000n);
    expect(() => epochNanos(new Date(Number.NaN))).toThrow(RangeError);
});

test('the last instant is the last nanosecond of the last second', () => {
    expect(LATEST_INSTANT).toBe(nanosAt(LATEST_TIMESTAMP + 1) - 1n);
    expect([secondIn(LATEST_INSTANT), nanosPast(LATEST_INSTANT)]).toEqual([
        LATEST_TIMESTAMP,
        999_999_999,
    ]);
});

test('whole seconds are cut toward 1970, as jiff cuts them', () => {
    expect(asSecond(1_500_000_000n)).toBe(1);
    expect(asSecond(-1_500_000_000n)).toBe(-1);
    expect(asSecond(-999_999_999n)).toBe(0);
});

test('the second an instant is in is rounded down, and the nanoseconds past it are never negative', () => {
    for (const [at, second, past] of [
        [0n, 0, 0],
        [1_500_000_000n, 1, 500_000_000],
        [-1n, -1, 999_999_999],
        [-500_000_000n, -1, 500_000_000],
        [-1_000_000_000n, -1, 0],
        [-1_000_000_001n, -2, 999_999_999],
    ] as const) {
        expect([secondIn(at), nanosPast(at)], String(at)).toEqual([second, past]);
    }
});

test('the second a date is in is rounded down, and a date that holds no time is in none', () => {
    for (const [millis, second] of [
        [0, 0],
        [999, 0],
        [1_000, 1],
        [-1, -1],
        [-500, -1],
        [-1_000, -1],
        [-1_001, -2],
        [1_800_000_000_999, 1_800_000_000],
        [8.64e15, 8.64e12],
        [-8.64e15, -8.64e12],
    ] as const) {
        expect(secondInDate(new Date(millis)), String(millis)).toBe(second);
    }
    expect(secondInDate(new Date(Number.NaN))).toBeNaN();
});

test('the last whole second before an instant is before it, a part of one or none past it', () => {
    expect(secondBefore(2_000_000_000n)).toBe(1);
    expect(secondBefore(2_000_000_001n)).toBe(2);
    expect(secondBefore(0n)).toBe(-1);
    expect(secondBefore(-1n)).toBe(-1);
    expect(secondBefore(-1_000_000_000n)).toBe(-2);
    expect(secondBefore(-1_000_000_001n)).toBe(-2);
});

test('a date at an instant drops its part of a millisecond toward the past', () => {
    expect(dateAt(1_999_999n).getTime()).toBe(1);
    expect(dateAt(-1n).getTime()).toBe(-1);
    expect(dateAt(-1_000_000n).getTime()).toBe(-1);
    expect(dateAt(-1_000_001n).getTime()).toBe(-2);
});
