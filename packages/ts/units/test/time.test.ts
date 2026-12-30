// What the vectors of lengths of time and rates do not ask: the API around the answers, and that
// the bounds, the units and each kind's words are the Rust crate's.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    MOST_DECIMAL_BYTES,
    MOST_MILLISECONDS,
    MOST_TEXT_BYTES,
    Rate,
    TIME_KINDS,
    TIME_UNITS,
    TimeError,
    meantSays,
    millisecondsOf,
    readDecimalDuration,
    readDuration,
    readTimeUnit,
    timeSays,
    writeDuration,
} from '../src/index.ts';

test("the bound, the units and each kind's words are the Rust crate's", () => {
    expect(tables('units')['TIME']).toEqual({
        KINDS: TIME_KINDS.map((kind) => [kind, timeSays(kind)]),
        MOST_DECIMAL_BYTES,
        MOST_MILLISECONDS,
        UNITS: TIME_UNITS.map((unit) => [unit, millisecondsOf(unit)]),
    });
});

test('a length is written in its largest whole unit and read back', () => {
    for (const text of ['250ms', '45s', '30m', '12h', '90d', '2w', '1500ms', '61s', '0s']) {
        expect(writeDuration(readDuration(text))).toBe(text);
    }
    expect(writeDuration(60_000.9)).toBe('1m');
    expect(writeDuration(0.5)).toBe('0s');
    expect(writeDuration(MOST_MILLISECONDS)).toBe('9007199254740991ms');
});

test('a length this cannot write is refused', () => {
    for (const asked of [-1, Number.NaN, Number.POSITIVE_INFINITY, MOST_MILLISECONDS + 1]) {
        expect(() => writeDuration(asked)).toThrow(RangeError);
    }
    expect(() => writeDuration(-1)).toThrow('-1 is no length this writes');
});

test('a text that is no length says why, and names the symbol a slip meant', () => {
    const refused = (text: string): TimeError => {
        try {
            readDuration(text);
        } catch (error) {
            if (error instanceof TimeError) {
                return error;
            }
            throw error;
        }
        throw new Error(`${text} was read`);
    };
    const hh = refused('5hh');
    expect([hh.kind, hh.meant, hh.message]).toEqual([
        'unit',
        'h',
        `the unit is none of ms, s, m, h, d and w${meantSays('h')}`,
    ]);
    expect(hh.name).toBe('TimeError');
    expect(refused('5min').meant).toBeUndefined();
    expect(refused('30M').kind).toBe('ambiguous');
    // The Kelvin sign is no ASCII letter, so it is the number's fault, as it is the crate's.
    expect(refused('30\u212a').kind).toBe('number');
    expect(refused('0'.repeat(MOST_TEXT_BYTES) + 's').kind).toBe('too_long');
    expect(refused(' ').message).toBe('the text holds no length of time or rate');
});

test('a unit is read by its symbol alone', () => {
    for (const unit of TIME_UNITS) {
        expect(readTimeUnit(unit)).toBe(unit);
    }
    expect(() => readTimeUnit('')).toThrow(new TimeError('unit'));
    expect(() => readTimeUnit('W')).toThrow(new TimeError('ambiguous'));
});

test('a rate is read, written as it was read, and compared by what it allows', () => {
    const rate = Rate.read(' 007 / h ');
    expect([rate.count, rate.per, rate.toString()]).toEqual([7, 'h', '7/h']);
    const perMinute = Rate.read('120/m');
    expect(Rate.read('3/s').exceeds(perMinute)).toBe(true);
    expect(Rate.read('2/s').exceeds(perMinute)).toBe(false);
    expect(perMinute.exceeds(Rate.read('7199/h'))).toBe(true);
    expect(Rate.read('4294967295/ms').exceeds(Rate.read('4294967295/w'))).toBe(true);
    expect(() => Rate.read('0/m')).toThrow(new TimeError('zero'));
    expect(() => Rate.read('120')).toThrow(new TimeError('rate'));
});

