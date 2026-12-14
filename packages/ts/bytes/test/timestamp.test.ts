import { expect, test } from 'vitest';

import {
    EARLIEST_TIMESTAMP,
    EARLIEST_TIMESTAMP_MILLIS,
    HOST_RANDOM,
    draw,
    LATEST_TIMESTAMP,
    LATEST_TIMESTAMP_MILLIS,
    secondsOf,
} from '../src/index.ts';

test('the bounds are the second the Rust crate holds first and last', () => {
    expect(new Date(EARLIEST_TIMESTAMP * 1000).toISOString()).toBe('-009999-01-02T01:59:59.000Z');
    expect(new Date(LATEST_TIMESTAMP * 1000).toISOString()).toBe('9999-12-30T22:00:00.000Z');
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

test('a draw is two bytes big-endian, or none where the source has none', () => {
    expect(
        draw((bytes) => {
            bytes.set([0x12, 0x34]);
        }),
    ).toBe(0x1234);
    expect(
        draw(() => {
            throw new Error('no bytes');
        }),
    ).toBeUndefined();
    const drawn = draw();
    expect(drawn).toBeGreaterThanOrEqual(0);
    expect(drawn).toBeLessThanOrEqual(0xffff);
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
