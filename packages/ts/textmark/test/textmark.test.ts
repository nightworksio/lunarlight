// What the vectors do not hold a marked text to in this package alone: its tables against the Rust
// crate's, what a page and a program do to a text on its way, and strings Rust has none of.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { MOST_NAME, NotMarked, mark, markEach, read } from '../src/index.ts';

/** The names `text` holds, each with what it is around and whether its end is there. */
function names(text: string): (readonly [string, string, boolean])[] {
    return read(text).marks.map(({ name, said, whole }) => [name, said, whole]);
}

/** The refusal `asked` throws, which nothing else may be. */
function refusal(asked: () => unknown): NotMarked {
    try {
        asked();
    } catch (error) {
        if (error instanceof NotMarked) {
            return error;
        }
        throw error;
    }
    throw new Error('nothing was refused');
}

test('the bound and what a refusal says are the crate’s', () => {
    const held = tables('textmark');
    expect(MOST_NAME).toBe(held['MOST_NAME']);
    const refusals = [
        refusal(() => mark('a', '')),
        refusal(() => mark('a', 'n'.repeat(MOST_NAME + 1))),
        refusal(() => markEach('a', 'n', [[1, 0]])),
    ];
    const said = Object.fromEntries(refusals.map(({ kind, message }) => [kind, message]));
    expect(said).toEqual(held['ERRORS']);
    expect(refusals.map(({ name }) => name)).toEqual(['NotMarked', 'NotMarked', 'NotMarked']);
    const broken = [
        mark('a', 'n').slice(0, 7),
        mark('a', 'nn').replace('\u{E006E}', ''),
        mark('a', 'n').slice(16),
    ];
    expect(broken.map((text) => read(text).faults[0]?.kind)).toEqual(held['FAULT_KINDS']);
});

test('a marked text is itself after what a page and a program do to it', () => {
    const text = `Hello ${mark('Ana', 'who')} & <b>`;
    const marked = mark(text, 'auth.hello');
    const expected = [
        ['auth.hello', 'Hello Ana & <b>', true],
        ['who', 'Ana', true],
    ];
    expect(names(marked)).toEqual(expected);
    for (const form of ['NFC', 'NFD', 'NFKC', 'NFKD']) {
        expect(marked.normalize(form)).toBe(marked);
    }
    expect(` ${marked}\n`.trim()).toBe(marked);
    expect(JSON.parse(JSON.stringify(marked))).toBe(marked);
    expect(decodeURIComponent(encodeURIComponent(marked))).toBe(marked);
    expect(names(marked.toUpperCase()).map(([name]) => name)).toEqual(['auth.hello', 'who']);
    expect(names(marked.toLowerCase()).map(([name]) => name)).toEqual(['auth.hello', 'who']);
    const escaped = marked.replaceAll('&', '&amp;').replaceAll('<', '&lt;');
    expect(names(escaped)[0]?.[1]).toBe('Hello Ana &amp; &lt;b>');
    // The joiner alone may be dropped, by a filter that knows it and not the tags.
    expect(names(marked.replaceAll('\u200C', ''))).toEqual(expected);
});

test('a marked text is longer by what the crate says, and one grapheme', () => {
    const graphemes = new Intl.Segmenter('en', { granularity: 'grapheme' });
    const count = (text: string): number => Array.from(graphemes.segment(text)).length;
    for (const name of ['a', 'auth.failed']) {
        const marked = mark('Hello', name);
        expect(marked.length - 'Hello'.length).toBe(2 * name.length + 26);
        expect(count(marked)).toBe(count('Hello') + 1);
        expect(count(`Say: ${marked}!`)).toBe(count('Say: Hello!'));
    }
});

test('half a character is read as U+FFFD, in a text and in a name', () => {
    expect(names(mark('a\uD800', 'n\uDC00'))).toEqual([['n\uFFFD', 'a\uFFFD', true]]);
    expect(names(markEach('\uD800b', 'n', [[0, 3]]))).toEqual([['n', '\uFFFD', true]]);
    expect(read('\uD800')).toEqual({ plain: '\uFFFD', marks: [], faults: [] });
    // Two units of each half are three bytes of UTF-8.
    expect(mark('a', '\uD800'.repeat(1365)).length).toBeGreaterThan(1);
    expect(refusal(() => mark('a', '\uD800'.repeat(1366))).kind).toBe('name_too_long');
});

test('a place that is no whole number is refused', () => {
    for (const part of [
        [0, 0.5],
        [0.5, 1],
        [Number.NaN, 1],
        [0, Number.NaN],
        [-1, 1],
    ] as const) {
        expect(refusal(() => markEach('ab', 'n', [part])).kind).toBe('part_out_of_place');
    }
});

test('a text of many markers is read in one pass', () => {
    const many = Array.from({ length: 20_000 }, (_, at) => mark('', String(at)));
    // The end of a name of `n` digits is the last 13 units of its two markers.
    const starts = many.map((both) => both.slice(0, -13)).join('');
    const ends = many.map((both) => both.slice(-13)).join('');
    const { marks, faults, plain } = read(`${starts}a${ends}`);
    expect([marks.length, faults.length, plain]).toEqual([20_000, 0, 'a']);
    expect(marks.every(({ whole }) => whole)).toBe(true);
});
