// Where a grapheme cluster ends, by the rules of UAX #29: every test Unicode publishes of them, in
// the crate's `grapheme-break-test.txt`, and the cases the crate's own tests ask of each rule.
import { expect, test } from 'vitest';

import { source } from '../../tools/files.ts';
import { type Break, breakOf, clusters, count, endOf, ends } from '../src/index.ts';

/** A text of the code points `written` names, in hexadecimal. */
function text(written: string): string {
    return String.fromCodePoint(...written.split(' ').map((point) => Number.parseInt(point, 16)));
}

/** The clusters a line of the tests writes, a `/` between two. */
function written(line: string): string[] {
    return line.split(' / ').map(text);
}

/** The clusters of the text a line writes, written as the line is. */
function read(line: string): string {
    const whole = written(line).join('');
    return Array.from(clusters(whole), (cluster) =>
        Array.from(cluster, (character) => Number(character.codePointAt(0)).toString(16)).join(' '),
    ).join(' / ');
}

/** Where each of `pieces` ends in the text they make, in UTF-16 code units. */
function endsOf(pieces: readonly string[]): number[] {
    let at = 0;
    return pieces.map((piece) => {
        at += piece.length;
        return at;
    });
}

test('every test Unicode publishes of the rules is answered as it is written', () => {
    const tests = source('crates/lunarlight-unicode/data/grapheme-break-test.txt');
    const [head = '', ...lines] = tests.trimEnd().split('\n');
    expect(head).toBe('grapheme-break-test unicode 17.0.0');
    expect(lines).toHaveLength(766);
    const pairs = new Set<string>();
    for (const line of lines) {
        const expected = written(line);
        const whole = expected.join('');
        expect(read(line), line).toBe(line);
        expect([...ends(whole)], line).toEqual(endsOf(expected));
        expect([...clusters(whole)], line).toEqual(expected);
        expect(count(whole), line).toBe(expected.length);
        const kinds: Break[] = Array.from(whole, (character) =>
            breakOf(Number(character.codePointAt(0))),
        );
        for (const [at, kind] of kinds.slice(1).entries()) {
            pairs.add(`${String(kinds[at])} ${kind}`);
        }
    }
    // Eighteen kinds, each before each.
    expect(pairs.size).toBe(324);
});

test('an empty text holds no cluster', () => {
    expect([...ends('')]).toEqual([]);
    expect([...clusters('')]).toEqual([]);
    expect(count('')).toBe(0);
    expect(endOf('', 0)).toBe(0);
    expect(endOf('', 1)).toBeUndefined();
});

test('the ends are counted in code units, a character past the first plane two of them', () => {
    expect([...ends('a\u{e9}\u{20ac}\u{1f600}')]).toEqual([1, 2, 3, 5]);
    expect([...clusters('a\u{e9}')]).toEqual(['a', '\u{e9}']);
    // Half of a character is of no kind the rules name, as a letter of no script is.
    expect([...clusters('a\ud800\u0301b')]).toEqual(['a', '\ud800\u0301', 'b']);
});

test('the end of a number of clusters is where a text held to it is cut', () => {
    const whole = 'e\u{301}\u{1f1f3}\u{1f1f1}!';
    expect([0, 1, 2, 3, 4, Number.MAX_SAFE_INTEGER, -1].map((many) => endOf(whole, many))).toEqual([
        0,
        2,
        6,
        7,
        undefined,
        undefined,
        0,
    ]);
    expect(whole.slice(0, endOf(whole, 2))).toBe('e\u{301}\u{1f1f3}\u{1f1f1}');
});

test('a syllable of Hangul is without a trailing consonant at each twenty-eighth', () => {
    expect(
        [0xabff, 0xac00, 0xac01, 0xac1b, 0xac1c, 0xac1d, 0xd788, 0xd789, 0xd7a3, 0xd7a4].map(
            breakOf,
        ),
    ).toEqual(['Other', 'LV', 'LVT', 'LVT', 'LV', 'LVT', 'LV', 'LVT', 'LVT', 'Other']);
});

