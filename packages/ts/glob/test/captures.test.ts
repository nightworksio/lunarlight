import { expect, test } from 'vitest';

import { textsOf } from '../../tools/texts.ts';
import {
    type Accepts,
    type Captures,
    Glob,
    Limits,
    MOST_SLOT,
    Options,
    type Wildcard,
} from '../src/index.ts';

const slots = () => new Options().slots(true);

/** Each wildcard's word: `*`, `?`, `[]`, `**`, and a slot's name in braces. */
const WORDS: Readonly<Record<Wildcard, string>> = {
    star: '*',
    one: '?',
    class: '[]',
    deep: '**',
    slot: '',
};

/** What each wildcard took, each as the word for it and its text. */
function words(captures: Captures): [string, string][] {
    return Array.from(captures, ({ wildcard, name, text }) => [
        wildcard === 'slot' ? `{${String(name)}}` : WORDS[wildcard],
        text,
    ]);
}

/** What each wildcard took, `undefined` where the path does not match. */
function taken(glob: Glob, path: string): [string, string][] | undefined {
    const found = glob.captures(path);
    expect(found !== undefined, `${glob.toString()} ${path}`).toBe(glob.matches(path));
    return found === undefined ? undefined : words(found);
}

test('each wildcard says what it took', () => {
    const rust = Glob.new('src/**/*.rs');
    expect(taken(rust, 'src/a/b/c.rs')).toEqual([
        ['**', 'a/b/'],
        ['*', 'c'],
    ]);
    expect(taken(rust, 'src/c.rs')).toEqual([
        ['**', ''],
        ['*', 'c'],
    ]);
    expect(taken(rust, 'tests/c.rs')).toBeUndefined();
    expect(taken(Glob.new('lang/??/*.php'), 'lang/nl/auth.php')).toEqual([
        ['?', 'n'],
        ['?', 'l'],
        ['*', 'auth'],
    ]);
    expect(taken(Glob.new('**'), 'a/b')).toEqual([['**', 'a/b']]);
    expect(taken(Glob.new('a/**'), 'a/x/y')).toEqual([['**', 'x/y']]);
    const classes = Glob.with('[a-c]?', new Options().classes(true));
    expect(taken(classes, 'bz')).toEqual([
        ['[]', 'b'],
        ['?', 'z'],
    ]);
    const none = Glob.new('a/b').captures('a/b');
    expect(none?.length).toBe(0);
    expect(Glob.new('a/b').captures('a/c')).toBeUndefined();
});

test('each wildcard takes as little as the rest lets it, the first first', () => {
    expect(taken(Glob.new('*.*'), 'a.b.c')).toEqual([
        ['*', 'a'],
        ['*', 'b.c'],
    ]);
    expect(taken(Glob.new('**/**'), 'a/b')).toEqual([
        ['**', ''],
        ['**', 'a/b'],
    ]);
    expect(taken(Glob.new('*a*'), 'bab')).toEqual([
        ['*', 'b'],
        ['*', 'b'],
    ]);
    expect(taken(Glob.new('*a*'), 'aaa')).toEqual([
        ['*', ''],
        ['*', 'aa'],
    ]);
    expect(taken(Glob.new('a***b'), 'axyb')).toEqual([['*', 'xy']]);
});

test('a deep segment is a star where it is not deep', () => {
    const flat = Glob.with('org/**', new Options().deep(false));
    expect(taken(flat, 'org/repo')).toEqual([['*', 'repo']]);
    expect(taken(flat, 'org/a/b')).toBeUndefined();
    const name = Glob.with('v*/**', new Options().segments(false));
    expect(taken(name, 'v1/a/b')).toEqual([
        ['*', '1'],
        ['*', 'a/b'],
    ]);
});

test('a capture says where in the path it is, in code units', () => {
    const found = Glob.new('é/*.?').captures('é/😀a.ü');
    const star = found?.get(0);
    expect([star?.wildcard, star?.name, star?.text, star?.start, star?.end]).toEqual([
        'star',
        undefined,
        '😀a',
        2,
        5,
    ]);
    const one = found?.get(1);
    expect([one?.text, one?.start, one?.end]).toEqual(['ü', 6, 7]);
    expect(found?.get(2)).toBeUndefined();
    expect(found?.length).toBe(2);
    expect(Array.from(found ?? []).map(({ text }) => text)).toEqual(['😀a', 'ü']);
});

