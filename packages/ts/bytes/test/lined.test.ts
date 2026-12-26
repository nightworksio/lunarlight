// What an editor of a file of lines asks of its text: a byte's place, the line end a file keeps, a
// line's indentation, and a text with some of it taken out.
import { expect, test } from 'vitest';

import {
    byteRanges,
    bytesBefore,
    columnOf,
    indentAt,
    lineEnd,
    pairs,
    placed,
    taken,
    utf8,
    withSetting,
} from '../src/index.ts';

test('a byte is placed on the line the `\\n`s before it make, in its column from 1', () => {
    const text = utf8('ab\ncd\n');
    expect(placed(text, 0)).toEqual({ at: 0, line: 1, column: 1 });
    expect(placed(text, 2)).toEqual({ at: 2, line: 1, column: 3 });
    // The byte after a `\n` starts the next line, and the `\n` itself ends its own.
    expect(placed(text, 3)).toEqual({ at: 3, line: 2, column: 1 });
    expect(placed(text, 4)).toEqual({ at: 4, line: 2, column: 2 });
    expect(placed(text, 6)).toEqual({ at: 6, line: 3, column: 1 });
    // A `\r` ends no line here, and is a character of its own.
    expect(placed(utf8('a\rb'), 2)).toEqual({ at: 2, line: 1, column: 3 });
    expect(placed(utf8(''), 0)).toEqual({ at: 0, line: 1, column: 1 });
});

test('a place holds the bound that was passed only where one was', () => {
    expect(placed(utf8('abc'), 2, 2)).toEqual({ at: 2, line: 1, column: 3, limit: 2 });
    expect(placed(utf8('abc'), 2, 0)).toEqual({ at: 2, line: 1, column: 3, limit: 0 });
    expect('limit' in placed(utf8('abc'), 2)).toBe(false);
});

test('a column counts characters, and a byte inside one is that character’s', () => {
    const text = utf8('é€x\nyé');
    // `é` is two bytes and `€` three: the byte after each is one column on.
    expect([0, 2, 5, 6].map((at) => columnOf(text, at, false))).toEqual([1, 2, 3, 4]);
    expect([1, 3, 4].map((at) => columnOf(text, at, false))).toEqual([1, 2, 2]);
    expect([7, 8, 9, 10].map((at) => columnOf(text, at, false))).toEqual([1, 2, 2, 3]);
    // A byte past the end is where the text ends.
    expect(columnOf(text, 99, false)).toBe(3);
    expect(columnOf(utf8(''), 5, true)).toBe(1);
});

test('a lone `\\r` ends a line only where every line end is asked for', () => {
    const text = utf8('a\rbc\r\nd');
    expect([columnOf(text, 3, false), columnOf(text, 3, true)]).toEqual([4, 2]);
    // The `\n` of a `\r\n` is on the line it ends, after its `\r`, under either count.
    expect([columnOf(text, 5, false), columnOf(text, 5, true)]).toEqual([6, 4]);
    expect([columnOf(text, 6, false), columnOf(text, 6, true)]).toEqual([1, 1]);
    // A `\r` that starts the text ends the empty line before it.
    expect([columnOf(utf8('\rx'), 1, false), columnOf(utf8('\rx'), 1, true)]).toEqual([2, 1]);
});

test('the bytes before a place in a string are those of its UTF-8', () => {
    expect([bytesBefore('aé€b', 0), bytesBefore('aé€b', 1), bytesBefore('aé€b', 2)]).toEqual([
        0, 1, 3,
    ]);
    expect([bytesBefore('aé€b', 3), bytesBefore('aé€b', 4), bytesBefore('aé€b', 9)]).toEqual([
        6, 7, 7,
    ]);
});

test('ranges of a string are the ranges of its UTF-8', () => {
    // `é` is two bytes, `€` three and `😀` four, which is two units.
    expect(
        byteRanges('aé€b😀c', [
            [0, 2],
            [2, 3],
            [4, 7],
        ]),
    ).toEqual([
        [0, 3],
        [3, 6],
        [7, 12],
    ]);
    // One may start where another does, overlap it or hold nothing.
    expect(
        byteRanges('é€éé', [
            [1, 4],
            [1, 2],
            [3, 3],
        ]),
    ).toEqual([
        [2, 9],
        [2, 5],
        [7, 7],
    ]);
    expect(byteRanges('é', [])).toEqual([]);
});