const CASES: readonly (readonly [string, string])[] = [
    ['d a', 'd a'],
    ['a d', 'a / d'],
    ['d d a a', 'd / d a / a'],
    ['61 d a 62', '61 / d a / 62'],
    ['61 0 301', '61 / 0 / 301'],
    ['61 d 301', '61 / d / 301'],
    ['61 a 301', '61 / a / 301'],
    ['600 0', '600 / 0'],
    ['600 d a', '600 / d a'],
    ['ad 200d', 'ad / 200d'],
    ['2028 2029', '2028 / 2029'],
    ['1100 1100 1161 11a8 11a8', '1100 1100 1161 11a8 11a8'],
    ['1100 ac00 11a8', '1100 ac00 11a8'],
    ['1100 ac01 11a8', '1100 ac01 11a8'],
    ['ac00 1161 11a8', 'ac00 1161 11a8'],
    ['1161 1161 11a8', '1161 1161 11a8'],
    ['ac01 1161', 'ac01 / 1161'],
    ['11a8 1161', '11a8 / 1161'],
    ['11a8 1100', '11a8 / 1100'],
    ['1161 1100', '1161 / 1100'],
    ['ac00 1100', 'ac00 / 1100'],
    ['ac00 ac00', 'ac00 / ac00'],
    ['ac01 ac00', 'ac01 / ac00'],
    ['1161 ac00', '1161 / ac00'],
    ['1161 ac01', '1161 / ac01'],
    ['11a8 ac01', '11a8 / ac01'],
    ['1100 11a8', '1100 / 11a8'],
    ['61 1161', '61 / 1161'],
    ['61 11a8', '61 / 11a8'],
    ['1100 61', '1100 / 61'],
    ['61 301 302 62', '61 301 302 / 62'],
    ['61 200d 62', '61 200d / 62'],
    ['61 200c 62', '61 200c / 62'],
    ['61 94d 62', '61 94d / 62'],
    ['61 903 62', '61 903 / 62'],
    ['301 61', '301 / 61'],
    ['600 61 62', '600 61 / 62'],
    ['600 600 915', '600 600 915'],
    ['600 1f1e6 1f1e7', '600 1f1e6 1f1e7'],
    ['600 a9', '600 a9'],
    ['600 1100', '600 1100'],
    ['61 600', '61 / 600'],
    ['915 94d 937', '915 94d 937'],
    ['915 94d 937 94d 924', '915 94d 937 94d 924'],
    ['915 94d 94d 937', '915 94d 94d 937'],
    ['915 93c 94d 937', '915 93c 94d 937'],
    ['915 94d 93c 937', '915 94d 93c 937'],
    ['915 94d 200d 937', '915 94d 200d 937'],
    ['915 200d 94d 937', '915 200d 94d 937'],
    ['915 937', '915 / 937'],
    ['915 93c 937', '915 93c / 937'],
    ['915 200d 937', '915 200d / 937'],
    ['915 94d 200c 937', '915 94d 200c / 937'],
    ['915 200c 94d 937', '915 200c 94d / 937'],
    ['915 94d 903 937', '915 94d 903 / 937'],
    ['915 94d 61', '915 94d / 61'],
    ['61 94d 937', '61 94d / 937'],
    ['94d 937', '94d / 937'],
    ['301 94d 937', '301 94d / 937'],
    ['915 94d 937 924', '915 94d 937 / 924'],
    ['915 94d 937 93c 924', '915 94d 937 93c / 924'],
    ['1f469 200d 1f4bb', '1f469 200d 1f4bb'],
    ['1f469 1f3fd 200d 1f4bb', '1f469 1f3fd 200d 1f4bb'],
    ['1f469 fe0f 301 200d 1f4bb', '1f469 fe0f 301 200d 1f4bb'],
    ['1f469 94d 200d 1f4bb', '1f469 94d 200d 1f4bb'],
    ['1f469 200c 200d 1f4bb', '1f469 200c 200d 1f4bb'],
    ['1f469 200d 1f469 200d 1f467', '1f469 200d 1f469 200d 1f467'],
    ['a9 200d ae', 'a9 200d ae'],
    ['1f469 1f4bb', '1f469 / 1f4bb'],
    ['1f469 fe0f 1f4bb', '1f469 fe0f / 1f4bb'],
    ['61 200d 1f4bb', '61 200d / 1f4bb'],
    ['200d 1f4bb', '200d / 1f4bb'],
    ['301 200d 1f4bb', '301 200d / 1f4bb'],
    ['1f469 200d 200d 1f4bb', '1f469 200d 200d / 1f4bb'],
    ['1f469 200d fe0f 1f4bb', '1f469 200d fe0f / 1f4bb'],
    ['1f469 903 200d 1f4bb', '1f469 903 200d / 1f4bb'],
    ['1f469 200d 61', '1f469 200d / 61'],
    ['1f1e6', '1f1e6'],
    ['1f1e6 1f1e7', '1f1e6 1f1e7'],
    ['1f1e6 1f1e7 1f1e8', '1f1e6 1f1e7 / 1f1e8'],
    ['1f1e6 1f1e7 1f1e8 1f1e9', '1f1e6 1f1e7 / 1f1e8 1f1e9'],
    ['1f1e6 1f1e7 1f1e8 1f1e9 1f1ea', '1f1e6 1f1e7 / 1f1e8 1f1e9 / 1f1ea'],
    ['61 1f1e6 1f1e7 1f1e8', '61 / 1f1e6 1f1e7 / 1f1e8'],
    ['1f1e6 301 1f1e7 1f1e8', '1f1e6 301 / 1f1e7 1f1e8'],
    ['1f1e6 200d 1f1e7', '1f1e6 200d / 1f1e7'],
    ['1f1e6 1f1e7 200d 1f1e8', '1f1e6 1f1e7 200d / 1f1e8'],
    ['1f1e6 61', '1f1e6 / 61'],
];

// Each rule of UAX #29 asked by the cases the crate's tests ask it with: a line's end and a
// control, the jamo of a syllable, a mark and a prepended character, a conjunct, a sequence of
// emoji and a run of flags.
test.each(CASES)('%s is read as %s', (line, expected) => {
    expect(read(line)).toBe(expected);
});
