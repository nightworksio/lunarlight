import { utf8 } from '@nightworksio/lunarlight-bytes';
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
