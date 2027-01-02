// Normalization Form C as the Rust crate writes it: marks in canonical order, what composes and
// what a mark blocks, and a Hangul syllable put together by arithmetic.
import { expect, test } from 'vitest';

import { points } from '@nightworksio/lunarlight-shared';

import { normalized } from '../src/normal.ts';
import { Tables } from '../src/table.ts';

test('a label in NFC is one NFC writes again', () => {
    const read = Tables.get();
    expect(normalized(read, points('b\u00fccher'))).toBe(true);
    expect(normalized(read, points('bu\u0308cher'))).toBe(false);
    expect(normalized(read, points('\u01d6\u0323'))).toBe(false);
    expect(normalized(read, points('\u1ee5\u0308\u0304'))).toBe(true);
    expect(normalized(read, points('a\u0301\u0323'))).toBe(false);
    expect(normalized(read, points('\u1ea1\u0301'))).toBe(true);
    expect(normalized(read, points('\u0301\u0301a'))).toBe(true);
    expect(normalized(read, [])).toBe(true);
});

test('NFC orders marks by class and composes what no mark of its class or above blocks', () => {
    const tables = Tables.get();
    const nfc = (...codes: number[]): boolean => normalized(tables, codes);
    expect(nfc(0x71, 0x323, 0x301)).toBe(true);
    expect(nfc(0x71, 0x301, 0x323)).toBe(false);
    expect(nfc(0x61, 0x30d, 0x301)).toBe(true);
    expect(nfc(0xe1, 0x316)).toBe(true);
    expect(nfc(0x61, 0x316, 0x301)).toBe(false);
    expect(nfc(0x301, 0x61)).toBe(true);
    expect(nfc(0x61, 0x301)).toBe(false);
});

test('a Hangul syllable is written whole, and its jamo side by side are one', () => {
    const tables = Tables.get();
    const nfc = (...codes: number[]): boolean => normalized(tables, codes);
    // The first and the last syllable, one with a trailing consonant and one without.
    expect([nfc(0xac00), nfc(0xd7a3), nfc(0xac01), nfc(0xd788)]).toEqual([true, true, true, true]);
    // A leading consonant and a vowel compose, the first and the last of each.
    expect([nfc(0x1100, 0x1161), nfc(0x1112, 0x1175)]).toEqual([false, false]);
    // One before and one after each range composes with nothing.
    expect([nfc(0x10ff, 0x1161), nfc(0x1113, 0x1161)]).toEqual([true, true]);
    expect([nfc(0x1100, 0x1160), nfc(0x1100, 0x1176)]).toEqual([true, true]);
    // A syllable with no trailing consonant takes one, from the first to the last.
    expect([nfc(0xac00, 0x11a8), nfc(0xac00, 0x11c2)]).toEqual([false, false]);
    expect([nfc(0xac00, 0x11a7), nfc(0xac00, 0x11c3)]).toEqual([true, true]);
    // So does every such syllable, the next after the first and the last of them: each is a
    // whole count of 28 past the first, and not only the first, which is none past it.
    expect([nfc(0xac1c, 0x11a8), nfc(0xd788, 0x11a8)]).toEqual([false, false]);
    // One that has a trailing consonant takes no other, and what is no syllable takes none.
    expect([0xac01, 0xabff, 0xabe4, 0xd7a4].map((first) => nfc(first, 0x11a8))).toEqual([
        true,
        true,
        true,
        true,
    ]);
    // Jamo parted by a mark do not compose, and three side by side are one syllable.
    expect(nfc(0x1100, 0x301, 0x1161)).toBe(true);
    expect(nfc(0x1100, 0x1161, 0x11a8)).toBe(false);
});

test('a mark out of its order and a pair that composes are not in NFC', () => {
    const tables = Tables.get();
    // The same count of characters, composed otherwise: a mark moved before another.
    expect(normalized(tables, [0x71, 0x301, 0x323])).toBe(false);
    // Fewer characters once composed.
    expect(normalized(tables, [0x61, 0x301, 0x62])).toBe(false);
});

test('a label of any length is compared, past what one call takes as arguments', () => {
    // 200 000 characters are more than about 124 000, which V8 takes as one call's arguments.
    const tables = Tables.get();
    const long = Array.from({ length: 200_000 }, () => 0x61);
    expect(normalized(tables, long)).toBe(true);
    expect(normalized(tables, [...long, 0x75, 0x308])).toBe(false);
});
