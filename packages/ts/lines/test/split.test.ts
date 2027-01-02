import { utf8 } from '@nightworksio/lunarlight-shared';
import { expect, test } from 'vitest';

import {
    type Ends,
    LINE_ENDS,
    MEASURES,
    Place,
    firstEnd,
    fits,
    lineOf,
    linesIn,
    measured,
    split,
    without,
} from '../src/index.ts';

/** The content and the whole of each line of `text`, as text. */
function lines(text: string, ends: Ends): [string, string][] {
    const bytes = utf8(text);
    const read = ([start, end]: readonly [number, number]) =>
        new TextDecoder().decode(bytes.subarray(start, end));
    return [...split(text, ends)].map(({ content, whole }) => [read(content), read(whole)]);
}

test('every line end ends a line and crlf is one', () => {
    expect(lines('a\nb\r\nc\rd', 'all')).toEqual([
        ['a', 'a\n'],
        ['b', 'b\r\n'],
        ['c', 'c\r'],
        ['d', 'd'],
    ]);
    expect(lines('\r\r\n\n\r', 'all')).toEqual([
        ['', '\r'],
        ['', '\r\n'],
        ['', '\n'],
        ['', '\r'],
        ['', ''],
    ]);
});

test('each kind of line end ends a line and the last has none', () => {
    const found = [...split('ab\ncd\r\n\r\ref')].map(({ content, whole }) => [content, whole[1]]);
    expect(found).toEqual([
        [[0, 2], 3],
        [[3, 5], 7],
        [[7, 7], 8],
        [[8, 8], 9],
        [[9, 11], 11],
    ]);
});

test('a lone carriage return is part of its line where only newlines end one', () => {
    expect(lines('a\nb\r\nc\rd', 'newline')).toEqual([
        ['a', 'a\n'],
        ['b', 'b\r\n'],
        ['c\rd', 'c\rd'],
    ]);
    expect(lines('\r\r\n\n\r', 'newline')).toEqual([
        ['\r', '\r\r\n'],
        ['', '\n'],
        ['\r', '\r'],
    ]);
    expect(lines('\r\n', 'newline')).toEqual([
        ['', '\r\n'],
        ['', ''],
    ]);
});

test('a text has one line more than it has line ends', () => {
    for (const ends of ['all', 'newline'] as const) {
        expect(lines('', ends)).toEqual([['', '']]);
        expect(lines('a', ends)).toEqual([['a', 'a']]);
        expect(lines('a\n', ends)).toEqual([
            ['a', 'a\n'],
            ['', ''],
        ]);
        expect(lines('\n', ends)).toEqual([
            ['', '\n'],
            ['', ''],
        ]);
    }
});

test('lines are numbered from one and follow each other', () => {
    const text = 'é\r\n👩\rx\n';
    for (const ends of ['all', 'newline'] as const) {
        let next = 0;
        for (const [index, line] of [...split(text, ends)].entries()) {
            expect(line.number).toBe(index + 1);
            expect(line.whole[0]).toBe(next);
            expect(line.content[0]).toBe(line.whole[0]);
            expect(line.content[1]).toBeLessThanOrEqual(line.whole[1]);
            next = line.whole[1];
        }
        expect(next).toBe(utf8(text).length);
    }
});

test('the lines of bytes held are those of their text, and bytes that are no UTF-8 have lines too', () => {
    const text = 'ä\nb\r\nc\rd';
    for (const ends of ['all', 'newline'] as const) {
        expect([...linesIn(utf8(text), ends)]).toEqual([...split(text, ends)]);
    }
    expect([...linesIn(Uint8Array.of(0xff, 0x0a, 0xc3), 'newline')]).toEqual([
        { number: 1, content: [0, 1], whole: [0, 2] },
        { number: 2, content: [2, 3], whole: [2, 3] },
    ]);
});

test('the lines stop after the last', () => {
    const walked = split('a');
    expect(walked.next().done).toBe(false);
    expect(walked.next().done).toBe(true);
    expect(walked.next().done).toBe(true);
});

