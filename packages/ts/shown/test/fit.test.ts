import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    columns,
    ELLIPSIS,
    LEAST_COLUMNS,
    shownBytes,
    shownLines,
    shownWithin,
    wrapped,
} from '../src/index.ts';

const utf8 = (text: string): Uint8Array => new TextEncoder().encode(text);

test('the constants are the Rust crate’s', () => {
    const rust = tables('shown');
    expect([rust['ELLIPSIS'], rust['LEAST_COLUMNS']]).toEqual([ELLIPSIS, LEAST_COLUMNS]);
});

test('a character takes no column, one or two', () => {
    for (const [text, wide] of [
        ['', 0],
        ['a', 1],
        ['\u2026', 1],
        ['\u00ad', 1],
        // The first and the last of each set, and what stands beside them.
        ['\u02ff', 1],
        ['\u0300', 0],
        ['\u036f', 0],
        ['\u0370', 1],
        ['\u{e01ef}', 0],
        ['\u{e01f0}', 1],
        ['\u10ff', 1],
        ['\u1100', 2],
        ['\u115f', 2],
        ['\u1160', 0],
        ['\u{3fffd}', 2],
        ['\u{3fffe}', 1],
        ['\ud800', 1],
        ['cafe\u0301 \u540d\u524d!', 10],
        ['\u0915\u093e', 2],
        ['\u{1f469}\u200d\u{1f467}', 4],
        ['\u2764', 1],
        ['\u2764\ufe0f', 2],
        ['\u{1f44d}\u{1f3fd}\ufe0f', 4],
        ['\u2764\ufe0fa', 3],
    ] as const) {
        expect(columns(text), JSON.stringify(text)).toBe(wide);
    }
});

test('a byte that is no text is written as its escape', () => {
    for (const [bytes, shown] of [
        [[], ''],
        [[0x63, 0x61, 0x66, 0xe9], String.raw`caf\xe9`],
        [[0x00, 0xff, 0x80, 0x20, 0x0a], String.raw`\u{0}\xff\x80 \n`],
        [[0xf0, 0x9f, 0x98, 0x61, 0xe2, 0x82], String.raw`\xf0\x9f\x98a\xe2\x82`],
        [[0xc0, 0xaf, 0xed, 0xa0, 0x80], String.raw`\xc0\xaf\xed\xa0\x80`],
        [
            utf8('\u007f\u00e9\u07ff\u0800\uffff\u{10000}'),
            '\\u{7f}\u00e9\u07ff\u0800\uffff\u{10000}',
        ],
        [utf8('\ufeffa'), String.raw`\u{feff}a`],
    ] as const) {
        expect(shownBytes(Uint8Array.from(bytes))).toBe(shown);
    }
});

test('a value is cut to its columns with an ellipsis', () => {
    for (const [value, most, shown] of [
        ['', 0, ''],
        ['abc', 3, 'abc'],
        ['abc', 2, 'a\u2026'],
        ['abc', 1, '\u2026'],
        ['abc', 0, ''],
        ['ab  cd', 5, 'ab\u2026'],
        ['   cd', 3, '\u2026'],
        ['\u540d\u524d\u540d', 6, '\u540d\u524d\u540d'],
        ['\u540d\u524d\u540d', 5, '\u540d\u524d\u2026'],
        ['\u540d\u524d\u540d', 4, '\u540d\u2026'],
        ['abe\u0301', 3, 'abe\u0301'],
        ['ae\u0301bc', 3, 'ae\u0301\u2026'],
        ['a\u001bb', 8, String.raw`a\u{1b}b`],
        ['a\u001bbc', 8, 'a\\u{1b}\u2026'],
        ['a\u001bb', 7, 'a\u2026'],
        ['\u0301', 0, '\u0301'],
    ] as const) {
        expect(shownWithin(value, most), `${JSON.stringify(value)} ${String(most)}`).toBe(shown);
        expect(shownWithin(utf8(value), most)).toBe(shown);
    }
    expect(shownWithin(Uint8Array.of(0x61, 0xff, 0xff), 8)).toBe('a\\xff\u2026');
});

test('a line is broken at the last space that leaves it within the width', () => {
    for (const [text, width, lines] of [
        ['', 5, ['']],
        ['one two', 7, ['one two']],
        ['one two', 6, ['one', 'two']],
        ['one two', 3, ['one', 'two']],
        ['one    two', 4, ['one', 'two']],
        ['one two  three', 7, ['one two', 'three']],
        ['a bc de fgh', 6, ['a bc', 'de fgh']],
        ['  one two ', 6, ['  one', 'two ']],
        ['one ', 4, ['one ']],
        ['one ', 3, ['one']],
        ['      ', 4, ['']],
        ['      ab', 4, ['ab']],
        ['  abcd', 4, ['  ab', 'cd']],
    ] as const) {
        expect(wrapped(text, width), `${text} ${String(width)}`).toEqual(lines);
        expect(wrapped(utf8(text), width)).toEqual(lines);
    }
});