test('the first line end is the one a text keeps', () => {
    expect([lineEnd('\r\nx'), lineEnd('\nx'), lineEnd('x\r\n'), lineEnd('x')]).toEqual([
        '\r\n',
        '\n',
        '\r\n',
        '\n',
    ]);
    // The first line's, whatever the lines after it end with, and a lone `\r` is none.
    expect([lineEnd('a\nb\r\n'), lineEnd('a\r\nb\n'), lineEnd('a\rb'), lineEnd('')]).toEqual([
        '\n',
        '\r\n',
        '\n',
        '\n',
    ]);
    // A lone `\r` ends no line, and the one before a `\n` is its end's.
    expect([lineEnd('a\rb\n'), lineEnd('a\rb\r\n'), lineEnd('a\r')]).toEqual(['\n', '\r\n', '\n']);
});

test('a line is indented by the spaces and tabs it starts with', () => {
    expect(indentAt('a\n \t b', 2)).toBe(' \t ');
    expect(indentAt('a\n \t b', 3)).toBe('\t ');
    expect([indentAt('ab', 0), indentAt('  ', 0), indentAt(' a', 2), indentAt(' \na', 0)]).toEqual([
        '',
        '  ',
        '',
        ' ',
    ]);
});

test('what is taken out keeps the line end before what is left', () => {
    expect(taken('a\nb\nc', [[2, 4]])).toBe('a\nc');
    expect(taken('a\nb\nc', [[4, 5]])).toBe('a\nb');
    expect(taken('a\r\nb', [[3, 4]])).toBe('a');
    expect(
        taken('abcdef', [
            [0, 4],
            [1, 2],
        ]),
    ).toBe('ef');
    expect(taken('abc', [])).toBe('abc');
    expect(taken('a\nb', [[2, 3]])).toBe('a');
    expect(taken('b', [[0, 1]])).toBe('');
    // The line end that goes is the one before what is left, past every line taken out.
    const adjacent: [number, number][] = [
        [4, 8],
        [8, 11],
    ];
    expect(taken('B=1\nA=2\nA=3', adjacent)).toBe('B=1');
    const apart: [number, number][] = [
        [0, 4],
        [8, 11],
    ];
    expect(taken('A=1\nB=2\nA=3', apart)).toBe('B=2');
});

test('a text that ends in a line end keeps the one before what was taken', () => {
    // The last range ends the text, which ends in a line end of its own: nothing more goes.
    expect(taken('a\nb\n', [[2, 4]])).toBe('a\n');
    // A range that stops short of the end leaves the line end before it.
    expect(taken('a\nbc', [[2, 3]])).toBe('a\nc');
    // Only the one line end before what was taken goes, and only at the end of what is left.
    expect(taken('a\n\nb', [[3, 4]])).toBe('a\n');
    expect(taken('\na\nb', [[3, 4]])).toBe('\na');
});

test('the pairs a value hands out are copies of its own', () => {
    const held: readonly (readonly [string, number])[] = [
        ['a', 1],
        ['b', 2],
    ];
    const copy = pairs(held);
    expect(copy).toEqual([
        ['a', 1],
        ['b', 2],
    ]);
    expect(copy).not.toBe(held);
    expect(copy[0]).not.toBe(held[0]);
    copy[0]?.push(3);
    expect(held[0]).toEqual(['a', 1]);
});

test('a message names its setting after its place, or before what it says', () => {
    const said = (message: string, line: number | undefined, path?: readonly string[]): string =>
        withSetting({ message, line, path });
    expect(said('line 3, column 5: wrong', 3, ['server', 'port'])).toBe(
        'line 3, column 5, setting server.port: wrong',
    );
    expect(said('wrong: very', undefined, ['a'])).toBe('setting a: wrong: very');
    // The place ends at the first `: `, whatever the sentence after it holds.
    expect(said('line 1, column 2: a: b', 1, ['x'])).toBe('line 1, column 2, setting x: a: b');
    expect(said('wrong', undefined)).toBe('wrong');
    expect(said('line 1, column 1: wrong', 1)).toBe('line 1, column 1: wrong');
});

test('a step is written as a dotted path reads it back', () => {
    const refusal = { message: 'm', line: undefined, path: ['a.b.c', String.raw`d\e`, 'f'] };
    expect(withSetting(refusal)).toBe(String.raw`setting a\.b\.c.d\\e.f: m`);
});