test('a number of a unit is read in decimal exactly as it is written, to the nanosecond', () => {
    expect(readDecimalDuration('1.5', 's')).toBe(1_500_000_000n);
    expect(readDecimalDuration('0.1', 's')).toBe(100_000_000n);
    expect(readDecimalDuration('2500.5', 'ms')).toBe(2_500_500_000n);
    expect(readDecimalDuration('1.5', 'm')).toBe(90_000_000_000n);
    expect(readDecimalDuration('9.99', 'd')).toBe(863_136_000_000_000n);
    expect(readDecimalDuration('0.00000000002', 'm')).toBe(2n);
    expect(readDecimalDuration('1e-10', 's')).toBe(1n);
    expect(readDecimalDuration('-0.0e5', 'w')).toBe(0n);
    for (const unread of [
        '',
        '-',
        '+1',
        '.5',
        '5.',
        '1e',
        '1e+',
        ' 1',
        '1 ',
        '0x10',
        'inf',
        '-1',
    ]) {
        expect(readDecimalDuration(unread, 's')).toBeUndefined();
    }
    expect(readDecimalDuration(`${String(2n ** 64n - 1n)}.999999999`, 's')).toBe(
        2n ** 64n * 1_000_000_000n - 1n,
    );
    expect(readDecimalDuration(String(2n ** 64n), 's')).toBeUndefined();
    // The first digit 28 places up is within the longest, and one place further up is past it.
    expect(readDecimalDuration('0015000000000000000000000', 'ms')).toBe(15n * 10n ** 27n);
    expect(readDecimalDuration('150000000000000000000000', 'ms')).toBeUndefined();
    expect(readDecimalDuration('1.5e22', 'ms')).toBe(15n * 10n ** 27n);
    // An exponent is read whole, zeros before its digits and all.
    expect(readDecimalDuration('1e010', 'ms')).toBe(10n ** 16n);
    expect(readDecimalDuration('15e-001', 'w')).toBe(907_200_000_000_000n);
    expect(readDecimalDuration('1e99999999999999999999999999999999999999999', 's')).toBeUndefined();
});

test('a text of the most bytes is read, and a longer one is not', () => {
    const most = `${'0'.repeat(MOST_DECIMAL_BYTES - 1)}1`;
    expect(readDecimalDuration(most, 'ms')).toBe(1_000_000n);
    expect(readDecimalDuration(`0${most}`, 'ms')).toBeUndefined();
    // Millions of digits are refused before anything is read of them, though they count a
    // nanosecond and are read as one within the bound.
    expect(readDecimalDuration(`0.${'0'.repeat(4_000_000)}1`, 'w')).toBeUndefined();
});

test('a number is bounded by where its first digit stands, and carried from far below', () => {
    const digits = 60;
    const many = '0'.repeat(digits);
    expect(readDecimalDuration(`1${many}`, 's')).toBeUndefined();
    expect(readDecimalDuration(`0.${many}1`, 'w')).toBe(1n);
    expect(readDecimalDuration(`1.${many}1`, 's')).toBe(1_000_000_001n);
    expect(readDecimalDuration(`1${many}e-${String(digits)}`, 's')).toBe(1_000_000_000n);
    expect(readDecimalDuration(`0.${many}1e${String(digits + 1)}`, 'ms')).toBe(1_000_000n);
    expect(readDecimalDuration(`1e-${'9'.repeat(40)}`, 's')).toBe(1n);
    expect(readDecimalDuration(`1e+${'0'.repeat(50)}3`, 's')).toBe(1_000_000_000_000n);
    expect(readDecimalDuration(`1e-${'0'.repeat(50)}3`, 'ms')).toBe(1_000n);
    // A carry from the digits far below a nanosecond reaches the whole ones: a sixtieth of a
    // nanosecond of a minute, written a little long, is one nanosecond and a part of the next.
    const sixtieth = `0.00000000001${'6'.repeat(60)}`;
    expect(readDecimalDuration(`${sixtieth}7`, 'm')).toBe(2n);
    expect(readDecimalDuration(`${sixtieth}6`, 'm')).toBe(1n);
});