test('a word wider than a line is broken between its pieces', () => {
    for (const [text, width, lines] of [
        ['abcdefg', 3, ['abc', 'def', 'g']],
        ['a bcdefg', 4, ['a', 'bcde', 'fg']],
        ['\u540d\u524d\u540d', 5, ['\u540d\u524d', '\u540d']],
        ['abe\u0301f', 3, ['abe\u0301', 'f']],
        ['ab\u001bc', 7, ['ab', '\\u{1b}c']],
        // A piece that does not fit beside its word on a line goes alone.
        ['x ab\u001b', 6, ['x ab', '\\u{1b}']],
        ['x ab\u001b', 7, ['x ab', '\\u{1b}']],
        ['x ab\u001b', 8, ['x', 'ab\\u{1b}']],
        // One piece wider than a line, between its characters.
        ['\u{e0041}', 4, ['\\u{e', '0041', '}']],
        ['a\u0903\u0903\u0903', 3, ['a\u0903\u0903', '\u0903']],
        ['a\u0903\u0903\u0903', 4, ['a\u0903\u0903\u0903']],
    ] as const) {
        expect(wrapped(text, width), `${JSON.stringify(text)} ${String(width)}`).toEqual(lines);
    }
});

test('a count of columns that is no whole number from 0 is refused', () => {
    for (const most of [-1, 1.5, Number.NaN, Number.POSITIVE_INFINITY]) {
        expect(() => shownWithin('value', most)).toThrow(RangeError);
        expect(() => wrapped('value', most)).toThrow(RangeError);
    }
    expect(shownWithin('value', 0)).toBe('');
    expect(wrapped('value', 0)).toEqual(wrapped('value', LEAST_COLUMNS));
});

test('a width no character fits is the fewest columns', () => {
    for (const width of [-1, 0, 1, 2]) {
        expect(wrapped('a\u540dbc', width)).toEqual(['a', '\u540d', 'bc']);
    }
    expect(wrapped('a\u540dbc', 3)).toEqual(['a\u540d', 'bc']);
});

test('the text’s own lines end as they are shown to', () => {
    for (const text of [
        '',
        '\n',
        'a\r\nb\n',
        'a\rb\r',
        'ab\r',
        '\r\r\n',
        'a\n\n  b \u001b[2J\u202e',
    ]) {
        expect(wrapped(text, 1000).join('\n')).toBe(shownLines(text));
        expect(wrapped(utf8(text), 1000).join('\n')).toBe(shownLines(text));
    }
    expect(wrapped(Uint8Array.of(0x61, 0xff, 0x0a, 0x62), 9)).toEqual([String.raw`a\xff`, 'b']);
});

test('a value cut in the middle keeps its start and its end', () => {
    for (const [value, most, held] of [
        ['', 0, ''],
        ['abcdefg', 7, 'abcdefg'],
        ['abcdefg', 6, 'abc\u2026fg'],
        ['abcdefg', 5, 'ab\u2026fg'],
        ['abcdefg', 2, 'a\u2026'],
        ['abcdefg', 1, '\u2026'],
        ['abcdefg', 0, ''],
        ['ab  cd  ef', 9, 'ab\u2026ef'],
        ['\u540d\u524d\u540d\u524d', 7, '\u540d\u2026\u524d'],
        ['abcdefe\u0301', 5, 'ab\u2026fe\u0301'],
        ['\u001babcdefgh', 9, '\u2026efgh'],
        ['abcdefgh\u001b', 9, 'abcd\u2026'],
    ] as const) {
        expect(shownWithin(value, most, { middle: true }), `${value} ${String(most)}`).toBe(held);
    }
});

test('a cut is marked as the caller says', () => {
    const mark = '...';
    expect(shownWithin('abcdefg', 7, { mark })).toBe('abcdefg');
    expect(shownWithin('abcdefg', 6, { mark })).toBe('abc...');
    expect(shownWithin('abcdefg', 6, { mark, middle: true })).toBe('ab...g');
    expect(shownWithin('abcdefg', 3, { mark })).toBe('...');
    expect(shownWithin('abcdefg', 2, { mark })).toBe('..');
    expect(shownWithin('abcdefg', 0, { mark })).toBe('');
    expect(shownWithin('ab', 2, { mark })).toBe('ab');
    expect(shownWithin('abcdefghij', 9, { mark: '\u001b' })).toBe(String.raw`abc\u{1b}`);
    expect(shownWithin('abcdefg', 3, { mark: '' })).toBe('abc');
});

test('a word wider than a line is left whole where that is asked', () => {
    for (const [text, width, lines] of [
        ['', 8, ['']],
        ['one two three', 8, ['one two', 'three']],
        ['see a/long/path now', 6, ['see', 'a/long/path', 'now']],
        ['a/long/path  now', 6, ['a/long/path', 'now']],
        ['  a/long/path now', 6, ['  a/long/path', 'now']],
        ['a b/long/path\nc', 6, ['a', 'b/long/path', 'c']],
        ['abcdef gh', 6, ['abcdef', 'gh']],
        ['\u001bb c', 4, [String.raw`\u{1b}b`, 'c']],
        ['\u540d\u524d a', 0, ['\u540d\u524d', 'a']],
    ] as const) {
        expect(wrapped(text, width, { whole: true }), `${text} ${String(width)}`).toEqual(lines);
    }
});