test('a line end is on the line it ends', () => {
    const text = 'a\nb\r\nc\rd';
    const all = [1, 1, 2, 2, 2, 3, 3, 4, 4];
    const newline = [1, 1, 2, 2, 2, 3, 3, 3, 3];
    for (const [offset, line] of all.entries()) {
        expect(lineOf(text, 'all', offset), `${offset}`).toBe(line);
        expect(lineOf(text, 'newline', offset), `${offset}`).toBe(newline[offset]);
    }
});

test('past the end every line end counts', () => {
    expect(lineOf('a\nb\r\nc\rd', 'all', 99)).toBe(4);
    expect(lineOf('a\nb\nc', 'newline', 400)).toBe(3);
    expect(lineOf('a\n', 'newline', 2)).toBe(2);
    expect(lineOf('a\n', 'newline', 9)).toBe(2);
    expect(lineOf('', 'all', 0)).toBe(1);
    expect(lineOf('', 'all', 5)).toBe(1);
});

test('a byte offset is on the line its line ends put it on', () => {
    expect([0, 2, 4].map((offset) => lineOf('a\nb\nc', 'newline', offset))).toEqual([1, 2, 3]);
    expect(lineOf('a\né', 'all', 3)).toBe(2);
    expect(lineOf('a\r👩', 'all', 4)).toBe(2);
    expect(lineOf('a\r👩', 'newline', 4)).toBe(1);
});

test('a place is a byte on its line', () => {
    const place = Place.of('a\nb\rc', 'all', 4);
    expect([place.offset, place.line]).toEqual([4, 3]);
    expect(String(place)).toBe('line 3');
    expect(Place.of('a\nb\rc', 'newline', 4).line).toBe(2);
    expect(Place.of('a\nb', 'all', 99)).toEqual(new Place(99, 2));
});

/** An accented letter of two code points, a space, and a woman at a computer. */
const MIXED = 'é \u{1f469}‍\u{1f4bb}';

test('each measure counts its own unit', () => {
    expect(MEASURES.map((measure) => measured(MIXED, measure))).toEqual([15, 8, 6, 3]);
    for (const measure of MEASURES) {
        expect(measured('', measure)).toBe(0);
        expect(measured('abc', measure)).toBe(3);
    }
    // Half of a character counts as the U+FFFD that UTF-8 holds in its place.
    expect(MEASURES.map((measure) => measured('a\ud83d', measure))).toEqual([4, 2, 2, 2]);
});

test('a text fits up to and at its limit and not past it', () => {
    for (const measure of MEASURES) {
        const length = measured(MIXED, measure);
        expect(fits(MIXED, measure, length), measure).toBe(true);
        expect(fits(MIXED, measure, length + 1), measure).toBe(true);
        expect(fits(MIXED, measure, length - 1), measure).toBe(false);
        expect(fits('', measure, 0), measure).toBe(true);
        expect(fits('a', measure, 0), measure).toBe(false);
        expect(fits('', measure, -1), measure).toBe(false);
        expect(fits('ab', measure, 1.5), measure).toBe(false);
        expect(fits('a', measure, 1.5), measure).toBe(true);
    }
});

test('each measure has one name, in the order of the crate', () => {
    expect(MEASURES).toEqual(['bytes', 'utf16', 'chars', 'graphemes']);
    expect(Object.isFrozen(MEASURES)).toBe(true);
});

test('a text is written with the line end of its first line', () => {
    for (const ends of ['all', 'newline'] as const) {
        expect(firstEnd('a\nb\r\n', ends)).toBe('lf');
        expect(firstEnd('a\r\nb\n', ends)).toBe('crlf');
        expect(firstEnd('a', ends)).toBeUndefined();
    }
    expect([firstEnd('a\rb\r\n'), firstEnd('a\rb\r\n', 'newline')]).toEqual(['cr', 'crlf']);
    expect([firstEnd('a\r', 'all'), firstEnd('a\r', 'newline')]).toEqual(['cr', undefined]);
    expect(LINE_ENDS).toEqual({ lf: '\n', crlf: '\r\n', cr: '\r' });
});

