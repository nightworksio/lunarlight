import { lossy } from '@nightworksio/lunarlight-shared';
import { expect, test } from 'vitest';

import { quiet, readings } from '../src/decoded.ts';
import { Redactor } from '../src/index.ts';
import { utf8 } from './texts.ts';

/** What `line` reads as in each reading that is not the line, as text. */
const read = (line: string): string[] => readings(utf8(line)).map(({ bytes }) => lossy(bytes));

/** Where each byte of the first reading of `line` was read from. */
const from = (line: string) => readings(utf8(line))[0]?.from;

/** A redactor of `values` alone. */
const only = (...values: readonly string[]) =>
    new Redactor({
        marker: '[X]',
        keys: {},
        shapes: [],
        known: values.map((value) => ({ value })),
    });

test('a percent escape is read in either case, and a form reads a plus as a space', () => {
    expect(read('a%2fb%2F%3d+')).toEqual(['a/b/=+', 'a/b/= ']);
    expect(readings(utf8('%ff%00'))[0]?.bytes).toEqual(Uint8Array.from([0xff, 0]));
});

test('what is no escape is read as it is', () => {
    expect(read('%')).toEqual([]);
    expect(read('%4')).toEqual([]);
    expect(read('%4g%g4 100%')).toEqual([]);
    expect(read('%%41')).toEqual(['%A']);
    expect(read('a+b')).toEqual(['a b']);
    expect(read(String.raw`\x\u12\u12g4\ `)).toEqual([]);
    expect(read('plain')).toEqual([]);
});

test('json escapes are read as a JSON string writes them', () => {
    expect(read(String.raw`\"\\\/\b\f\n\r\t\u0041\u00e9\u00E9`)).toEqual(['"\\/\b\f\n\r\tAéé']);
    // Two backslashes are one, and what follows them is a letter.
    expect(read(String.raw`\\n`)).toEqual(['\\n']);
});

test('a pair of surrogates is one character, and half of one is read as it is', () => {
    expect(read(String.raw`a\ud83d\ude00b`)).toEqual(['a😀b']);
    expect(from(String.raw`a\ud83d\ude00b`)).toEqual([
        [0, 1],
        [1, 13],
        [1, 13],
        [1, 13],
        [1, 13],
        [13, 14],
    ]);
    expect(read(String.raw`\uDBFF\uDFFF`)).toEqual(['\u{10ffff}']);
    expect(read(String.raw`\uD800\uDC00`)).toEqual(['\u{10000}']);
    for (const alone of [
        String.raw`\ud83d`,
        String.raw`\ude00`,
        String.raw`\ud83d\ud83d`,
        String.raw`\udc00\udc00`,
        String.raw`\ud83dx\ude00`,
    ]) {
        expect(read(alone), alone).toEqual([]);
    }
    expect(read(String.raw`\ud7ff\ue000`)).toEqual(['\u{d7ff}\u{e000}']);
    // A second half that is none is a character of its own.
    expect(read(String.raw`\ud83d\ue000`)).toEqual(['\\ud83d\u{e000}']);
});

test('each byte read is where it was read from', () => {
    expect(from('a%41bc')).toEqual([
        [0, 1],
        [1, 4],
        [4, 5],
        [5, 6],
    ]);
    expect(from(String.raw`\u00e9\n`)).toEqual([
        [0, 6],
        [0, 6],
        [6, 8],
    ]);
});

test('a reading that is another is read once', () => {
    expect(read('a%41')).toEqual(['aA']);
    expect(read('a+%41')).toEqual(['a+A', 'a A']);
    expect(read(String.raw`a+%41\u0041`)).toHaveLength(3);
});

test('a value escaped by any encoder is removed', () => {
    // Python's quote keeps `/`; encodeURIComponent keeps `!*'()`; .NET writes the digits in lower
    // case.
    const redactor = only('wJalr/K7MDENG+bPxRfi', 'pa$$w!rd', 'p/ss');
    for (const [text, expected] of [
        ['k=wJalr/K7MDENG%2BbPxRfi&x', 'k=[X]&x'],
        ['pw=pa%24%24w!rd', 'pw=[X]'],
        ['p%2fss and p%2Fss', '[X] and [X]'],
        [String.raw`{"s":"p\/ss"}`, '{"s":"[X]"}'],
        ['q=wJalr%2FK7MDENG%2bbPxRfi', 'q=[X]'],
    ] as const) {
        expect(redactor.text(text), text).toBe(expected);
    }
});

test("a form's space and a JSON character are the value's own", () => {
    const redactor = only('a b', 'é!');
    expect(redactor.text('x=a+b')).toBe('x=[X]');
    expect(redactor.text('x=a%20b')).toBe('x=[X]');
    expect(redactor.text(String.raw`"\u00e9\u0021"`)).toBe('"[X]"');
    expect(redactor.text('%C3%A9%21')).toBe('[X]');
});

test('a value found as it is and decoded is counted once', () => {
    const report = new Map<string, number>();
    expect(only('secret').text('secret%20secret', report)).toBe('[X]%20[X]');
    expect(Object.fromEntries(report)).toEqual({ known: 2 });
});

test('an escape that breaks a line reads no line into another', () => {
    expect(only('a\\\nb').text('a\\\nb')).toBe('[X]');
    // A `\` at the end of a line escapes no break.
    expect(only('\nb').text('a\\\nb')).toBe('a\\[X]');
    expect(only('\nb').text(String.raw`a\nb`)).toBe('a[X]');
});

test('a marker or what is no known value is not read in a reading', () => {
    const report = new Map<string, number>();
    expect(only('secret').text('%5BX%5D secre%74', report)).toBe('%5BX%5D [X]');
    expect(Object.fromEntries(report)).toEqual({ known: 1 });
});

test('a quiet place is between two escapes in every reading', () => {
    const at = (text: string, until: number) => quiet(utf8(text), until);
    expect([at('abc', 2), at('abc', 9), at('', 0)]).toEqual([2, 3, 0]);
    expect([at('a%41b', 2), at('a%41b', 3), at('a%41b', 4)]).toEqual([1, 1, 4]);
    expect([at(String.raw`\\n`, 1), at(String.raw`\\n`, 2)]).toEqual([0, 2]);
    expect([at(String.raw`a\u0041b`, 6), at(String.raw`a\u0041b`, 7)]).toEqual([1, 7]);
    expect([at(String.raw`\ud83d\ude00`, 11), at(String.raw`\ud83d\ude00`, 12)]).toEqual([0, 12]);
    // A `\` before a `%` is no escape, and the `%` begins one.
    expect([at(String.raw`\%41`, 1), at(String.raw`\%41`, 3)]).toEqual([1, 1]);
});

test('a stream of known values lets go between two escapes', () => {
    // The reach of one byte: six for an escape of it, the longest escape and the marker.
    const reach = 6 + 12 + 3;
    const first = (text: string) => only('a').stream().push(utf8(text)).length;
    expect(first(`x%41${'x'.repeat(reach - 2)}`)).toBe(1);
    expect(first(`x%41${'x'.repeat(reach)}`)).toBe(4);
    expect(first(`x\\\\${'x'.repeat(reach - 1)}`)).toBe(1);
    // A lone `\` escapes nothing, and the text may be cut after it.
    expect(first(`x\\${'x'.repeat(reach)}`)).toBe(2);
});
