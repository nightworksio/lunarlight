import { expect, test } from 'vitest';

import { escaped } from '../src/shown.ts';
import { shown, shownLines } from '../src/index.ts';

test('a value is written as itself where nothing in it is escaped', () => {
    for (const plain of ['', 'src/app', 'naïve café ✓  ', 'a "b" \'c\' \\d', 'é']) {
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
    expect(shown('user‮nimda zero​width bom﻿ tag\u{e0041} joined‍')).toBe(
        String.raw`user\u{202e}nimda zero\u{200b}width bom\u{feff} tag\u{e0041} joined\u{200d}`,
    );
});

test('text of several lines keeps them and escapes what is in them', () => {
    expect(shownLines('first\r\nsecond\n\u001b[2Jthird\rfourth fifth')).toBe(
        'first\nsecond\n\\u{1b}[2Jthird\\rfourth\\u{2028}fifth',
    );
    expect(shownLines('ended\n')).toBe('ended\n');
    expect(shownLines('\n\n')).toBe('\n\n');
    expect(shownLines('crlf\r\n\r\n')).toBe('crlf\n\n');
    expect(shownLines('two\r\r\nthree\r')).toBe('two\\r\nthree');
});

test('the escaped characters are the listed ones and no others', () => {
    const listed = [
        [0xad, 0xad],
        [0x61c, 0x61c],
        [0x180e, 0x180e],
        [0x200b, 0x200f],
        [0x2028, 0x202e],
        [0x2060, 0x206f],
        [0xfeff, 0xfeff],
        [0xfff9, 0xfffb],
        [0x13430, 0x1343f],
        [0x1bca0, 0x1bca3],
        [0x1d173, 0x1d17a],
        [0xe0000, 0xe007f],
        [0x0, 0x1f],
        [0x7f, 0x9f],
    ];
    let count = 0;
    for (let point = 0; point <= 0x10ffff; point += 1) {
        const expected = listed.some(([first = 0, last = 0]) => point >= first && point <= last);
        if (escaped(point) !== expected) {
            expect.fail(`U+${point.toString(16)} is escaped: ${String(escaped(point))}`);
        }
        count += Number(expected);
    }
    expect(count).toBe(1 + 1 + 1 + 5 + 7 + 16 + 1 + 3 + 16 + 4 + 8 + 128 + 32 + 33);
    for (const point of [0x20, 0x7e, 0xa0, 0xe9, 0x2713, 0xfe0f, 0x202f, 0x2027, 0x205f]) {
        expect(escaped(point)).toBe(false);
    }
});

test('a lone surrogate, which only a JavaScript string can hold, is written as itself', () => {
    expect(shown('a\ud800b\udfff')).toBe('a\ud800b\udfff');
});
