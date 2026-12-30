import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { rounded } from '../src/write.ts';
import {
    type Bare,
    KINDS,
    MOST_BYTES,
    MOST_FRACTION_DIGITS,
    MOST_PLACES,
    MOST_TEXT_BYTES,
    Places,
    type Kind,
    STEP,
    UNITS,
    UNITS_OF,
    UnitsError,
    Written,
    meantSays,
    says,
    bytesOf,
    read,
    write,
} from '../src/index.ts';

const KIB = 1n << 10n;
const MIB = 1n << 20n;
const GIB = 1n << 30n;

test("the bounds, the units and each kind's words are the Rust crate's", () => {
    // TIME is the lengths of time's, which `time.test.ts` holds to the crate.
    const { KINDS: kinds, UNITS: units, MEANT: meant, TIME: time, ...bounds } = tables('units');
    expect(time).toBeTypeOf('object');
    expect(meant).toBe(meantSays('{meant}'));
    expect(bounds).toEqual({
        MOST_BYTES: MOST_BYTES.toString(),
        MOST_FRACTION_DIGITS,
        MOST_PLACES,
        MOST_TEXT_BYTES,
        PLACES: Places.ONE.get(),
    });
    expect(units).toEqual(UNITS.map((unit) => [unit, bytesOf(unit).toString()]));
    expect(kinds).toEqual(KINDS.map((kind) => [kind, says(kind)]));
    expect(new UnitsError('ambiguous').message).toBe(says('ambiguous'));
});

test('each unit is its step times the one before', () => {
    for (const system of ['decimal', 'binary'] as const) {
        const units = UNITS_OF[system];
        expect(units[0]).toBe('B');
        for (const [at, unit] of units.entries()) {
            expect(bytesOf(unit)).toBe(STEP[system] ** BigInt(at));
        }
    }
    expect(bytesOf('EB')).toBe(10n ** 18n);
    expect(bytesOf('EiB')).toBe(2n ** 60n);
});

test('a size is written in the largest unit it fills, rounded, a half up', () => {
    const cases: [bigint | number, 'decimal' | 'binary', string][] = [
        [0, 'binary', '0 B'],
        [512, 'binary', '512 B'],
        [1536, 'binary', '1.5 KiB'],
        [3n * MIB, 'binary', '3.0 MiB'],
        [10n * GIB + 512n * MIB, 'binary', '10.5 GiB'],
        [1_500_000_000, 'decimal', '1.5 GB'],
        [1_500_000_000, 'binary', '1.4 GiB'],
        [1000, 'decimal', '1.0 kB'],
        [1023, 'binary', '1023 B'],
        [2n * GIB - 1n, 'binary', '2.0 GiB'],
        [1_050_000, 'decimal', '1.1 MB'],
        [1_049_999, 'decimal', '1.0 MB'],
        [999_950, 'decimal', '1.0 MB'],
        [999_949, 'decimal', '999.9 kB'],
        [MIB - 51n, 'binary', '1.0 MiB'],
        [MIB - 52n, 'binary', '1023.9 KiB'],
        [1000n * KIB, 'binary', '1000.0 KiB'],
        [2n ** 64n - 1n, 'decimal', '18.4 EB'],
        [2n ** 64n - 1n, 'binary', '16.0 EiB'],
    ];
    for (const [bytes, system, written] of cases) {
        expect(write(bytes, system)).toBe(written);
    }
});

test('places are as many as asked for, and kept when zero', () => {
    const three = Places.of(3);
    const none = Places.of(0);
    expect(write(1_500_000_000, 'decimal', three)).toBe('1.500 GB');
    expect(write(1_050_000_000, 'decimal', three)).toBe('1.050 GB');
    expect(write(1_234_567, 'binary', three)).toBe('1.177 MiB');
    expect(write(1_500_000_000, 'decimal', none)).toBe('2 GB');
    expect(write(999_500, 'decimal', none)).toBe('1 MB');
    expect(write(512, 'decimal', three)).toBe('512 B');
    for (const wrong of [4, -1, 1.5, Number.NaN]) {
        expect(Places.of(wrong)).toBeUndefined();
    }
});

test('the parts are the number and the unit', () => {
    const written = Written.of(1_050_000_000n, 'decimal', Places.of(3));
    expect([written.whole(), written.fraction(), written.places(), written.unit()]).toEqual([
        1n,
        50n,
        3,
        'GB',
    ]);
    const bytes = Written.of(512, 'binary');
    expect([bytes.whole(), bytes.fraction(), bytes.places(), bytes.unit()]).toEqual([
        512n,
        0n,
        0,
        'B',
    ]);
});

test('a count that is none of 64 bits is refused', () => {
    for (const wrong of [-1, -1n, 1.5, Number.MAX_SAFE_INTEGER + 1, 2n ** 64n, Number.NaN]) {
        expect(() => write(wrong, 'decimal')).toThrow(RangeError);
    }
    expect(write(Number.MAX_SAFE_INTEGER, 'decimal')).toBe('9.0 PB');
    expect(() => write(-1, 'decimal')).toThrow('a size is a count of bytes of 64 bits, not -1');
    expect(() => write(1.5, 'binary')).toThrow('a size is a count of bytes of 64 bits, not 1.5');
});

test('rounding is exact in whole numbers', () => {
    expect([rounded(5n, 10n), rounded(4n, 10n), rounded(15n, 10n)]).toEqual([1n, 0n, 2n]);
});