test('a confined glob captures nothing of a path that leaves', () => {
    const confined = Glob.with('*/x', new Options().confined(true));
    expect(confined.captures('../x')).toBeUndefined();
    expect(taken(confined, 'a/x')).toEqual([['*', 'a']]);
});

/** The languages the predicate of these tests knows. */
const language: Accepts = ({ name, text }) =>
    name === 'locale' && ['nl', 'pt', 'pt.BR', 'zh-Hant'].includes(text);

test('a slot takes only what its predicate accepts', () => {
    const lang = Glob.with('lang/{locale}/*.php', slots());
    const found = lang.capturesWith('lang/nl/auth.php', language);
    expect(found?.named('locale')).toBe('nl');
    expect(found?.named('module')).toBeUndefined();
    expect(found?.named('')).toBeUndefined();
    expect(found === undefined ? [] : words(found)).toEqual([
        ['{locale}', 'nl'],
        ['*', 'auth'],
    ]);
    expect(found?.get(0)?.name).toBe('locale');
    expect(lang.capturesWith('lang/vendor/x.php', language)).toBeUndefined();
    // Without a predicate, a slot takes what a star would.
    expect(lang.captures('lang/vendor/x.php')?.named('locale')).toBe('vendor');
    expect(lang.matches('lang/vendor/x.php')).toBe(true);
});

test('a slot is asked with what follows it', () => {
    const bump = Glob.with('update {package} to {to}*', slots().segments(false));
    // A version is the whole run up to white space or the end.
    const version: Accepts = ({ name, text, after }) =>
        name !== 'to' || (/^\S+$/u.test(text) && /^(?:\s|$)/u.test(after));
    const found = bump.capturesWith('update x to v2.1 (major)', version);
    expect([found?.named('package'), found?.named('to')]).toEqual(['x', 'v2.1']);
    expect(bump.capturesWith('update x to v2.1', version)?.named('to')).toBe('v2.1');
    // Without it, the slot takes as little as it may.
    expect(bump.captures('update x to v2.1 (major)')?.named('to')).toBe('');
    const asked: unknown[] = [];
    Glob.with('a{s}c', slots()).capturesWith('a😀bc', (candidate) => {
        asked.push(candidate);
        return true;
    });
    // The walk goes on to the end of the path, and asks of each text once, in code units.
    expect(asked).toEqual([
        { name: 's', text: '', start: 1, end: 1, after: '😀bc' },
        { name: 's', text: '😀', start: 1, end: 3, after: 'bc' },
        { name: 's', text: '😀b', start: 1, end: 4, after: 'c' },
        { name: 's', text: '😀bc', start: 1, end: 5, after: '' },
    ]);
});

test('a slot is tried longer where a shorter text is refused', () => {
    const named = Glob.with('{locale}.*', slots());
    const found = named.capturesWith('pt.BR.json', ({ text }) => text === 'pt.BR');
    expect(found?.named('locale')).toBe('pt.BR');
    expect(found?.get(1)?.text).toBe('json');
    expect(named.capturesWith('pt.BR.json', language)?.named('locale')).toBe('pt');
    expect(named.capturesWith('de.json', language)).toBeUndefined();
});

test('a slot stays within its segment over paths, and not over a name', () => {
    const overPaths = Glob.with('{locale}', slots());
    expect(overPaths.captures('pt/BR')).toBeUndefined();
    expect(overPaths.matches('pt/BR')).toBe(false);
    const overAName = Glob.with('{branch}', slots().segments(false));
    expect(overAName.captures('review/1')?.named('branch')).toBe('review/1');
});

