// What the vectors do not ask: a refusal's words and what it holds, a title held to its bytes in
// UTF-8, a configuration's patterns read before the bots' forms, and the match the glob stands
// for, held to a search for every small pattern and title.
import { expect, test } from 'vitest';

import {
    type Bump,
    BumpPattern,
    bumpSize,
    MOST_PATTERN_BYTES,
    MOST_TITLE_BYTES,
    PatternError,
    readBump,
} from '../src/index.ts';

const refusal = (text: string): PatternError => {
    try {
        new BumpPattern(text);
    } catch (error) {
        if (error instanceof PatternError) {
            return error;
        }
        throw error;
    }
    throw new Error(`${text} is a pattern`);
};

test('a refusal says what is wrong in the crate words, and names its placeholder', () => {
    const cases: readonly (readonly [string, string, string | undefined, string])[] = [
        [
            'x'.repeat(MOST_PATTERN_BYTES + 1),
            'too_long',
            undefined,
            'a bump pattern is longer than 1024 bytes',
        ],
        ['{package} {to', 'unclosed', undefined, 'a bump pattern closes each {placeholder}'],
        [
            '{package} {by}',
            'unknown',
            'by',
            'a bump pattern names {package}, {from} and {to}, not {by}',
        ],
        ['{to} {package} {to}', 'repeated', 'to', 'a bump pattern names {to} once'],
        ['Bump {to}', 'no_package', undefined, 'a bump pattern names the package as {package}'],
    ];
    for (const [text, kind, placeholder, message] of cases) {
        const error = refusal(text);
        expect(error.name).toBe('PatternError');
        expect([error.kind, error.placeholder, error.message]).toEqual([
            kind,
            placeholder,
            message,
        ]);
    }
    expect(refusal('{to}{to}{from}{from}').placeholder).toBe('from');
    expect(refusal('{package}{package}').placeholder).toBe('package');
    expect(refusal('{x} {y').kind).toBe('unknown');
});

test('a pattern is held to its bytes in UTF-8, not to its characters', () => {
    const fill = (bytes: number): string => `{package}${'é'.repeat(bytes / 2)}`;
    expect(new BumpPattern(fill(MOST_PATTERN_BYTES - 9 - 1)).text).toHaveLength(9 + 507);
    expect(refusal(fill(MOST_PATTERN_BYTES - 9 + 1)).kind).toBe('too_long');
});

test('a title is held to its bytes in UTF-8, not to its characters', () => {
    const pattern = new BumpPattern('{package}');
    expect(pattern.read('é'.repeat(MOST_TITLE_BYTES / 2))?.package).toHaveLength(512);
    expect(pattern.read(`${'é'.repeat(MOST_TITLE_BYTES / 2)}x`)).toBeUndefined();
});

test('a character outside the basic plane is one character', () => {
    const pattern = new BumpPattern('😀{package} {to}');
    expect(pattern.read('😀a 1')).toEqual({ package: 'a', from: undefined, to: '1' });
    expect(new BumpPattern('{package}😀{to}').read('a😀😀1')).toEqual({
        package: 'a',
        from: undefined,
        to: '😀1',
    });
});

test('what a glob reads otherwise stands for itself', () => {
    for (const [written, title] of [
        ['{package}?', 'a?'],
        ['{package}\\', 'a\\'],
        ['\\*{package}', '\\*a'],
        ['[ab]{package}', '[AB]x'],
        ['}{package}}', '}a}'],
        ['{package}/{to}', 'a/b/2'],
        ['{package}**/*{to}', 'a/b/2'],
    ] as const) {
        expect(new BumpPattern(written).read(title), `${written} ${title}`).toBeDefined();
    }
    expect(new BumpPattern('{package}?').read('ab')).toBeUndefined();
    expect(new BumpPattern('[ab]{package}').read('ax')).toBeUndefined();
    expect(new BumpPattern('\\*{package}').read('xa')).toBeUndefined();
    // A `/` is a character like any other.
    expect(new BumpPattern('{package}/{to}').read('A/B/2')).toEqual({
        package: 'A',
        from: undefined,
        to: 'B/2',
    });
});

test('many wildcards against a long title still answer', () => {
    const title = 'a'.repeat(MOST_TITLE_BYTES);
    expect(new BumpPattern('*a*a*a*a*a*a*a*a*{package}*b').read(title)).toBeUndefined();
    const stars = new BumpPattern(`${'*'.repeat(MOST_PATTERN_BYTES - 9)}{package}`);
    expect(stars.read(title)?.package).toBe(title);
    // A version may start and end anywhere, and is held at each end to what follows it.
    expect(new BumpPattern('*{from}*{package}*{to}').read(title)).toBeUndefined();
});

