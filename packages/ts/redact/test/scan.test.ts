import { expect, test } from 'vitest';

import { plainWord, quoted, quoting } from '../src/scan.ts';
import { utf8 } from './texts.ts';

test('a string is closed as it was opened', () => {
    const code = { backtick: true };
    const open = { apostrophe: true };
    for (const [text, around, value] of [
        ['"""a"b""c"""d"', {}, 'a"b""c'],
        ["'''a'b'''", {}, "a'b"],
        ['"""a\\""""b', {}, 'a\\"'],
        ['"""a', {}, 'a'],
        ['""""""', {}, undefined],
        // Two of an apostrophe are one, but where one before them is open.
        ["'a''b' c", {}, "a''b"],
        ["'a'''b' c", {}, "a''"],
        ["'a''b' c", open, 'a'],
        ['"a""b"', {}, 'a'],
        [String.raw`\'a\'\'b`, {}, 'a'],
        // A backtick is a quote of code alone.
        ['`a`b', {}, undefined],
        ['`a`b', code, 'a'],
        ['```a`b', code, undefined],
    ] as const) {
        const range = quoted(utf8(text), 0, around);
        expect(range && text.slice(...range), text).toBe(value);
    }
});

test('a word is plain where a shell, and whoever does not know one, read it alike', () => {
    for (const [text, end] of [
        ['', 0],
        [' a', 0],
        ['a b', 1],
        ['a;b)|c d', 6],
        ['"a b" c', 5],
        ["'a $(b) `c`' d", 12],
        ['"a", b', 3],
        ['"a"]}, b', 3],
        ['"a"', 3],
        ['"a";b', 3],
        ['"a")b', 3],
        ['$TOKEN b', 6],
        ['${TOKEN} b', 8],
        ['"$TOKEN" b', 8],
        // Each of these is more than that, or may be.
        ['a"b', undefined],
        ["a'", undefined],
        [String.raw`a\ b`, undefined],
        ['a`b`', undefined],
        ['a$b', undefined],
        ['$(a)', undefined],
        ['$', undefined],
        ['${a', undefined],
        ['${}', undefined],
        ['$a-b', undefined],
        ['"a', undefined],
        ['"a"b', undefined],
        // A shell reads on through each of these.
        ['"a",b', undefined],
        ['"a"]b', undefined],
        ['"a"},]b', undefined],
        ['"a"],|b', undefined],
        [String.raw`"a\"" b`, undefined],
        [String.raw`'a\' b`, undefined],
        ['"$(a)"', undefined],
        ['"a `b`"', undefined],
        ['$"a"', undefined],
    ] as const) {
        expect(plainWord(utf8(text), 0), text).toBe(end);
    }
});

test('a quote that is open at the end of a line is told from its start', () => {
    const [double, single] = [0x22, 0x27];
    for (const [line, open, isShort, left] of [
        ['a', undefined, false, undefined],
        ['a "b', undefined, false, double],
        ['a "b" \'c', undefined, false, single],
        ['a"', double, false, undefined],
        ["a'", double, false, double],
        [String.raw`a\" b`, double, false, double],
        [String.raw`a\\" b`, double, false, undefined],
        // A backslash between single quotes is one that escapes, or is none.
        [String.raw`a\' b`, single, false, single],
        [String.raw`a\' b`, single, true, undefined],
    ] as const) {
        expect(quoting(utf8(line), open, isShort), line).toBe(left);
    }
});
