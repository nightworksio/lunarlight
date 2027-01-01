import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { BLANK, DEFAULT_IGNORABLE, FORMAT, LINE_SEPARATORS, escaped } from '../src/shown.ts';
import { isDefaultIgnorable, isFormat, isInvisible, shown, shownLines } from '../src/index.ts';

test('a value is written as itself where nothing in it is escaped', () => {
    for (const plain of ['', 'src/app', 'naïve café ✓  ', 'a "b" \'c\' /d', 'é', 'heart❤\ufe0f']) {
        expect(shown(plain)).toBe(plain);
        expect(shownLines(plain)).toBe(plain);
    }
});

test('every control character of a value is written as its escape', () => {
    expect(shown('a\nb\r\nc\td\0e\u0007f\u001b[31mg\u007fh\u0085i\u009bj')).toBe(
        String.raw`a\nb\r\nc\td\u{0}e\u{7}f\u{1b}[31mg\u{7f}h\u{85}i\u{9b}j`,
    );
});

test('a character that shows as nothing is written as its escape', () => {
    expect(shown('user\u202enimda zero\u200bwidth bom\ufeff tag\u{e0041} joined\u200d')).toBe(
        String.raw`user\u{202e}nimda zero\u{200b}width bom\u{feff} tag\u{e0041} joined\u{200d}`,
    );
    expect(shown('number\u0600123 kaithi\u{110bd}1')).toBe(
        String.raw`number\u{600}123 kaithi\u{110bd}1`,
    );
});

test('a backslash is written as two so that no text reads as an escape', () => {
    expect(shown('a\nb')).toBe(String.raw`a\nb`);
    expect(shown(String.raw`a\nb`)).toBe(String.raw`a\\nb`);
    expect(shown(String.raw`C:\work\acme`)).toBe(String.raw`C:\\work\\acme`);
    expect(shownLines('a\\\nb\\')).toBe('a\\\\\nb\\\\');
});

test('a blank that is no format character is written as its escape', () => {
    expect(shown('hangul\u3164filler selector\ufe00 more\u{e0100} cgj\u034f')).toBe(
        String.raw`hangul\u{3164}filler selector\u{fe00} more\u{e0100} cgj\u{34f}`,
    );
});

test('text of several lines keeps them and escapes what is in them', () => {
    expect(shownLines('first\r\nsecond\n\u001b[2Jthird\rfourth\u2028fifth')).toBe(
        'first\nsecond\n\\u{1b}[2Jthird\\rfourth\\u{2028}fifth',
    );
    expect(shownLines('ended\n')).toBe('ended\n');
    expect(shownLines('\n\n')).toBe('\n\n');
    expect(shownLines('crlf\r\n\r\n')).toBe('crlf\n\n');
    expect(shownLines('two\r\r\nthree\r')).toBe('two\\r\nthree');
});

test('the escaped characters are the listed ones and no others', () => {
    const format = [
        [0xad, 0xad],
        [0x600, 0x605],
        [0x61c, 0x61c],
        [0x6dd, 0x6dd],
        [0x70f, 0x70f],
        [0x890, 0x891],
        [0x8e2, 0x8e2],
        [0x180e, 0x180e],
        [0x200b, 0x200f],
        [0x202a, 0x202e],
        [0x2060, 0x206f],
        [0xfeff, 0xfeff],
        [0xfff9, 0xfffb],
        [0x110bd, 0x110bd],
        [0x110cd, 0x110cd],
        [0x13430, 0x1343f],
        [0x1bca0, 0x1bca3],
        [0x1d173, 0x1d17a],
        [0xe0000, 0xe007f],
    ];
    const separators = [[0x2028, 0x2029]];
    const blank = [
        [0x34f, 0x34f],
        [0x115f, 0x1160],
        [0x180b, 0x180d],
        [0x180f, 0x180f],
        [0x3164, 0x3164],
        [0xfe00, 0xfe0e],
        [0xffa0, 0xffa0],
        [0xe0100, 0xe01ef],
    ];
    const controls = [
        [0x0, 0x1f],
        [0x7f, 0x9f],
    ];
    const within = (ranges: number[][], point: number) =>
        ranges.some(([first = 0, last = 0]) => point >= first && point <= last);
    const counts = { format: 0, invisible: 0, escaped: 0 };
    for (let point = 0; point <= 0x10ffff; point += 1) {
        const listed = within(format, point);
        const invisible = listed || within(separators, point) || within(blank, point);
        const control = within(controls, point);
        const character = point >= 0xd800 && point <= 0xdfff ? '' : String.fromCodePoint(point);
        if (
            escaped(point) !== (point === 0x5c || invisible || control) ||
            (character !== '' &&
                (isFormat(character) !== listed || isInvisible(character) !== invisible))
        ) {
            expect.fail(`U+${point.toString(16)} is not where its list says`);
        }
        counts.format += Number(listed);
        counts.invisible += Number(invisible);
        counts.escaped += Number(escaped(point));
    }
    const formats = 1 + 6 + 1 + 1 + 1 + 2 + 1 + 1 + 5 + 5 + 16 + 1 + 3 + 1 + 1 + 16 + 4 + 8 + 128;
    const blanks = 1 + 2 + 3 + 1 + 1 + 15 + 1 + 240;
    expect(counts).toEqual({
        format: formats,
        invisible: formats + 2 + blanks,
        escaped: formats + 2 + blanks + 32 + 33 + 1,
    });
    for (const point of [
        0x20, 0x7e, 0xa0, 0xe9, 0x2713, 0xfe0f, 0x202f, 0x2027, 0x205f, 0x34e, 0x350, 0x115e,
        0x1161, 0x180a, 0x1810, 0x3163, 0x3165, 0xfdff, 0xff9f, 0xffa1, 0xe00ff, 0xe01f0,
    ]) {
        expect(escaped(point)).toBe(false);
    }
});

test('only one character is asked of', () => {
    for (const text of ['', '\u200b\u200b', 'a\u200b', '\u200ba', '\u{e0041}a', '\ud800']) {
        expect(isFormat(text)).toBe(false);
        expect(isInvisible(text)).toBe(false);
        expect(isDefaultIgnorable(text)).toBe(false);
    }
    expect([isFormat('\u{e0041}'), isInvisible('\u2029'), isFormat('\u2029')]).toEqual([
        true,
        true,
        false,
    ]);
});

test('the lists are the Rust crate’s', () => {
    // Each range of the Rust crate is written as the code points of its ends.
    const rust = tables('shown');
    expect(rust['FORMAT']).toEqual(FORMAT);
    expect(FORMAT).toHaveLength(19);
    expect(rust['LINE_SEPARATORS']).toEqual(LINE_SEPARATORS);
    expect(rust['BLANK']).toEqual(BLANK);
    expect(BLANK).toHaveLength(8);
    expect(rust['DEFAULT_IGNORABLE']).toEqual(DEFAULT_IGNORABLE);
    expect(DEFAULT_IGNORABLE).toHaveLength(17);
});

test('what a reader may pass over is each listed range and nothing beside it', () => {
    for (const [first, last] of DEFAULT_IGNORABLE) {
        const asked = [first - 1, first, last, last + 1].map((point) =>
            isDefaultIgnorable(String.fromCodePoint(point)),
        );
        expect(asked).toEqual([false, true, true, false]);
    }
});

test('a lone surrogate, which only a JavaScript string can hold, is written as itself', () => {
    expect(shown('a\ud800b\udfff')).toBe('a\ud800b\udfff');
});