test('a size is a number and a unit by its symbol, to the nearest byte', () => {
    const cases: [string, bigint][] = [
        ['1.5 KiB', 1536n],
        ['512', 512n],
        ['512 B', 512n],
        ['1.5GB', 1_500_000_000n],
        [' \t10 kB \n', 10_000n],
        ['007 kB', 7000n],
        ['0.1 KiB', 102n],
        ['0.00048828125 KiB', 1n],
        ['0.000488281 KiB', 0n],
        ['1.000000000000000001 EB', 10n ** 18n + 1n],
        ['2.000000000000000000000000000000 GiB', 2n * GIB],
        ['1.0 B', 1n],
        ['9223372036854775807', MOST_BYTES],
        ['7.999999999999999999 EiB', MOST_BYTES],
        ['9.223372036854775807 EB', MOST_BYTES],
    ];
    for (const [text, bytes] of cases) {
        expect(read(text), text).toBe(bytes);
    }
});

test('a text that is no size is refused, saying why', () => {
    const cases: [string, Bare, Kind][] = [
        [`${' '.repeat(61)}1 kB`, 'refused', 'too_long'],
        [`${'é'.repeat(31)}1 kB`, 'refused', 'too_long'],
        [`${'é'.repeat(30)}1 kB`, 'refused', 'number'],
        ['', 'refused', 'empty'],
        [' \t\n\f\r', 'refused', 'empty'],
        ['\v', 'refused', 'number'],
        ['-1 MB', 'refused', 'number'],
        ['1,5 MB', 'refused', 'number'],
        ['1.5.2 MB', 'refused', 'number'],
        ['.5 MB', 'refused', 'number'],
        ['5. MB', 'refused', 'number'],
        ['１ kB', 'refused', 'number'],
        ['GB', 'refused', 'number'],
        ['1\ud800 kB', 'refused', 'number'],
        ['1.1111111111111111111 kB', 'refused', 'places'],
        ['1.5', 'refused', 'partial_byte'],
        ['1 KB', 'refused', 'ambiguous'],
        ['1 Mb', 'refused', 'ambiguous'],
        ['1 kib', 'refused', 'ambiguous'],
        ['1 b', 'refused', 'ambiguous'],
        ['1 K', 'refused', 'ambiguous'],
        ['1 KB', 'binary', 'ambiguous'],
        ['1e3 B', 'refused', 'unit'],
        ['1 bytes', 'refused', 'unit'],
        ['9223372036854775808', 'refused', 'too_large'],
        ['99999999999999999999999 B', 'refused', 'too_large'],
        ['8 EiB', 'refused', 'too_large'],
        ['9.223372036854775808 EB', 'refused', 'too_large'],
        ['8 E', 'binary', 'too_large'],
    ];
    for (const [text, bare, reason] of cases) {
        expect(() => read(text, bare), text).toThrow(new UnitsError(reason));
        try {
            read(text, bare);
        } catch (error) {
            const { kind, name, meant } = error as UnitsError;
            expect([kind, name, meant]).toEqual([reason, 'UnitsError', undefined]);
        }
    }
});

test('a unit that is a slip of a symbol is refused with it', () => {
    const cases: [string, Bare, string][] = [
        ['10 MBB', 'refused', 'MB'],
        ['1 ZB', 'refused', 'B'],
        // `kB` and `KiB` are each one edit from `Ki`, and `Ki` begins `KiB`.
        ['1 Ki', 'binary', 'KiB'],
        ['5 Gi', 'refused', 'GiB'],
        ['1 K', 'binary', 'B'],
        ['1 k\ud800', 'refused', 'kB'],
        // Two letters of the prefixes in a row are no bare letter, whatever the caller says.
        ['1 pe', 'decimal', 'PB'],
    ];
    for (const [text, bare, meant] of cases) {
        try {
            read(text, bare);
            expect.fail(`${text} is read`);
        } catch (error) {
            const refused = error as UnitsError;
            expect([refused.kind, refused.meant, refused.message], text).toEqual([
                'unit',
                meant,
                `${says('unit')}; did you mean \`${meant}\`?`,
            ]);
        }
    }
});

test('a bare letter is read as the caller says', () => {
    for (const [at, letter] of ['K', 'M', 'G', 'T', 'P', 'E'].entries()) {
        for (const written of [letter, letter.toLowerCase()]) {
            for (const system of ['decimal', 'binary'] as const) {
                const unit = UNITS_OF[system][at + 1] ?? 'B';
                expect(read(`1 ${written}`, system)).toBe(bytesOf(unit));
            }
        }
    }
    expect(read('10g', 'binary')).toBe(10n * GIB);
    expect(read('1 GB', 'binary')).toBe(1_000_000_000n);
    expect(read('1 GiB', 'decimal')).toBe(GIB);
});

test('a size written reads back as near as its places hold', () => {
    for (const bytes of [0n, 1n, 999n, 1000n, 1023n, 1024n, 1536n, 1_500_000_000n, 1n << 40n]) {
        for (const system of ['decimal', 'binary'] as const) {
            const written = Written.of(bytes, system, Places.of(3));
            const back = read(written.toString());
            const near = bytesOf(written.unit()) / 2000n + 1n;
            const apart = back > bytes ? back - bytes : bytes - back;
            expect(apart <= near, written.toString()).toBe(true);
        }
    }
});