test("a configuration's patterns read before the bots' forms", () => {
    const own = [new BumpPattern('Bump {package} *')];
    expect(readBump('Bump serde from 1 to 2', own)).toEqual({
        package: 'serde',
        from: undefined,
        to: undefined,
    });
    expect(readBump('Bump serde from 1 to 2')).toEqual({ package: 'serde', from: '1', to: '2' });
    const several = [new BumpPattern('deps: {package} {to}'), new BumpPattern('deps: {package}')];
    expect(readBump('deps: a 2', several)?.to).toBe('2');
    expect(readBump('deps: a', several)).toEqual({ package: 'a', from: undefined, to: undefined });
    expect(readBump('Fix a typo', several)).toBeUndefined();
});

test('the size of a bump is told only where both versions are plain numbers', () => {
    const size = (from: string | undefined, to: string | undefined): string | undefined =>
        bumpSize({ package: 'x', from, to });
    expect(size('1.0.1', '1.0.2')).toBe('patch');
    expect(size('1', '1.1')).toBe('minor');
    expect(size('1.9', '2')).toBe('major');
    expect(size('1.2', '1.2.0')).toBe('same');
    expect(size('1.2.0', '1.2')).toBe('same');
    expect(size(undefined, '2')).toBeUndefined();
    expect(size('1', undefined)).toBeUndefined();
    expect(size('1.2.3.4', '1.2.3.5')).toBeUndefined();
    expect(size('1.x', '1.2')).toBeUndefined();
    expect(size('', '1')).toBeUndefined();
    expect(size('18446744073709551615', '0')).toBe('major');
    expect(size('18446744073709551616', '0')).toBeUndefined();
});

/** One part of a pattern, as the search below reads it. */
type Piece = { readonly character: string } | 'any' | 'package' | 'from' | 'to';

/** The parts `text` writes, runs of `*` as one, for the patterns the search below is given. */
function pieces(text: string): Piece[] {
    const parts: Piece[] = [];
    for (const [token, name] of text.matchAll(/\{([a-z]+)\}|./gsu)) {
        const part: Piece =
            name === 'package' || name === 'from' || name === 'to'
                ? name
                : token === '*'
                  ? 'any'
                  : { character: token };
        if (part !== 'any' || parts.at(-1) !== 'any') {
            parts.push(part);
        }
    }
    return parts;
}

/** The match the glob stands for, written as a search: each part takes the shortest run first. */
function searched(
    parts: readonly Piece[],
    text: readonly string[],
    at: number,
    taken: Map<string, string>,
): boolean {
    const [part, ...rest] = parts;
    if (part === undefined) {
        return at === text.length;
    }
    let ends: number[];
    if (typeof part === 'object') {
        ends = text[at]?.toLowerCase() === part.character.toLowerCase() ? [at + 1] : [];
    } else if (part === 'any' || part === 'package') {
        const first = part === 'any' ? at : at + 1;
        ends = Array.from(
            { length: Math.max(0, text.length + 1 - first) },
            (_, index) => first + index,
        );
    } else {
        const white = text.findIndex((character, index) => index >= at && /\s/u.test(character));
        const end = white < 0 ? text.length : white;
        ends = end > at ? [end] : [];
    }
    for (const end of ends) {
        if (searched(rest, text, end, taken)) {
            if (typeof part === 'string' && part !== 'any') {
                const run = text.slice(at, end).join('');
                taken.set(
                    part,
                    part === 'package' ? run : /^[vV]\d/.test(run) ? run.slice(1) : run,
                );
            }
            return true;
        }
    }
    return false;
}

test('the glob answers what a search does for every small pattern and title', () => {
    const grown = (
        seeds: readonly string[],
        letters: readonly string[],
        times: number,
    ): string[] => {
        let all = [''];
        for (let time = 0; time < times; time += 1) {
            all = [
                ...new Set([
                    ...all,
                    ...all.flatMap((seed) => letters.map((letter) => seed + letter)),
                ]),
            ];
        }
        return all.filter((one) => seeds.length === 0 || one !== '');
    };
    const patterns = grown([], ['a', ' ', '*', '?', '{package}', '{from}', '{to}'], 3);
    const titles = grown([], ['A', 'v', '1', ' ', '?'], 4);
    let read = 0;
    for (const written of patterns) {
        let pattern: BumpPattern;
        try {
            pattern = new BumpPattern(written);
        } catch {
            continue;
        }
        for (const title of titles) {
            const taken = new Map<string, string>();
            const matched = searched(pieces(written), Array.from(title), 0, taken);
            const expected: Bump | undefined = matched
                ? {
                      package: taken.get('package') ?? '',
                      from: taken.get('from'),
                      to: taken.get('to'),
                  }
                : undefined;
            read += matched ? 1 : 0;
            expect(pattern.read(title), `${written} ${title}`).toEqual(expected);
        }
    }
    expect(read).toBeGreaterThan(1000);
});