test('what is taken out of a text leaves the rest as it was', () => {
    for (const ends of ['all', 'newline'] as const) {
        expect(without('a\nb\nc\n', [[2, 4]], ends)).toBe('a\nc\n');
        expect(
            without(
                'a\nb\nc\n',
                [
                    [0, 2],
                    [4, 6],
                ],
                ends,
            ),
        ).toBe('b\n');
        expect(without('a\nb\nc', [[0, 2]], ends)).toBe('b\nc');
        expect([without('abc', [], ends), without('a\nb', [], ends)]).toEqual(['abc', 'a\nb']);
        expect(without('', [], ends)).toBe('');
        // A part of a line, and a range that holds nothing.
        expect(without('a\nbc', [[2, 3]], ends)).toBe('a\nc');
        expect(without('a\nb\n', [[2, 2]], ends)).toBe('a\nb\n');
    }
});

test('a last line with no line end takes the line end before what is left', () => {
    for (const ends of ['all', 'newline'] as const) {
        expect(
            without(
                'b\na\na',
                [
                    [2, 4],
                    [4, 5],
                ],
                ends,
            ),
        ).toBe('b');
        expect(without('a\r\nb', [[3, 4]], ends)).toBe('a');
        expect(without('b', [[0, 1]], ends)).toBe('');
        // Only the one line end, and only at the end of what is left.
        expect(without('a\n\nb', [[3, 4]], ends)).toBe('a\n');
        expect(without('\na\nb', [[3, 4]], ends)).toBe('\na');
    }
});

test('a text that ends in a line end keeps the one before what is taken', () => {
    for (const ends of ['all', 'newline'] as const) {
        expect(without('a\nb\n', [[2, 4]], ends)).toBe('a\n');
        expect(without('a\r\nb\r\n', [[3, 6]], ends)).toBe('a\r\n');
        expect(without('a\n', [[0, 2]], ends)).toBe('');
    }
});

test('a lone `\\r` is a line end taken with a last line only where it ends lines', () => {
    expect([without('a\rb', [[2, 3]]), without('a\rb', [[2, 3]], 'newline')]).toEqual(['a', 'a\r']);
    expect([without('a\rb\r', [[2, 4]]), without('a\rb\r', [[2, 4]], 'newline')]).toEqual([
        'a\r',
        'a\r',
    ]);
    expect(without('a\n\rb', [[3, 4]], 'all')).toBe('a\n');
    expect(without('a\n\rb', [[3, 4]], 'newline')).toBe('a\n\r');
});

test('ranges are in bytes of UTF-8, and those that overlap are taken out as one', () => {
    expect(
        without('aé€😀b', [
            [1, 3],
            [6, 10],
        ]),
    ).toBe('a€b');
    expect(
        without('abcdef', [
            [0, 4],
            [1, 2],
        ]),
    ).toBe('ef');
    expect(
        without('abcdef', [
            [1, 3],
            [3, 5],
        ]),
    ).toBe('af');
});

test('a range that names no part of the text is refused, and nothing is taken', () => {
    // `é` is the bytes 1 and 2.
    const text = 'a\u00e9\nb';
    for (const [ranges, kind, message] of [
        [[[2, 1]], 'out_of_order', 'byte 1 comes before byte 2, which it follows'],
        [
            [
                [3, 5],
                [0, 1],
            ],
            'out_of_order',
            'byte 0 comes before byte 3, which it follows',
        ],
        [[[0, 6]], 'past_end', 'byte 6 is past the end of a text of 5 bytes'],
        [
            [
                [0, 1],
                [6, 7],
            ],
            'past_end',
            'byte 7 is past the end of a text of 5 bytes',
        ],
        [[[2, 4]], 'inside_character', 'the place is inside the character at byte 1'],
        [[[0, 2]], 'inside_character', 'the place is inside the character at byte 1'],
    ] as const) {
        expect(() => without(text, ranges), JSON.stringify(ranges)).toThrow(
            expect.objectContaining({ name: 'LinesError', kind, message }),
        );
    }
    expect(
        without(text, [
            [0, 1],
            [1, 3],
            [3, 5],
        ]),
    ).toBe('');
    expect(without(text, [[5, 5]])).toBe(text);
    expect(
        without(text, [
            [1, 3],
            [1, 3],
        ]),
    ).toBe('a\nb');
});