test('a slot is named by letters, digits and underscores, or is no slot', () => {
    for (const written of ['{}', '{a,b}', '{a-b}', '{a', '{é}', '{a/b}', '{_', '{9']) {
        const literal = Glob.with(written, slots());
        expect(literal.isLiteral(), written).toBe(true);
        expect(literal.matches(written), written).toBe(true);
    }
    const named = Glob.with('{Locale_2}', slots());
    expect(taken(named, 'x')).toEqual([['{Locale_2}', 'x']]);
    expect(taken(Glob.with('{zZ09_}', slots()), 'x')).toEqual([['{zZ09_}', 'x']]);
    // Off by default, and an escaped brace opens nothing.
    expect(Glob.new('{a}').isLiteral()).toBe(true);
    const escaped = Glob.with('\\{a}', slots().escapes(true));
    expect(escaped.isLiteral()).toBe(true);
    expect(escaped.matches('{a}')).toBe(true);
    const classes = Glob.with('[{]a}', slots().classes(true));
    expect(taken(classes, '{a}')).toEqual([['[]', '{']]);
});

test('two slots of one name are each asked of', () => {
    const twice = Glob.with('{locale}/{locale}.po', slots());
    const found = twice.capturesWith('nl/pt.po', language);
    expect(found?.named('locale')).toBe('nl');
    expect(found?.get(1)?.text).toBe('pt');
    expect(twice.capturesWith('nl/de.po', language)).toBeUndefined();
});

test('a slot takes no more than its bound, in bytes of UTF-8', () => {
    const bounded = Glob.with('{s}', slots().limits(new Limits().slot(3)));
    expect(taken(bounded, 'abc')).toEqual([['{s}', 'abc']]);
    expect(bounded.captures('abcd')).toBeUndefined();
    expect(bounded.matches('abcd')).toBe(false);
    expect(taken(bounded, 'aé')).toEqual([['{s}', 'aé']]);
    expect(bounded.captures('aéb')).toBeUndefined();
    expect(bounded.captures('😀')).toBeUndefined();
    expect(taken(Glob.with('{s}', slots().limits(new Limits().slot(4))), '😀')).toEqual([
        ['{s}', '😀'],
    ]);
    // The bound counts from where the slot starts.
    const after = Glob.with('ab/{s}', slots().limits(new Limits().slot(2)));
    expect(taken(after, 'ab/cd')).toEqual([['{s}', 'cd']]);
    expect(after.captures('ab/cde')).toBeUndefined();
    const longest = Glob.with('{s}.txt', slots());
    const name = 'a'.repeat(MOST_SLOT);
    expect(longest.matches(`${name}.txt`)).toBe(true);
    expect(longest.matches(`${name}a.txt`)).toBe(false);
    const shorter = Glob.with('a{s}', slots().limits(new Limits().slot(0)));
    expect(shorter.matches('a')).toBe(true);
    expect(shorter.matches('ab')).toBe(false);
});

test('a predicate is asked once of each text a slot may take', () => {
    const asked: [string, string][] = [];
    const named = Glob.with('{s}*{t}', slots());
    const found = named.capturesWith('abcdef', ({ name, text }) => {
        asked.push([name, text]);
        return name === 's' || text === 'ef';
    });
    expect(found === undefined ? undefined : words(found)).toEqual([
        ['{s}', ''],
        ['*', 'abcd'],
        ['{t}', 'ef'],
    ]);
    // Each text but the empty one is in one place of the path alone, and is asked of once. `{s}`
    // may take each of the 7 texts that start the path, and `{t}` each of the 28 that start
    // anywhere and end anywhere after: every one of them once.
    const written = asked.filter(([, text]) => text !== '').map((pair) => pair.join(':'));
    expect(new Set(written).size).toBe(written.length);
    expect(asked).toHaveLength(7 + 28);
    // `{s}` is asked first, of nothing, which it accepts.
    expect(asked[0]).toEqual(['s', '']);
});

test('a glob with slots is known by its wildcards', () => {
    const lang = Glob.with('lang/{locale}/messages.po', slots());
    expect([lang.base(), lang.depth(), lang.isLiteral()]).toEqual(['lang', 3, false]);
    expect(lang.literalCharacters()).toBe('lang//messages.po'.length);
    const star = Glob.new('lang/*/messages.po');
    expect([lang.overlaps(star), star.overlaps(lang)]).toEqual([true, true]);
    expect(lang.overlaps(Glob.with('lang/{locale}/other.po', slots()))).toBe(false);
    expect(lang.overlaps(Glob.new('lang/a/b/messages.po'))).toBe(false);
    expect(Glob.with('{a}', slots()).overlaps(Glob.new(''))).toBe(true);
});

