// Punycode as RFC 3492 writes it: its samples written and read back, each digit in either case,
// the bias at the bound the RFC sets, every sum below 2^32 and no other, and scalar values alone.
import { expect, test } from 'vitest';

import { points } from '../src/index.ts';
import { fromPunycode, punycode, threshold } from '../src/punycode.ts';

/** `q` written as Punycode's variable-length integer under `bias`, as RFC 3492 writes one. */
function variable(q: number, bias: number): string {
    const digit = (value: number): string =>
        value < 26 ? String.fromCharCode(0x61 + value) : String.fromCharCode(0x30 + value - 26);
    let written = '';
    let left = q;
    for (let k = 36; ; k += 36) {
        const t = threshold(k, bias);
        if (left < t) {
            return written + digit(left);
        }
        written += digit(t + ((left - t) % (36 - t)));
        left = Math.floor((left - t) / (36 - t));
    }
}

test('Punycode writes each sample and reads it back', () => {
    const samples: [string, string][] = [
        ['b\u00fccher', 'bcher-kva'],
        [
            '\u0644\u064a\u0647\u0645\u0627\u0628\u062a\u0643\u0644\u0645\u0648\u0634\u0639\u0631\u0628\u064a\u061f',
            'egbpdaj6bu4bxfgehfvwxn',
        ],
        ['\u4ed6\u4eec\u4e3a\u4ec0\u4e48\u4e0d\u8bf4\u4e2d\u6587', 'ihqwcrb4cv8a8dqg056pqjye'],
        ['Pro\u010dprost\u011bnemluv\u00ed\u010desky', 'Proprostnemluvesky-uyb24dma41a'],
        ['\uc2e4\ub840', '9n2bp8q'],
        ['abc', 'abc-'],
    ];
    for (const [characters, written] of samples) {
        expect(punycode(points(characters))).toBe(written);
        expect(fromPunycode(written)).toEqual(points(characters));
    }
    expect(fromPunycode('')).toEqual([]);
    expect(punycode([])).toBe('');
    for (const refused of [
        'x',
        'a-!',
        'bcher-kva!',
        '\u00fc-kva',
        '99999999999',
        '-9',
        '7777777777a',
        'no88h',
        'u8t670y',
        'l8o44687078to',
    ]) {
        expect(fromPunycode(refused)).toBeUndefined();
    }
    expect(fromPunycode('-a')).toEqual([0x80]);
    expect(fromPunycode('aa')).toEqual([0x80, 0x80]);
    expect(fromPunycode('A')).toEqual([0x80]);
    expect(threshold(36, 72)).toBe(1);
    expect(threshold(80, 72)).toBe(8);
    expect(threshold(144, 72)).toBe(26);
    expect(punycode([...Array.from({ length: 4_000 }, () => 0x61), 0x10_ffff])).toBeUndefined();
});

test('Punycode reads a label with no hyphen as all encoded, and each digit in either case', () => {
    expect(fromPunycode('tda')).toEqual([0xfc]);
    expect(fromPunycode('a')).toEqual([0x80]);
    expect(punycode([0x80])).toBe('a');
    expect(punycode([0x81])).toBe('ba');
    expect(fromPunycode('ba')).toEqual([0x81]);
    for (const letter of 'abcdefghijklmnopqrstuvwxyz') {
        expect(fromPunycode(`${letter.toUpperCase()}a`)).toEqual(fromPunycode(`${letter}a`));
        expect(fromPunycode(`${letter}a`)).toBeDefined();
    }
    for (const digit of '0123456789') {
        expect(fromPunycode(`${digit}a`)).toBeDefined();
    }
    for (const stranger of ['{a', '`a', '[a', '@a', ':a', '/a']) {
        expect(fromPunycode(stranger)).toBeUndefined();
    }
});

test('Punycode adapts its bias at the bound RFC 3492 sets', () => {
    // The first adaptation of each meets the bound, 455, and passes it, and the bias it sets is
    // read by the large step to the character after.
    for (const [text, written] of [
        ['abc\uf954\u{10cdc}', 'abc-d91st17e'],
        ['abc\ufa03\u{10d8b}', 'abc-du2sk82e'],
    ] as const) {
        expect(punycode(points(text))).toBe(written);
        expect(fromPunycode(written)).toEqual(points(text));
    }
});

test('Punycode reads and writes every sum below 2^32 and no other', () => {
    const basic = 'a'.repeat(5_000);
    expect(fromPunycode(`${basic}-${variable(2 ** 32 - 1, 72)}`)).toHaveLength(5_001);
    expect(fromPunycode(`${basic}-${variable(2 ** 32, 72)}`)).toBeUndefined();
    const ascii = Array.from({ length: 4_095 }, () => 0x61);
    expect(punycode([...ascii, 0x10_00_7f])).toBeDefined();
    expect(punycode([...ascii, 0x10_00_80])).toBeUndefined();
});

test('Punycode writes only scalar values', () => {
    expect(fromPunycode(String(punycode([0x10_ff_ff])))).toEqual([0x10_ff_ff]);
    expect(fromPunycode(String(punycode([0xd7ff])))).toEqual([0xd7ff]);
    expect(fromPunycode(String(punycode([0xe000])))).toEqual([0xe000]);
    expect(fromPunycode(String(punycode([0xd800])))).toBeUndefined();
    expect(fromPunycode(String(punycode([0xdfff])))).toBeUndefined();
});
