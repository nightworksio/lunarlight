import { expect, test } from 'vitest';

import { source } from '../../tools/files.ts';
import { FORMAT, LINE_SEPARATORS, escaped } from '../src/shown.ts';
import { isFormat, isInvisible, shown, shownLines } from '../src/index.ts';

test('a value is written as itself where nothing in it is escaped', () => {
    for (const plain of ['', 'src/app', 'naïve café ✓  ', 'a "b" \'c\' \\d', 'é']) {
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
    const controls = [
        [0x0, 0x1f],
        [0x7f, 0x9f],
    ];
    const within = (ranges: number[][], point: number) =>
        ranges.some(([first = 0, last = 0]) => point >= first && point <= last);
    const counts = { format: 0, invisible: 0, escaped: 0 };
    for (let point = 0; point <= 0x10ffff; point += 1) {
        const listed = within(format, point);
        const invisible = listed || within(separators, point);
        const control = within(controls, point);
        const character = point >= 0xd800 && point <= 0xdfff ? '' : String.fromCodePoint(point);
        if (
            escaped(point) !== (invisible || control) ||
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
    expect(counts).toEqual({
        format: formats,
        invisible: formats + 2,
        escaped: formats + 2 + 32 + 33,
    });
    for (const point of [0x20, 0x7e, 0xa0, 0xe9, 0x2713, 0xfe0f, 0x202f, 0x2027, 0x205f]) {
        expect(escaped(point)).toBe(false);
    }
});

test('only one character is asked of', () => {
    for (const text of ['', '\u200b\u200b', 'a\u200b', '\u200ba', '\u{e0041}a', '\ud800']) {
        expect(isFormat(text)).toBe(false);
        expect(isInvisible(text)).toBe(false);
    }
    expect([isFormat('\u{e0041}'), isInvisible('\u2029'), isFormat('\u2029')]).toEqual([
        true,
        true,
        false,
    ]);
});

test('the lists are the Rust crate’s', () => {
    const rust = source('crates/lunarlight-shown/src/lib.rs');
    const ranges = (name: string) => {
        const declared = new RegExp(`^const ${name}: [^=]+= (.*?);$`, 'ms').exec(rust)?.[1] ?? '';
        return Array.from(
            declared.matchAll(/'\\u\{([0-9a-f]+)\}'\.\.='\\u\{([0-9a-f]+)\}'/g),
            ([, first = '', last = '']) => [parseInt(first, 16), parseInt(last, 16)],
        );
    };
    expect(ranges('FORMAT')).toEqual(FORMAT);
    expect(ranges('FORMAT')).toHaveLength(19);
    expect(ranges('LINE_SEPARATORS')).toEqual([LINE_SEPARATORS]);
});

test('a lone surrogate, which only a JavaScript string can hold, is written as itself', () => {
    expect(shown('a\ud800b\udfff')).toBe('a\ud800b\udfff');
});
