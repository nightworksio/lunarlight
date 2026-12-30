// The tables are the crate's files, of the one version of Unicode, and each reader answers as the
// table says at each end of every run and beside it: what the engine's own `\p{…}` would answer by
// the Unicode it was built with is asked of none of them.
import { expect, test } from 'vitest';

import { source, tables } from '../../tools/files.ts';
import {
    ALPHABETIC,
    breakOf,
    capitalsOf,
    columns,
    GRAPHEMES,
    IDNA,
    isAlphabetic,
    isAlphanumeric,
    isLowercase,
    isMark,
    isNumeric,
    isWordCharacter,
    LOWERCASE,
    MARKS,
    NUMERIC,
    SMALL_LETTERS,
    smallLetter,
    UNICODE,
    UTS46,
    WIDTH,
    WORD,
} from '../src/index.ts';

/** The runs of each line of `table` that `name` opens, read apart from the package's reader. */
function runs(table: string, name: string): [number, number][] {
    return table
        .split('\n')
        .filter((line) => line.startsWith(`${name} `))
        .flatMap((line) => line.slice(name.length + 1).split(' '))
        .map((word) => {
            const [first = '', last = first] = String(word.split('=')[0]).split('-');
            return [Number.parseInt(first, 16), Number.parseInt(last, 16)];
        });
}

/** The code points at each end of each run of `held` and one beyond each end. */
function edges(held: readonly (readonly [number, number])[]): number[] {
    return held
        .flatMap(([first, last]) => [first - 1, first, last, last + 1])
        .filter((code) => code >= 0 && code <= 0x10ffff);
}

/** Whether a run of `held` holds `code`, each run asked in turn. */
function within(held: readonly (readonly [number, number])[], code: number): boolean {
    return held.some(([first, last]) => first <= code && code <= last);
}

test("each table is the crate's file, of the one version of Unicode", () => {
    expect(tables('unicode')).toEqual({ UNICODE });
    for (const [name, copy] of [
        ['alphabetic', ALPHABETIC],
        ['lowercase', LOWERCASE],
        ['numeric', NUMERIC],
        ['marks', MARKS],
        ['word', WORD],
        ['small-letters', SMALL_LETTERS],
        ['graphemes', GRAPHEMES],
        ['width', WIDTH],
        ['idna', IDNA],
        ['uts46', UTS46],
    ] as const) {
        expect(copy, name).toBe(source(`crates/lunarlight-unicode/data/${name}.txt`));
        expect(copy.split('\n')[0], name).toBe(`${name} unicode ${UNICODE}`);
    }
    expect(UTS46.split('\n').map((line) => line.split(' ', 1)[0])).toEqual([
        'uts46',
        'valid',
        'ignored',
        'deviation',
        'mapped',
        '',
    ]);
});

test('a class holds each character of its table and none beside it', () => {
    for (const [table, name, asked, count] of [
        [ALPHABETIC, 'Alphabetic', isAlphabetic, 761],
        [LOWERCASE, 'Lowercase', isLowercase, 677],
        [NUMERIC, 'N', isNumeric, 146],
        [MARKS, 'mark', isMark, 327],
        [WORD, 'part', isWordCharacter, 840],
    ] as const) {
        const held = runs(table, name);
        expect(held, name).toHaveLength(count);
        for (const code of edges(held)) {
            expect(asked(code), `${name} ${code.toString(16)}`).toBe(within(held, code));
        }
    }
    const letters = runs(ALPHABETIC, 'Alphabetic');
    const numbers = runs(NUMERIC, 'N');
    for (const code of [...edges(letters), ...edges(numbers)]) {
        expect(isAlphanumeric(code), code.toString(16)).toBe(
            within(letters, code) || within(numbers, code),
        );
    }
    expect([0xe9, 0x540d, 0x2167].map(isAlphabetic)).toEqual([true, true, true]);
    expect([0x39, 0x301, 0x10ffff, -1].map(isAlphabetic)).toEqual([false, false, false, false]);
    expect([0x39, 0x661, 0xbd].map(isNumeric)).toEqual([true, true, true]);
    expect([0x61, 0x4e00].map(isNumeric)).toEqual([false, false]);
    expect([0xe9, 0xdf].map(isLowercase)).toEqual([true, true]);
    expect([0xc9, 0x540d].map(isLowercase)).toEqual([false, false]);
    expect([0x301, 0x20d0, 0x93e].map(isMark)).toEqual([true, true, true]);
    expect([0x61, 0xe9, 0x200d].map(isMark)).toEqual([false, false, false]);
    expect([0xe9, 0x301, 0x39, 0x5f, 0xad].map(isWordCharacter)).toEqual([
        true,
        true,
        true,
        true,
        true,
    ]);
    expect([0x2d, 0x200b, 0x20].map(isWordCharacter)).toEqual([false, false, false]);
});

