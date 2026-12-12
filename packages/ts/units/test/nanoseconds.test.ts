// A length of nanoseconds in the units a caller writes it in, as the Rust `Duration`'s methods give
// them and Rust writes them.
import { expect, test } from 'vitest';

import { floatSeconds, wholeMilliseconds, wholeSeconds, writeSeconds } from '../src/index.ts';

/** The longest length a Rust `Duration` holds, in nanoseconds. */
const LONGEST = (1n << 64n) * 1_000_000_000n - 1n;

test('a length is counted in whole milliseconds and seconds, a part of one left out', () => {
    expect(wholeMilliseconds(0n)).toBe(0);
    expect(wholeMilliseconds(1_999_999n)).toBe(1);
    expect(wholeMilliseconds(2_500_000_000n)).toBe(2500);
    expect(wholeSeconds(999_999_999n)).toBe(0n);
    expect(wholeSeconds(2_500_000_000n)).toBe(2n);
    // Whole seconds are exact, where a number would round them.
    expect(wholeSeconds(LONGEST)).toBe((1n << 64n) - 1n);
});

test("a length in seconds is made as Rust's as_secs_f64 makes it", () => {
    expect(floatSeconds(0n)).toBe(0);
    expect(floatSeconds(1_500_000_000n)).toBe(1.5);
    expect(floatSeconds(100n)).toBe(1e-7);
    // The whole seconds and the nanoseconds are each made a number before they are added.
    expect(floatSeconds(9_007_199_254_740_993_000_000_001n)).toBe(9_007_199_254_740_992);
    expect(floatSeconds(LONGEST)).toBe(18_446_744_073_709_552_000);
});

test('a length in seconds is written as Rust writes a float, never with an exponent', () => {
    for (const [nanos, written] of [
        [0n, '0'],
        [1n, '0.000000001'],
        [100n, '0.0000001'],
        [150n, '0.00000015'],
        [1_000n, '0.000001'],
        [1_500_000_000n, '1.5'],
        [60_000_000_000n, '60'],
        [LONGEST, '18446744073709552000'],
        // Past what a `Duration` holds, JavaScript writes an exponent upward too.
        [10n ** 30n, '1000000000000000000000'],
        [25n * 10n ** 29n, '2500000000000000000000'],
    ] as const) {
        expect(writeSeconds(nanos)).toBe(written);
    }
});
