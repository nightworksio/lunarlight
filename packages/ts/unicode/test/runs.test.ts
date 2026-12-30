// A table's sets are read as the crate reads them: a run is one code point or two, in hexadecimal
// and nothing else, a line is read where its name opens it, and a character is of the kind of the
// line that holds it, whatever the lines' order.
import { expect, test } from 'vitest';

import { after, ALPHABETIC, Kinds, pointOf, Runs, runOf, wordsOf } from '../src/index.ts';

test('a run is two code points or one, in hexadecimal', () => {
    expect(
        ['300-36f', '9bc', '9BC', 'mark', '300-', '-36f', '', '1-2-3', 'zz1', '1zz', '-'].map(
            runOf,
        ),
    ).toEqual([
        [0x300, 0x36f],
        [0x9bc, 0x9bc],
        [0x9bc, 0x9bc],
        undefined,
        undefined,
        undefined,
        undefined,
        undefined,
        undefined,
        undefined,
        undefined,
    ]);
    expect(['10ffff', 'g', '', ' 1', '+1'].map(pointOf)).toEqual([
        0x10ffff,
        undefined,
        undefined,
        undefined,
        undefined,
    ]);
});

test('a word that is no run is left out', () => {
    expect(Runs.read(['x', '10-y', '20', '30-31', '']).runs()).toEqual([
        [0x20, 0x20],
        [0x30, 0x31],
    ]);
    expect(Runs.none().runs()).toEqual([]);
});

test("a set holds each run's ends and nothing beside them", () => {
    const set = Runs.read(['20', '30-31', '33-40']);
    expect([0x20, 0x30, 0x31, 0x33, 0x34, 0x40].map((code) => set.has(code))).toEqual([
        true,
        true,
        true,
        true,
        true,
        true,
    ]);
    expect([0, 0x1f, 0x21, 0x2f, 0x32, 0x41, 0x10ffff].map((code) => set.has(code))).toEqual([
        false,
        false,
        false,
        false,
        false,
        false,
        false,
    ]);
    expect(Runs.none().has(0x20)).toBe(false);
});

test('only the line a name opens is read', () => {
    const written = 'marks unicode 1.0.0\nother 1 2\nmarker 7\nmark 31-32 x 35\nmark\n';
    expect(wordsOf(written, 'mark')).toEqual(['31-32', 'x', '35']);
    expect(Runs.line(written, 'mark').runs()).toEqual([
        [0x31, 0x32],
        [0x35, 0x35],
    ]);
    expect(Runs.line(written, 'other').runs()).toEqual([
        [1, 1],
        [2, 2],
    ]);
    expect(Runs.line(written, 'marke').runs()).toEqual([]);
    expect(Runs.line(written, 'none').runs()).toEqual([]);
});

test('a character is of the kind of the line that holds it, whatever the lines order', () => {
    const written = 'kinds unicode 1.0.0\nlate 41-5a 7b\nearly 30-39 5b\nnone\nother 21\n';
    const kinds = Kinds.lines(written, [
        ['late', 'l'],
        ['early', 'e'],
        ['none', 'n'],
    ]);
    const asked: readonly (readonly [number, string | undefined])[] = [
        [0x30, 'e'],
        [0x39, 'e'],
        [0x41, 'l'],
        [0x4d, 'l'],
        [0x5a, 'l'],
        [0x5b, 'e'],
        [0x7b, 'l'],
        [0, undefined],
        [0x2f, undefined],
        [0x3a, undefined],
        [0x40, undefined],
        [0x5c, undefined],
        [0x7a, undefined],
        [0x7c, undefined],
        [0x21, undefined],
        [0x10ffff, undefined],
    ];
    for (const [code, kind] of asked) {
        expect(kinds.of(code), code.toString(16)).toBe(kind);
    }
    expect(Kinds.lines(written, []).of(0x30)).toBeUndefined();
});

test('the search of runs finds the first that ends at a code point or after it', () => {
    const runs: readonly (readonly [number, number, string])[] = [
        [0x20, 0x20, 'a'],
        [0x30, 0x31, 'b'],
        [0x33, 0x40, 'c'],
    ];
    expect(
        [0, 0x20, 0x21, 0x30, 0x31, 0x32, 0x33, 0x40, 0x41].map((code) => after(runs, code)),
    ).toEqual([0, 0, 1, 1, 1, 2, 2, 2, 3]);
    expect(after([], 0x20)).toBe(0);
});

test('a table read holds its runs, each whole', () => {
    const letters = Runs.line(ALPHABETIC, 'Alphabetic');
    expect(letters.runs()[0]).toEqual([0x41, 0x5a]);
    expect(letters.runs().every((run) => run.length === 2 && run[0] <= run[1])).toBe(true);
    expect([0x41, 0x5a, 0x61, 0x5d0].map((code) => letters.has(code))).toEqual([
        true,
        true,
        true,
        true,
    ]);
    expect([0x40, 0x5b, 0x30].map((code) => letters.has(code))).toEqual([false, false, false]);
});
