import { expect, test } from 'vitest';

import { fromHex, fromLowerHex, hex, hexDigit, hexUpper } from '../src/index.ts';

test('hexadecimal is written in the case it is asked in, two digits to a byte', () => {
    const bytes = Uint8Array.of(0xab, 0xcd, 0x00, 0x0f, 0xf0, 0xff);
    expect(hex(bytes)).toBe('abcd000ff0ff');
    expect(hexUpper(bytes)).toBe('ABCD000FF0FF');
    expect(hex(new Uint8Array())).toBe('');
    expect(hexUpper(new Uint8Array())).toBe('');
    expect(hex(Uint8Array.of(0x66, 0x6f, 0x6f))).toBe('666f6f');
    expect(hexUpper(Uint8Array.of(0x66, 0x6f, 0x6f))).toBe('666F6F');
});

test('hexadecimal is read as pairs of digits alone, in either case', () => {
    expect(fromHex('aBcD')).toEqual(Uint8Array.of(0xab, 0xcd));
    expect(fromHex('00ff7F')).toEqual(Uint8Array.of(0x00, 0xff, 0x7f));
    expect(fromHex('')).toEqual(new Uint8Array());
    expect(fromLowerHex('')).toEqual(new Uint8Array());
    for (const wrong of ['abc', 'a', 'zz', '66 6f', '0x66', '6g', ' 66', '66\n', 'é6', '-1']) {
        expect(fromHex(wrong), wrong).toBeUndefined();
        expect(fromLowerHex(wrong), wrong).toBeUndefined();
    }
});

test('the lower-case reader refuses a digit in upper case', () => {
    expect(fromLowerHex('abcd000f')).toEqual(Uint8Array.of(0xab, 0xcd, 0, 0x0f));
    for (const text of ['ABCD', 'aBcd', 'abcD', '0F', 'Ff']) {
        expect(fromLowerHex(text), text).toBeUndefined();
        expect(fromHex(text), text).toBeDefined();
    }
});

test('every byte is written and read back as itself', () => {
    const every = Uint8Array.from({ length: 256 }, (_, byte) => byte);
    expect(fromHex(hex(every))).toEqual(every);
    expect(fromLowerHex(hex(every))).toEqual(every);
    expect(fromHex(hexUpper(every))).toEqual(every);
    expect(hex(every)).toHaveLength(512);
});

test('a digit has its value in either case, and nothing else has one', () => {
    for (const [value, digit] of Array.from('0123456789abcdef').entries()) {
        expect(hexDigit(Number(digit.codePointAt(0))), digit).toBe(value);
        expect(hexDigit(Number(digit.toUpperCase().codePointAt(0))), digit).toBe(value);
    }
    // The neighbours of each run of digits, in each case.
    for (const other of ['g', 'G', '/', ':', '@', '`', ' ', '\0', '\x10', '\x7f', 'é']) {
        expect(hexDigit(Number(other.codePointAt(0))), other).toBeUndefined();
    }
    expect(hexDigit(0x100 + 0x30)).toBeUndefined();
    expect(hexDigit(undefined)).toBeUndefined();
});
