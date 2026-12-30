// A label as IDNA2008 writes it, read as the Rust crate reads one: a U-label by each of its rules,
// the U-label an A-label writes, and the Bidi rule of a name.
import { expect, test } from 'vitest';

import { points } from '@nightworksio/lunarlight-shared';

import { aLabel, bidiDomain, uLabel } from '../src/index.ts';

/** Whether the code points `codes` are a U-label. */
function u(...codes: number[]): boolean {
    return uLabel(codes);
}

test('a U-label holds only what RFC 5892 takes, and a name is held to the Bidi rule', () => {
    expect(uLabel(points('b\u00fccher'))).toBe(true);
    expect(uLabel(points('B\u00fccher'))).toBe(false);
    expect(uLabel([])).toBe(false);
    expect(uLabel(points('ab--\u00e9'))).toBe(false);
    expect(uLabel(points('\u00e9-'))).toBe(false);
    expect(uLabel(points('\u0301a'))).toBe(false);
    expect(uLabel(points('l\u00b7l')) && !uLabel(points('l\u00b7'))).toBe(true);
    expect(uLabel(points('a\u200c'))).toBe(false);
    expect(uLabel(points('\u0915\u094d\u200d'))).toBe(true);
    expect(uLabel(points('\u0375'))).toBe(false);
    expect(uLabel(points('\u05f3'))).toBe(false);
    const labels = (names: string[]): number[][] => names.map(points);
    expect(bidiDomain(labels(['1abc', 'example']))).toBe(true);
    expect(bidiDomain(labels(['1abc', '\u05d0']))).toBe(false);
    expect(bidiDomain(labels(['abc1', '\u05d01']))).toBe(true);
    expect(bidiDomain(labels(['abc', '\u05d0a']))).toBe(false);
    expect(bidiDomain(labels(['\u05d0-']))).toBe(false);
    expect(bidiDomain(labels(['\u05d0\u05b0']))).toBe(true);
    expect(bidiDomain(labels(['\u0660']))).toBe(false);
    expect(bidiDomain(labels(['a\u05d0']))).toBe(false);
    expect(bidiDomain(labels(['\u0628\u06611']))).toBe(false);
    expect(aLabel('xn--bcher-kva')).toEqual(points('b\u00fccher'));
    expect(aLabel('XN--BCHER-KVA')).toEqual(points('b\u00fccher'));
    expect(aLabel('xn--abc-')).toBeUndefined();
    expect(aLabel('xn--')).toBeUndefined();
    expect(aLabel('xn--!')).toBeUndefined();
    expect(aLabel('bcher-kva')).toBeUndefined();
    expect(aLabel('ab-bcher-kva')).toBeUndefined();
});

test("a U-label's hyphens are held at its start, its end and its third and fourth places", () => {
    expect(u(0x2d, 0x61, 0x62)).toBe(false);
    expect(u(0x61, 0x62, 0x2d)).toBe(false);
    expect(u(0x61, 0x62, 0x2d, 0x2d, 0x63)).toBe(false);
    expect(u(0x61, 0x62, 0x2d, 0x63, 0x64)).toBe(true);
    expect(u(0x61, 0x62, 0x63, 0x2d, 0x64)).toBe(true);
});

test('a label holds Arabic-Indic digits of one kind, to the last of each', () => {
    expect(u(0x628, 0x669)).toBe(true);
    expect(u(0x628, 0x6f9)).toBe(true);
    expect(u(0x628, 0x6f0)).toBe(true);
    expect(u(0x628, 0x660, 0x6fa)).toBe(true);
    expect(u(0x628, 0x660, 0x6f0)).toBe(false);
    expect(u(0x628, 0x669, 0x6f0)).toBe(false);
    expect(u(0x628, 0x660, 0x6f9)).toBe(false);
});

test('a non-joiner joins the nearest character on each side that is not transparent', () => {
    expect(u(0x627, 0x628, 0x200c, 0x628)).toBe(true);
    expect(u(0x61, 0x628, 0x200c, 0x628)).toBe(true);
    expect(u(0x628, 0x200c, 0x627, 0x61)).toBe(true);
    expect(u(0x627, 0x200c, 0x628)).toBe(false);
});

test('a name written right to left holds no label with a character written left to right', () => {
    expect(bidiDomain([[0x5d0, 0x61, 0x5d0]])).toBe(false);
    expect(bidiDomain([[0x5d0, 0x5d1]])).toBe(true);
});

test('an A-label writes a character past ASCII', () => {
    expect(aLabel('xn--abc-')).toBeUndefined();
    expect(aLabel('xn--bcher-kva')).toEqual(points('bücher'));
});

test('an A-label of any length is read, past what one call takes as arguments', () => {
    // 200 000 characters are more than about 124 000, which V8 takes as one call's arguments.
    expect(aLabel(`xn--${'a'.repeat(200_000)}-`)).toBeUndefined();
});

test('a name with a label written right to left that breaks the Bidi rule is refused', () => {
    // A Hebrew letter then a Latin one: a label written right to left holds a character written
    // left to right, which RFC 5893 refuses; read through tables that hold no runs, every
    // character would be of no class and the name taken.
    expect(bidiDomain([points('\u05d0a')])).toBe(false);
    expect(bidiDomain([points('example'), points('\u05d0\u05d1')])).toBe(true);
    expect(bidiDomain([points('1abc'), points('\u05d0\u05d1')])).toBe(false);
});