test("a capital's small letter is its run's, counted on from the first", () => {
    const capitals = capitalsOf(SMALL_LETTERS);
    expect(capitals).toHaveLength(runs(SMALL_LETTERS, 'small').length);
    for (const [first, last, small] of capitals) {
        for (const code of [first - 1, first, last, last + 1]) {
            const run = capitals.find(([from, to]) => from <= code && code <= to);
            expect(smallLetter(code), code.toString(16)).toBe(
                run === undefined ? undefined : run[2] + code - run[0],
            );
        }
        expect(smallLetter(last), last.toString(16)).toBe(small + last - first);
    }
    expect([0x41, 0x5a, 0xc9, 0x42f, 0x1c5].map(smallLetter)).toEqual([
        0x61, 0x7a, 0xe9, 0x44f, 0x1c6,
    ]);
    expect([0x61, 0x31, 0x130, 0xdf, 0x10ffff].map(smallLetter)).toEqual([
        undefined,
        undefined,
        undefined,
        undefined,
        undefined,
    ]);
});

test('a word of the small letters that is no run is left out', () => {
    expect(
        capitalsOf('small-letters unicode 1\nsmall 41-42=61 43 x=1 44=y 45=46=47 48=49\n'),
    ).toEqual([
        [0x41, 0x42, 0x61],
        [0x48, 0x48, 0x49],
    ]);
    expect(capitalsOf('small-letters unicode 1\n')).toEqual([]);
});

test('a character takes the columns of the line that holds it, and one on neither', () => {
    const none = runs(WIDTH, 'none');
    const wide = runs(WIDTH, 'wide');
    for (const code of [...edges(none), ...edges(wide)]) {
        // A surrogate is no character a text holds, and U+FE0F draws a cluster as an emoji.
        const expected = within(none, code) ? 0 : within(wide, code) ? 2 : 1;
        if ((code < 0xd800 || code > 0xdfff) && code !== 0xfe0f) {
            expect(columns(String.fromCodePoint(code)), code.toString(16)).toBe(expected);
        }
    }
});

test('a character is of the line of the clusters that holds it, or of none', () => {
    const lines = GRAPHEMES.split('\n')
        .slice(1, -1)
        .map((line) => String(line.split(' ', 1)[0]));
    expect(lines).toEqual([
        'CR',
        'LF',
        'Control',
        'Extend',
        'Linker',
        'Extend_Alone',
        'ZWJ',
        'Regional_Indicator',
        'Prepend',
        'SpacingMark',
        'L',
        'V',
        'T',
        'Syllable',
        'Consonant',
        'Extended_Pictographic',
    ]);
    const all = lines.map((name) => [name, runs(GRAPHEMES, name)] as const);
    for (const [name, held] of all) {
        for (const code of edges(held)) {
            const found = breakOf(code);
            const kind = name === 'Syllable' ? ['LV', 'LVT'] : [name];
            const on = all.find(([, other]) => within(other, code));
            expect(kind.includes(found), `${name} ${code.toString(16)}`).toBe(within(held, code));
            expect(found === 'Other', code.toString(16)).toBe(on === undefined);
        }
    }
});