test('a word takes the whole run up to white space, a slash or the end', () => {
    const name = () => slots().segments(false);
    const title = Glob.with('* to {to:word}*', name());
    expect(taken(title, 'bump a to 1.2 now')).toEqual([
        ['*', 'bump a'],
        ['{to}', '1.2'],
        ['*', ' now'],
    ]);
    expect(taken(title, 'a to b to 3/4')).toEqual([
        ['*', 'a'],
        ['{to}', 'b'],
        ['*', ' to 3/4'],
    ]);
    // Never part of a run, and never nothing.
    expect(taken(Glob.with('{a:word}..{b:word}', name()), '1..2')).toBeUndefined();
    expect(taken(Glob.with('x{w:word}', slots()), 'x')).toBeUndefined();
    for (const space of ['\t', '\u00a0', '\u2003']) {
        expect(taken(Glob.with('{w:word}*', slots()), `a${space}b`)).toEqual([
            ['{w}', 'a'],
            ['*', `${space}b`],
        ]);
    }
    // Over paths, a `/` ends it as white space does; over a name it is a character like any other.
    expect(taken(Glob.with('{w:word}/*', slots()), 'a.b/c')).toEqual([
        ['{w}', 'a.b'],
        ['*', 'c'],
    ]);
    expect(taken(Glob.with('{w:word}', name()), 'a/b')).toEqual([['{w}', 'a/b']]);
    expect(taken(Glob.with('{w:word}', slots()), 'a/b')).toBeUndefined();
    // A character outside the basic plane is one a word takes.
    expect(taken(Glob.with('{w:word} *', slots()), '😀a b')).toEqual([
        ['{w}', '😀a'],
        ['*', 'b'],
    ]);
    // It is a slot to what is captured, never asked, and of any length.
    const long = 'x'.repeat(MOST_SLOT * 4);
    const word = Glob.with('{w:word}', slots());
    const asked: string[] = [];
    const captured = word.capturesWith(long, ({ name: slot }) => {
        asked.push(slot);
        return false;
    });
    expect([captured?.named('w'), captured?.get(0)?.wildcard, asked]).toEqual([long, 'slot', []]);
    expect(word.matches(long)).toBe(true);
    // Written otherwise, the braces stand for themselves.
    for (const written of ['{w:words}', '{w:word', '{:word}', '{w:Word}', '{w word}']) {
        const read = Glob.with(written, slots());
        expect([read.isLiteral(), read.matches(written)], written).toEqual([true, true]);
    }
    expect(Glob.new('{w:word}').isLiteral()).toBe(true);
});

test('a word is walked in time in proportion to the path, where a slot is not', () => {
    const options = slots()
        .segments(false)
        .limits(new Limits().slot(MOST_SLOT * 64));
    const words = Glob.with('*{a:word}*{b:word}*{c:word}', options);
    const asked = Glob.with('*{a}*{b}*{c}', options);
    // The glob's places, the end among them: three stars and three words.
    const places = 7;
    for (const long of ['x'.repeat(4096), 'x y '.repeat(1024)]) {
        for (const path of [long.slice(0, 1024), long.slice(0, 2048), long]) {
            const steps = words.steps(path);
            expect(steps).toBeGreaterThanOrEqual(path.length);
            expect(steps).toBeLessThanOrEqual(places * (path.length + 1) * 4);
        }
    }
    // A slot, asked of where it started, keeps a place for each start.
    const path = 'x'.repeat(1024);
    const quadratic = (path.length * path.length) / 2;
    expect(asked.steps(path)).toBeGreaterThan(quadratic);
    expect(words.steps(path) * 64).toBeLessThan(quadratic);
});

