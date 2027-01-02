import { expect, test } from 'vitest';

import { iso8601Parts, writeIso8601 } from '../src/index.ts';

/** Each part of `text` as its number, its letter and whether it is timed. */
function read(text: string): [string, string, boolean][] | undefined {
    return iso8601Parts(text)?.map((part) => [
        part.fraction === undefined ? part.whole : `${part.whole}.${part.fraction}`,
        part.letter,
        part.timed,
    ]);
}

test('each part is its number, its letter and its side of the T', () => {
    expect(read('P1Y2M3W4DT5H6M7S')).toEqual([
        ['1', 'Y', false],
        ['2', 'M', false],
        ['3', 'W', false],
        ['4', 'D', false],
        ['5', 'H', true],
        ['6', 'M', true],
        ['7', 'S', true],
    ]);
    expect(read('pt1h')).toEqual([['1', 'H', true]]);
    expect(read('P007D')).toEqual([['007', 'D', false]]);
    expect(read('PT1.5H')).toEqual([['1.5', 'H', true]]);
    expect(read('P2,25D')).toEqual([['2.25', 'D', false]]);
    // Which letters, how often and in which order is the reader's.
    expect(read('P1D1D1XT1Q')).toEqual([
        ['1', 'D', false],
        ['1', 'D', false],
        ['1', 'X', false],
        ['1', 'Q', true],
    ]);
});

test('what is not written as a duration has no parts', () => {
    for (const text of [
        '',
        'P',
        'PT',
        'p',
        'pt',
        'T1H',
        '1D',
        'P1',
        'PT1',
        'P1DT',
        'PD',
        'PT.5S',
        'PT1.S',
        'PT1.5.5S',
        'P1..5D',
        'P-1D',
        '+P1D',
        '-P1D',
        ' P1D',
        'P1D ',
        'P 1D',
        'P1 D',
        'P1éD',
        'P1DTT1H',
        'P１D',
    ]) {
        expect(read(text), text).toBeUndefined();
    }
});

test('a length is written in hours, minutes and seconds', () => {
    for (const [nanoseconds, written] of [
        [0n, 'PT0S'],
        [45_000_000_000n, 'PT45S'],
        [60_000_000_000n, 'PT1M'],
        [3_600_000_000_000n, 'PT1H'],
        [3_723_000_000_000n, 'PT1H2M3S'],
        [5_400_000_000_000n, 'PT1H30M'],
        [129_600_000_000_000n, 'PT36H'],
        [3_601_000_000_000n, 'PT1H1S'],
        [250_000_000n, 'PT0.25S'],
        [1n, 'PT0.000000001S'],
        [61_500_000_000n, 'PT1M1.5S'],
        [3_600_000_000_001n, 'PT1H0.000000001S'],
    ] as const) {
        expect(writeIso8601(nanoseconds)).toBe(written);
        expect(iso8601Parts(written)?.every((part) => part.timed)).toBe(true);
    }
    expect(() => writeIso8601(-1n)).toThrow(new RangeError('-1 nanoseconds is no length of time'));
});
