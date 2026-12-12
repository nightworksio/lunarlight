import { describe, expect, test } from 'vitest';

import { parse, type TimeUnit } from '../src/index.ts';

/** The nanoseconds the document `number` counts in `unit`. */
function nanos(number: string, unit: TimeUnit): bigint | undefined {
    return parse(number).root().nanoseconds(unit);
}

describe('a number of time', () => {
    test('counts its unit when it is whole', () => {
        expect(nanos('3', 's')).toBe(3_000_000_000n);
        expect(nanos('2500', 'ms')).toBe(2_500_000_000n);
        expect(nanos('10', 's')).toBe(10_000_000_000n);
        expect(nanos('2', 'w')).toBe(1_209_600_000_000_000n);
    });

    test('is read exactly with a fraction and an exponent', () => {
        expect(nanos('1.5', 's')).toBe(1_500_000_000n);
        expect(nanos('0.250', 's')).toBe(250_000_000n);
        expect(nanos('2500.5', 'ms')).toBe(2_500_500_000n);
        expect(nanos('1e3', 'ms')).toBe(1_000_000_000n);
        expect(nanos('1E+3', 'ms')).toBe(1_000_000_000n);
        expect(nanos('25e-1', 'ms')).toBe(2_500_000n);
        expect(nanos('1.5e2', 's')).toBe(150_000_000_000n);
        expect(nanos('1.5', 'm')).toBe(90_000_000_000n);
        expect(nanos('25e-2', 'h')).toBe(900_000_000_000n);
        expect(nanos('0.000000001', 's')).toBe(1n);
        expect(nanos('100e-2', 's')).toBe(1_000_000_000n);
        // A double gives 0.1 as a little more than it is, and the text does not.
        expect(nanos('0.1', 's')).toBe(100_000_000n);
    });

    test('takes a part of a nanosecond as a whole one', () => {
        expect(nanos('1.0000001', 'ms')).toBe(1_000_001n);
        expect(nanos('0.0000000015', 's')).toBe(2n);
        expect(nanos('1e-10', 's')).toBe(1n);
        expect(nanos('1e-99999999999999999999999999999999999999999', 's')).toBe(1n);
        expect(nanos('1.5000000000', 's')).toBe(1_500_000_000n);
    });

    test('is no time where it is zero, however it is written', () => {
        for (const zero of ['0', '-0', '0.000', '-0.0e5', '0e-9999999999999999999999999']) {
            expect(nanos(zero, 's')).toBe(0n);
        }
    });

    test('is none where it is less than nothing', () => {
        for (const negative of ['-1', '-0.5', '-1e-30', '-2500']) {
            expect(nanos(negative, 'ms')).toBeUndefined();
        }
    });

    test('is read up to the longest the Rust crate holds, and no longer', () => {
        const most = (1n << 64n) - 1n;
        expect(nanos(`${most}.999999999`, 's')).toBe((most + 1n) * 1_000_000_000n - 1n);
        expect(nanos(`${most}.9999999991`, 's')).toBeUndefined();
        expect(nanos(`${most + 1n}`, 's')).toBeUndefined();
        // A first digit and twenty-eight places, as the longest has, are weighed, and one more is past it.
        expect(nanos('1e19', 's')).toBe(10n ** 28n);
        expect(nanos('1e20', 's')).toBeUndefined();
        for (const long of [
            '1e400',
            '1e30',
            '1e99999999999999999999999999999999999999999',
            '340282366920938463463374607431768211456',
            '99999999999999999999999999999999999999.5e-6',
        ]) {
            expect(nanos(long, 'ms')).toBeUndefined();
        }
    });

    test('is none where the value is no number', () => {
        const document = parse('{"n": 2.5, "s": "3", "b": true, "z": null, "a": [1], "o": {}}');
        const [n, ...others] = document.root().children;
        expect(n?.nanoseconds('s')).toBe(2_500_000_000n);
        for (const other of others) {
            expect(other.nanoseconds('s')).toBeUndefined();
        }
    });
});