test('every short glob of words captures what trying every split finds first', () => {
    const pieces = ['a', ' ', '/', '*', '?', '{w:word}', '{s}'];
    let globs: string[][] = [[]];
    for (let length = 0; length < 3; length += 1) {
        globs = [
            ...globs,
            ...globs
                .filter((glob) => glob.length === length)
                .flatMap((glob) => pieces.map((piece) => [...glob, piece])),
        ];
    }
    const paths = textsOf(['a', ' ', '/'], 4);
    let found = 0;
    for (const [options, read] of [
        [new Options(), { deep: true, segments: true, slot: MOST_SLOT }],
        [new Options().segments(false), { deep: true, segments: false, slot: MOST_SLOT }],
    ] as const) {
        for (const pieced of globs) {
            const glob = Glob.with(pieced.join(''), options.slots(true));
            for (const path of paths) {
                const expected = reference(pieced, path, read, () => true);
                const captured = glob.capturesWith(path, ({ name }) => name === 's');
                const answered = captured === undefined ? undefined : words(captured);
                if (
                    JSON.stringify(answered) !== JSON.stringify(expected) ||
                    glob.matches(path) !== (expected !== undefined)
                ) {
                    expect([pieced.join(''), path, read, answered, glob.matches(path)]).toEqual([
                        pieced.join(''),
                        path,
                        read,
                        expected,
                        expected !== undefined,
                    ]);
                }
                found += expected === undefined ? 0 : 1;
            }
        }
    }
    expect(found).toBeGreaterThan(1000);
});

test('a long trail is answered, and a long run of stars at once', () => {
    const long = 50_000;
    const ones = Glob.with('?'.repeat(long), new Options().limits(new Limits().bytes(long)));
    expect(ones.captures('a'.repeat(long))?.length).toBe(long);
    const stars = Glob.new(`${'*a'.repeat(500)}b`);
    const path = 'a'.repeat(2000);
    expect(stars.captures(path)).toBeUndefined();
    const found = stars.captures(`${path}b`);
    expect(found?.length).toBe(500);
    expect(Array.from(found ?? []).filter(({ text }) => text === '')).toHaveLength(499);
    expect(found?.get(499)?.text.length).toBe(1500);
});

/**
 * What a glob's wildcards take, worked out from the definition by trying every split, the shortest
 * first for the first wildcard first: slow, and plainly right. The glob is written of `a`, `b`,
 * ` `, `/`, `*`, `?`, `**`, `[ab]`, `{s}`, `{n}` and `{w:word}`, read with classes and slots.
 */
function reference(
    pieces: readonly string[],
    path: string,
    options: { readonly deep: boolean; readonly segments: boolean; readonly slot: number },
    accepts: Accepts,
): [string, string][] | undefined {
    // The glob's steps, as the reader reads them: a segment that is `**` alone, with `deep` and
    // over segments, is deep, and takes the `/` after it with it; any other run of stars is one.
    const written = pieces.join('');
    const parts = options.segments ? written.split('/') : [written];
    const steps: string[] = [];
    let directories = false;
    for (const [at, part] of parts.entries()) {
        if (at > 0 && !directories) {
            steps.push('/');
        }
        directories = part === '**' && options.deep && at < parts.length - 1;
        if (part === '**' && options.deep && options.segments) {
            steps.push(directories ? 'deep/' : 'deep');
            continue;
        }
        for (const [read] of part.matchAll(/\[ab\]|\{[sn]\}|\{w:word\}|\*+|./gu)) {
            steps.push(read.startsWith('*') ? '*' : read);
        }
    }
    const within = (text: string) => !options.segments || !text.includes('/');
    const walk = (step: number, rest: string): [string, string][] | undefined => {
        const piece = steps[step];
        if (piece === undefined) {
            return rest === '' ? [] : undefined;
        }
        const texts = [...Array.from(rest).keys(), Array.from(rest).length].map((end) =>
            Array.from(rest).slice(0, end).join(''),
        );
        let word = piece;
        let taken: string[];
        if (piece === 'a' || piece === 'b' || piece === ' ' || piece === '/') {
            return rest.startsWith(piece) ? walk(step + 1, rest.slice(1)) : undefined;
        } else if (piece === '?') {
            taken = texts.filter((text) => text.length === 1 && within(text));
        } else if (piece === '[ab]') {
            taken = texts.filter((text) => text === 'a' || text === 'b');
            word = '[]';
        } else if (piece === '*') {
            taken = texts.filter(within);
        } else if (piece === 'deep') {
            taken = texts;
            word = '**';
        } else if (piece === 'deep/') {
            taken = texts.filter((text) => text === '' || text.endsWith('/'));
            word = '**';
        } else if (piece === '{w:word}') {
            // The whole run of what a word takes, and no part of it.
            const run = /^[^\s/]+/u.exec(options.segments ? rest : rest.replaceAll('/', 'a'));
            taken = run === null ? [] : [rest.slice(0, run[0].length)];
            word = '{w}';
        } else {
            const name = piece.slice(1, -1);
            taken = texts.filter(
                (text) =>
                    within(text) &&
                    text.length <= options.slot &&
                    accepts({
                        name,
                        text,
                        start: path.length - rest.length,
                        end: path.length - rest.length + text.length,
                        after: rest.slice(text.length),
                    }),
            );
        }
        for (const text of taken) {
            const after = walk(step + 1, rest.slice(text.length));
            if (after !== undefined) {
                return [[word, text], ...after];
            }
        }
        return undefined;
    };
    return walk(0, path);
}

