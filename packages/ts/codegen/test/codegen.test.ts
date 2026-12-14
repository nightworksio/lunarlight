import { runInNewContext } from 'node:vm';

import { expect, test } from 'vitest';

import {
    cased,
    HalfCharacter,
    identifier,
    indentOf,
    isReserved,
    LANGUAGES,
    literal,
    PLACES,
    reserved,
    words,
    Writer,
} from '../src/index.ts';

/** A small, fixed source of numbers, so that a failure is found again. */
function random(seed: number): (bound: number) => number {
    let state = seed;
    return (bound) => {
        state = (Math.imul(state, 1_103_515_245) + 12_345) >>> 0;
        return state % bound;
    };
}

/** A text of up to eight of `pieces`. */
function text(below: (bound: number) => number, pieces: readonly string[]): string {
    let made = '';
    for (let length = below(9); length > 0; length--) {
        made += pieces[below(pieces.length)] ?? '';
    }
    return made;
}

const PIECES = [
    'a',
    'Z',
    ' ',
    '"',
    "'",
    '\\',
    '$',
    '{',
    '}',
    '#',
    '`',
    '${',
    '*/',
    '\n',
    '\r',
    '\t',
    '\0',
    '0',
    '7',
    'x',
    'u',
    '\u{1b}',
    '\u{7f}',
    '\u{85}',
    '\u{a0}',
    '\u{ad}',
    '\u{2028}',
    '\u{2029}',
    '\u{202e}',
    '\u{200b}',
    '\u{feff}',
    '\u{e9}',
    '\u{1f600}',
    '\u{e0041}',
];

/** What JavaScript reads `written`, one literal, as: its own parser is the judge. */
function read(written: string): unknown {
    return runInNewContext(`'use strict'; ${written}`);
}

test('a TypeScript literal reads back in JavaScript as its text', () => {
    const below = random(0x5afe);
    for (let tried = 0; tried < 2_000; tried++) {
        const said = text(below, PIECES);
        for (const quote of ['single', 'double'] as const) {
            for (const ascii of [false, true]) {
                const written = literal('typescript', said, { quote, ascii });
                expect(read(written), written).toBe(said);
                expect(written).not.toMatch(/[\0-\x08\x0b-\x1f\x7f-\x9f\u{2028}\u{2029}\u{202e}]/u);
            }
        }
    }
});

test('a TypeScript comment or doc never ends early', () => {
    const below = random(0xc0de);
    for (let tried = 0; tried < 500; tried++) {
        const said = text(below, PIECES);
        const written = new Writer('typescript').comment(said).doc(said).moduleDoc(said).text;
        expect(read(`${written}1`), written).toBe(1);
    }
});

test('a text that holds half of a character is refused', () => {
    const half = 'a\ud800b';
    expect(() => literal('rust', half)).toThrow(HalfCharacter);
    expect(() => new Writer('python').doc(half)).toThrow(HalfCharacter);
    expect(() => new Writer('php').comment(half)).toThrow(
        'the text holds half of a character, a surrogate without its pair',
    );
    expect(words(half)).toEqual(['a', 'b']);
    expect(identifier('rust', '\udc00', 'snake', 'variable')).toBeUndefined();
});

test('an indent is 0 to 255 spaces or a tab', () => {
    expect(new Writer('rust', 0).indent().line('a').text).toBe('a\n');
    expect(new Writer('rust', 255).indent().line('a').text).toBe(' '.repeat(255) + 'a\n');
    expect(new Writer('rust', 'tab').indent().line('a').text).toBe('\ta\n');
    for (const spaces of [-1, 256, 1.5, Number.NaN]) {
        expect(() => new Writer('rust', spaces)).toThrow(
            `an indent is 0 to 255 spaces, not ${String(spaces)}`,
        );
    }
    expect(LANGUAGES.map(indentOf)).toEqual([4, 4, 4, 2]);
});

test('a writer says how deep it is', () => {
    const writer = new Writer('rust');
    expect(writer.dedent().depth).toBe(0);
    expect(writer.indent().open('{').depth).toBe(2);
    expect(writer.close('}').depth).toBe(1);
    expect(writer.text).toBe('    {\n    }\n');
});

test('each reserved list is in the order of its bytes and names a word once', () => {
    const counts: Record<string, readonly number[]> = {
        php: [79, 1, 96, 1],
        python: [36, 36, 36, 36],
        rust: [53, 53, 53, 53],
        typescript: [48, 3, 58, 48],
    };
    for (const language of LANGUAGES) {
        for (const [at, place] of PLACES.entries()) {
            const listed = reserved(language, place);
            expect(listed).toEqual([...listed].sort((one, other) => (one < other ? -1 : 1)));
            expect(new Set(listed).size).toBe(listed.length);
            expect(listed.length, `${language} ${place}`).toBe(counts[language]?.[at]);
        }
    }
});

test("PHP's keywords are read in any case of ASCII alone", () => {
    expect(isReserved('php', 'BREAK', 'type')).toBe(true);
    // A Kelvin sign is a `k` to JavaScript's lower case, and no letter of ASCII.
    expect(isReserved('php', 'brea\u212a', 'type')).toBe(false);
    expect(isReserved('rust', 'Type', 'type')).toBe(false);
});

test('a snake-cased name splits back into its words', () => {
    const below = random(0x0c0d);
    const pieces = [
        'a',
        'B',
        'c',
        'D',
        '1',
        '2',
        '_',
        '-',
        ' ',
        '.',
        '\u{e9}',
        'HTTP',
        'Server',
        'id',
    ];
    for (let tried = 0; tried < 2_000; tried++) {
        const said = text(below, pieces);
        const lower = words(said).map((word) => word.toLowerCase());
        for (const casing of ['snake', 'kebab'] as const) {
            const written = cased(said, casing);
            expect(words(written)).toEqual(lower);
            expect(cased(written, casing)).toBe(written);
        }
        expect(words(cased(said, 'screaming_snake'))).toEqual(
            lower.map((word) => word.toUpperCase()),
        );
    }
});

test('a character is written as an escape up to the last of each range it is hidden in', () => {
    expect(literal('rust', '\u001f ')).toBe('"\\u{1f} "');
    expect(literal('rust', '~\u007f\u009f¡')).toBe('"~\\u{7f}\\u{9f}¡"');
    expect(literal('rust', '~\u007f¡', { ascii: true })).toBe('"~\\u{7f}\\u{a1}"');
    expect(literal('python', 'é')).toBe('"é"');
    expect(() => literal('rust', '\udfff')).toThrow(HalfCharacter);
    expect(() => literal('rust', '\ud800')).toThrow(HalfCharacter);
});

test('a comment shows what it holds beyond ASCII as it is, and names no encoding but in Python', () => {
    expect(new Writer('rust').comment('é coding: x').text).toBe('// é coding: x\n');
    expect(new Writer('python').comment('coding: x').text).toBe('# coding : x\n');
    expect(new Writer('python').doc('é').text).toBe('"""é"""\n');
    expect(new Writer('typescript').doc('é').text).toBe('/** é */\n');
});

test('a word runs over every ASCII letter and digit, to the last of each', () => {
    expect(words('a9Zz09')).toEqual(['a9', 'Zz09']);
    expect(words('AZb')).toEqual(['A', 'Zb']);
    expect(words('a@')).toEqual(['a']);
});
