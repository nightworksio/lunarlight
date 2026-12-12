// An instant to the nanosecond, as the Rust crate's `jiff` cuts one to its whole seconds and writes
// one on a clock.
import { expect, test } from 'vitest';

import { dateAt, epochNanos, nanosAt, secondBefore, wholeSecondOf } from '../src/instant.ts';

test('whole seconds are cut toward 1970, as jiff cuts them', () => {
    expect(wholeSecondOf(1_500_000_000n)).toBe(1);
    expect(wholeSecondOf(-1_500_000_000n)).toBe(-1);
    expect(wholeSecondOf(-999_999_999n)).toBe(0);
    expect(nanosAt(-2)).toBe(-2_000_000_000n);
    expect(epochNanos(new Date(-1))).toBe(-1_000_000n);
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