test('every short glob captures what trying every split finds first', () => {
    // `{n}` takes no `b`, and nothing that a `b` follows.
    const accepts: Accepts = ({ name, text, after }) =>
        name !== 'n' || (text !== 'b' && !after.startsWith('b'));
    const pieces = ['a', '/', '*', '?', '**', '{s}', '{n}', '[ab]'];
    let globs: string[][] = [[]];
    for (let length = 0; length < 3; length += 1) {
        globs = [
            ...globs,
            ...globs
                .filter((glob) => glob.length === length)
                .flatMap((glob) => pieces.map((piece) => [...glob, piece])),
        ];
    }
    const paths = textsOf(['a', 'b', '/'], 4);
    let found = 0;
    for (const [options, read] of [
        [new Options(), { deep: true, segments: true, slot: MOST_SLOT }],
        [new Options().deep(false), { deep: false, segments: true, slot: MOST_SLOT }],
        [new Options().segments(false), { deep: true, segments: false, slot: MOST_SLOT }],
        [new Options().limits(new Limits().slot(1)), { deep: true, segments: true, slot: 1 }],
    ] as const) {
        for (const pieced of globs) {
            const glob = Glob.with(pieced.join(''), options.slots(true).classes(true));
            for (const path of paths) {
                const expected = reference(pieced, path, read, accepts);
                const captured = glob.capturesWith(path, (candidate) => {
                    expect(path.slice(candidate.start, candidate.end)).toBe(candidate.text);
                    expect(path.slice(candidate.end)).toBe(candidate.after);
                    return accepts(candidate);
                });
                const answered = captured === undefined ? undefined : words(captured);
                const all = reference(pieced, path, read, () => true) !== undefined;
                if (
                    JSON.stringify(answered) !== JSON.stringify(expected) ||
                    glob.matches(path) !== all
                ) {
                    expect([pieced.join(''), path, read, answered, glob.matches(path)]).toEqual([
                        pieced.join(''),
                        path,
                        read,
                        expected,
                        all,
                    ]);
                }
                found += expected === undefined ? 0 : 1;
            }
        }
    }
    expect(found).toBeGreaterThan(2000);
});

test('a walk counts each character it reads and each place it reaches, and stops where none is', () => {
    // Over `abx`, `*x` reaches the star and the `x` past it before each character, and the end
    // after the last: three characters and six places. A slot is walked as it is captured.
    expect(Glob.new('*x').steps('abx')).toBe(9);
    expect(Glob.with('{a}x', slots()).steps('abx')).toBe(16);
    // A path that leaves the glob at its first character is read no further.
    expect(Glob.new('a').steps('bcd')).toBe(2);
    expect(Glob.with('a{s}', slots()).steps('bcd')).toBe(2);
    // A glob that keeps a path from its root walks nothing of one that leaves it.
    expect(Glob.with('*', new Options().confined(true)).steps('../a')).toBe(0);
});
