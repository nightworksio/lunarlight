import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { quick } from '../../tools/quick.ts';
import { textsOf } from '../../tools/texts.ts';
import { Class, normal, point, readClass, without } from '../src/class.ts';
import { token } from '../src/tokens.ts';
import {
    Glob,
    GlobError,
    type Kind,
    Limits,
    MOST_BYTES,
    MOST_PRODUCT,
    MOST_SLOT,
    Options,
    staysBelow,
} from '../src/index.ts';
import { reference } from './every.ts';
import { refused } from './refused.ts';

function matches(glob: string, path: string): boolean {
    return Glob.new(glob).matches(path);
}

function read(glob: string, path: string): boolean {
    return Glob.with(glob, new Options().classes(true).escapes(true)).matches(path);
}

function within(glob: string, path: string): boolean {
    return Glob.with(glob, new Options().deep(false)).matches(path);
}

test("the bounds and each kind's words are the Rust crate's", () => {
    const { KINDS: kinds, LIMITS: limits } = tables('glob');
    expect(limits).toEqual({ bytes: MOST_BYTES, product: MOST_PRODUCT, slot: MOST_SLOT });
    const made = (kind: Kind) => {
        if (kind === 'too_long') {
            return new GlobError(kind, 5000, 4096);
        }
        if (kind === 'unknown_form') {
            return new GlobError(kind, 4);
        }
        return kind === 'slot_too_long' ? new GlobError(kind, 300, 255) : new GlobError(kind);
    };
    expect((kinds as [Kind, string][]).map(([kind]) => [kind, made(kind).message])).toEqual(kinds);
    for (const [kind] of kinds as [Kind, string][]) {
        expect(made(kind).said.id).toBe(`glob.kind.${kind}`);
    }
    const long = new GlobError('too_long', 5000, 4096);
    expect(JSON.parse(JSON.stringify(long.said))).toEqual({
        id: 'glob.kind.too_long',
        arguments: { length: 5000, most: 4096 },
    });
    expect([long.name, long.kind, long.length, long.most]).toEqual([
        'GlobError',
        'too_long',
        5000,
        4096,
    ]);
    const parent = new GlobError('parent');
    expect([parent.length, parent.most, parent.at]).toEqual([undefined, undefined, undefined]);
    const form = new GlobError('unknown_form', 4);
    expect([form.length, form.most, form.at]).toEqual([undefined, undefined, 4]);
    expect(long.at).toBeUndefined();
    expect(parent).toBeInstanceOf(Error);
});

test('a glob matches paths from the root', () => {
    expect(matches('**/vendor/**', 'vendor/a/b.php')).toBe(true);
    expect(matches('**/vendor/**', 'Modules/Tax/vendor/b.php')).toBe(true);
    expect(matches('**/vendor/**', 'Modules/Tax/vendors/b.php')).toBe(false);
    expect(matches('**/vendor/**', 'vendor')).toBe(false);
    expect(matches('**/.*/**', '.claude/x.php')).toBe(true);
    expect(matches('**/.*/**', 'a/.git/x')).toBe(true);
    expect(matches('**/.*/**', 'a/b.c/x')).toBe(false);
    expect(matches('**/*.min.js', 'public/app.min.js')).toBe(true);
    expect(matches('**/*.min.js', 'app.min.js')).toBe(true);
    expect(matches('*.min.js', 'public/app.min.js')).toBe(false);
    expect(matches('lang/??/*.php', 'lang/nl/auth.php')).toBe(true);
    expect(matches('lang/??/*.php', 'lang/nl/x/auth.php')).toBe(false);
    expect(matches('lang/?', 'lang/')).toBe(false);
    expect(matches('a/b', 'a/b')).toBe(true);
    expect(matches('a/b', 'a/c')).toBe(false);
    expect(matches('a/b', 'a/bc')).toBe(false);
});

test('a path spelt exactly matches, and nothing longer or shorter', () => {
    expect(matches('phpunit.xml', 'phpunit.xml')).toBe(true);
    expect(matches('phpunit.xml', 'phpunit.xml.dist')).toBe(false);
    expect(matches('phpunit.xml', 'app/phpunit.xml')).toBe(false);
    expect(matches('phpunit.xml', 'phpunitaxml')).toBe(false);
    expect(matches('docs/#notes+(draft).md', 'docs/#notes+(draft).md')).toBe(true);
    expect(matches('[ab]\\{x}!', '[ab]\\{x}!')).toBe(true);
    expect(matches('[ab]', 'a')).toBe(false);
});

test('a star and a question mark stay within their segment', () => {
    expect(matches('config/*.php', 'config/app.php')).toBe(true);
    expect(matches('config/*.php', 'config/.php')).toBe(true);
    expect(matches('config/*.php', 'config/cache/app.php')).toBe(false);
    expect(matches('?.php', 'a.php')).toBe(true);
    expect(matches('?.php', 'ab.php')).toBe(false);
    expect(matches('a?b', 'a/b')).toBe(false);
    expect(matches('?', 'é')).toBe(true);
    expect(matches('??', 'é')).toBe(false);
    // A character past the basic plane is one character, two code units.
    expect(matches('?', '😀')).toBe(true);
    expect(matches('??', '😀')).toBe(false);
    expect(matches('*', '')).toBe(true);
    expect(matches('*', '.env')).toBe(true);
});

test('a deep segment takes any number of segments, as gitignore reads it', () => {
    expect(matches('bootstrap/**', 'bootstrap/app.php')).toBe(true);
    expect(matches('bootstrap/**', 'bootstrap/cache/packages.php')).toBe(true);
    expect(matches('bootstrap/**', 'bootstrap/')).toBe(true);
    expect(matches('bootstrap/**', 'bootstrap')).toBe(false);
    expect(matches('**/*.php', 'Kernel.php')).toBe(true);
    expect(matches('**/*.php', 'app/Http/Kernel.php')).toBe(true);
    expect(matches('**/*.php', 'app/Http/Kernel.phpx')).toBe(false);
    for (const path of ['a/b', 'a/x/b', 'a/x/y/b']) {
        expect(matches('a/**/b', path)).toBe(true);
    }
    expect(matches('a/**/b', 'a/xb')).toBe(false);
    expect(matches('a/**/b', 'ab')).toBe(false);
    expect(matches('**', '')).toBe(true);
    expect(matches('**', 'a/b/c')).toBe(true);
    expect(matches('**/**/x', 'x')).toBe(true);
    expect(matches('a/**/**/b', 'a/b')).toBe(true);
});

test('stars that are not a whole segment are one star', () => {
    expect(matches('a**', 'a/b/c')).toBe(false);
    expect(matches('a**', 'abc')).toBe(true);
    expect(matches('***', 'abc')).toBe(true);
    expect(matches('***', 'a/b')).toBe(false);
    expect(matches('**a', 'x/a')).toBe(false);
});

test('without deep segments, a path matches with as many segments as the glob', () => {
    for (const [claim, matched] of [
        ['org/x', true],
        ['org/', true],
        ['org/a/b', false],
        ['org-evil/x', false],
        ['Org/x', false],
        ['org', false],
        ['xorg/x', false],
        ['org/x/', false],
    ] as const) {
        expect(within('org/*', claim), claim).toBe(matched);
    }
    expect(within('refs/tags/v?.*', 'refs/tags/v1.2')).toBe(true);
    expect(within('refs/tags/v?.*', 'refs/tags/v12.2')).toBe(false);
    expect(within('*', 'a/b')).toBe(false);
    expect(within('*/*', 'a/b')).toBe(true);
    expect(within('**', 'abc')).toBe(true);
    expect(within('**', 'a/b')).toBe(false);
    expect(within('org/**', 'org/a/b')).toBe(false);
});

test('a star stands for any run, and a question mark for one character', () => {
    for (const [glob, text, matched] of [
        ['*.*.*', '2.11.7', true],
        ['*.*.*', 'latest', false],
        ['*.*.*', '..', true],
        ['v?.?', 'v1.2', true],
        ['v?.?', 'v10.2', false],
        ['v?.?', 'v1.', false],
        ['', '', true],
        ['', '1', false],
        ['*a*', 'aa', true],
        ['*a*', 'bbb', false],
        ['*-alpine', '2.11.7-alpine3', false],
        ['a?c', 'ac', false],
        ['a*b*c', 'aXXbYc', true],
        ['a*b*c', 'aXXcYb', false],
    ] as const) {
        expect(within(glob, text), `${glob} ${text}`).toBe(matched);
    }
});

test('a long run of stars is answered at once', () => {
    // A glob of the longest, where the tests run plainly. Where every mutant runs them,
    // instrumented, a sixteenth of it asks the same: the work grows with the product of the two
    // lengths, and a glob that tried each way of splitting would not be answered at either.
    const part = quick(1, 16);
    const stars = 1024 / part;
    const glob = '*a'.repeat(stars);
    expect(within(glob, 'a'.repeat(stars - 1))).toBe(false);
    expect(within(glob, 'a'.repeat(stars))).toBe(true);
    const deep = `${'**/'.repeat(Math.floor(1365 / part))}b`;
    const path = 'a/'.repeat(2000 / part);
    expect(matches(deep, path)).toBe(false);
    expect(matches(deep, `${path}b`)).toBe(true);
});

test('a glob longer than is read is refused, by its bytes of UTF-8', () => {
    const longest = 'a'.repeat(MOST_BYTES);
    expect(Glob.new(longest).toString()).toBe(longest);
    const longer = `${longest}a`;
    let thrown: unknown;
    try {
        Glob.new(longer);
    } catch (error) {
        thrown = error;
    }
    expect(thrown).toEqual(new GlobError('too_long', MOST_BYTES + 1, MOST_BYTES));
    expect(thrown as GlobError).toHaveLength(MOST_BYTES + 1);
    // A caller raises the bound for globs longer than a path, or lowers it.
    const raised = new Options().limits(new Limits().bytes(MOST_BYTES * 4));
    expect(Glob.with(longer, raised).matches(longer)).toBe(true);
    const lowered = new Options().limits(new Limits().bytes(3));
    expect(refused(() => Glob.with('abcd', lowered))).toBe('too_long');
    expect(refused(() => Glob.with('éé', lowered))).toBe('too_long');
    expect(Glob.with('é', lowered).matches('é')).toBe(true);
    expect(new Limits().mostBytes()).toBe(MOST_BYTES);
    expect(new Limits().bytes(9).mostBytes()).toBe(9);
    expect(() => new Limits().bytes(-1)).toThrow(RangeError);
    expect(() => new Limits().product(0.5)).toThrow(RangeError);
    expect(() => new Limits().slot(Number.NaN)).toThrow(RangeError);
});

test('a glob knows the directory its paths are in and how deep they go', () => {
    for (const [glob, base, depth] of [
        ['packages/*', 'packages', 2],
        ['src/Modules/*/Package?', 'src/Modules', 4],
        ['libs/money', 'libs/money', 2],
        ['*/packages', '', 2],
        ['modules/**/composer.json', 'modules', undefined],
        ['modules/**', 'modules', undefined],
        ['', '', 1],
        ['a/b/', 'a/b/', 3],
    ] as const) {
        const read = Glob.new(glob);
        expect([read.base(), read.depth()], glob).toEqual([base, depth]);
    }
    const flat = Glob.with('org/**', new Options().deep(false));
    expect([flat.base(), flat.depth()]).toEqual(['org', 2]);
    const both = new Options().classes(true).escapes(true);
    for (const [glob, base, depth] of [
        ['a\\*b/c/*', 'a*b/c', 3],
        ['a/[bc]/d', 'a', 3],
        ['a/[bc/d', 'a/[bc/d', 3],
        ['a\\/b', 'a\\/b', 2],
        ['[x]', '', 1],
    ] as const) {
        const read = Glob.with(glob, both);
        expect([read.base(), read.depth()], glob).toEqual([base, depth]);
    }
    expect(Glob.new('x\\/[c]/*').base()).toBe('x\\/[c]');
});

test('a glob without wildcards is literal', () => {
    for (const [glob, literal] of [
        ['a/b', true],
        ['', true],
        ['a/*', false],
        ['?', false],
        ['**', false],
        ['[a]', true],
        ['a\\*', false],
    ] as const) {
        expect(Glob.new(glob).isLiteral(), glob).toBe(literal);
    }
    const both = new Options().classes(true).escapes(true);
    for (const [glob, literal] of [
        ['[a]', false],
        ['a\\*', true],
        ['a\\[b]', true],
        ['[ab', true],
    ] as const) {
        expect(Glob.with(glob, both).isLiteral(), glob).toBe(literal);
    }
    const escaped = Glob.with('a\\*b\\[x]', both);
    expect(escaped.matches('a*b[x]')).toBe(true);
    expect(escaped.matches('a\\*b\\[x]')).toBe(false);
});

test('a class takes its members and ranges, or with a negation every other', () => {
    const classes = (glob: string, path: string) =>
        Glob.with(glob, new Options().classes(true)).matches(path);
    expect(classes('[ab]', '[ab]')).toBe(false);
    expect(classes('[ab]', '')).toBe(false);
    expect(classes('[ab]', 'ab')).toBe(false);
    for (const [glob, taken, refusedPath] of [
        ['x[a-c]', 'xb', 'xd'],
        ['x[a-c]', 'xa', 'x-'],
        ['x[a-c]', 'xc', 'x`'],
        ['x[!a-c]', 'xd', 'xb'],
        ['x[^a-c]', 'xd', 'xa'],
        ['[]a]', ']', 'b'],
        ['[!]a]', 'b', ']'],
        ['[^]]', 'a', ']'],
        ['[a-]', '-', 'b'],
        ['[-a]', '-', 'b'],
        ['[.]env', '.env', 'xenv'],
        ['[é-ê]', 'ê', 'e'],
        ['[😀-😂]', '😁', '😃'],
        ['[a-a]', 'a', 'b'],
        ['[*?]', '*', 'a'],
        ['[!!]', 'a', '!'],
        ['[a!]', '!', 'b'],
        ['[a^]', '^', 'b'],
    ] as const) {
        expect(classes(glob, taken), `${glob} ${taken}`).toBe(true);
        expect(classes(glob, refusedPath), `${glob} ${refusedPath}`).toBe(false);
    }
    for (const path of ['a', 'b', 'z', 'y']) {
        expect(classes('[z-a]', path)).toBe(false);
    }
    expect(classes('[!z-a]', 'q')).toBe(true);
});

test('a character is its scalar value, past the BMP too, and no character is 0', () => {
    expect([point('a'), point('\u{1f600}'), point('')]).toEqual([0x61, 0x1f600, 0]);
});

test('a class never takes a slash, and ends within its segment', () => {
    const classes = (glob: string, path: string) =>
        Glob.with(glob, new Options().classes(true)).matches(path);
    expect(classes('a[!b]c', 'a/c')).toBe(false);
    expect(classes('a[!x]', 'a/')).toBe(false);
    expect(classes('a[/]b', 'a[/]b')).toBe(true);
    expect(classes('a[/]b', 'a/b')).toBe(false);
    expect(classes('[ab', '[ab')).toBe(true);
    expect(classes('[a/b]', '[a/b]')).toBe(true);
    expect(classes('[!]', '[!]')).toBe(true);
    expect(classes('[]', '[]')).toBe(true);
    expect(classes('[a-', '[a-')).toBe(true);
    expect(classes('**/[ab]/*', 'x/a/y')).toBe(true);
    expect(classes('**/[ab]/*', 'b/y')).toBe(true);
});

test('an escape takes the next character as itself, only where asked for', () => {
    expect(matches('a\\*', 'a\\x')).toBe(true);
    expect(matches('a\\*', 'a*')).toBe(false);
    const escapes = (glob: string, path: string) =>
        Glob.with(glob, new Options().escapes(true)).matches(path);
    expect(escapes('a\\*', 'a*')).toBe(true);
    expect(escapes('a\\*', 'ax')).toBe(false);
    expect(escapes('a\\?', 'a?')).toBe(true);
    expect(escapes('a\\?', 'ab')).toBe(false);
    expect(escapes('\\a\\b', 'ab')).toBe(true);
    expect(escapes('a\\\\', 'a\\')).toBe(true);
    expect(escapes('a\\', 'a\\')).toBe(true);
    expect(escapes('a\\', 'a')).toBe(false);
    expect(escapes('a\\/b', 'a\\/b')).toBe(true);
    expect(escapes('[ab]', '[ab]')).toBe(true);
    expect(escapes('\\**', '*x')).toBe(true);
    expect(escapes('\\**', 'x')).toBe(false);
    expect(escapes('\\**/x', '*/x')).toBe(true);
    expect(escapes('\\**/x', 'a/b/x')).toBe(false);
});

test('an escape inside a class takes the next character as a member', () => {
    for (const [glob, taken, refusedPath] of [
        ['[\\]]', ']', '\\'],
        ['[\\!a]', '!', 'b'],
        ['[\\^a]', '^', 'b'],
        ['[a\\-c]', '-', 'b'],
        ['[\\a-\\c]', 'b', 'd'],
        ['[\\\\]', '\\', 'a'],
        ['[\\\\a]', 'a', 'b'],
        ['x[!\\]]', 'xa', 'x]'],
    ] as const) {
        expect(read(glob, taken), `${glob} ${taken}`).toBe(true);
        expect(read(glob, refusedPath), `${glob} ${refusedPath}`).toBe(false);
    }
    expect(read('[a\\', '[a\\')).toBe(true);
    expect(read('[a-\\', '[a-\\')).toBe(true);
    expect(read('[\\', '[\\')).toBe(true);
    const classes = Glob.with('[\\]]', new Options().classes(true));
    expect(classes.matches('\\]')).toBe(true);
    expect(classes.matches(']')).toBe(false);
});

test('a glob is shown as it is written, and a half of a character as U+FFFD', () => {
    expect(Glob.new('src/**/*.rs').toString()).toBe('src/**/*.rs');
    expect(String(Glob.new('a\uD800'))).toBe('a\uFFFD');
    expect(matches('a?', 'a\uDC00')).toBe(true);
    expect(matches('a\uD800', 'a\uDFFF')).toBe(true);
    expect(matches('a\uFFFD', 'a\uD800')).toBe(true);
});

test('a path stays below its root unless it starts at one or climbs', () => {
    for (const [path, kept] of [
        ['a/b', undefined],
        ['', undefined],
        ['./a//b/', undefined],
        ['..a/b..', undefined],
        ['...', undefined],
        ['ab:c', undefined],
        ['1:b', undefined],
        ['a:b', 'absolute'],
        ['Z:b', 'absolute'],
        ['/etc', 'absolute'],
        ['\\server\\share', 'absolute'],
        ['C:/x', 'absolute'],
        ['a\\b', 'backslash'],
        ['..', 'parent'],
        ['a/../b', 'parent'],
        ['a/..', 'parent'],
        ['../a\\b', 'backslash'],
    ] as const) {
        expect(
            refused(() => {
                staysBelow(path);
            }),
            path,
        ).toBe(kept);
    }
});

test('a confined glob is refused where it leaves, and matches no path that does', () => {
    const confined = new Options().confined(true);
    expect(refused(() => Glob.with('../x/*', confined))).toBe('parent');
    expect(refused(() => Glob.with('/x/*', confined))).toBe('absolute');
    expect(refused(() => Glob.with('x\\*', confined))).toBe('backslash');
    expect(Glob.new('../x/*').matches('../x/a')).toBe(true);
    const glob = Glob.with('*/x', confined);
    expect(glob.matches('a/x')).toBe(true);
    expect(glob.matches('../x')).toBe(false);
    expect(Glob.new('*/x').matches('../x')).toBe(true);
    const all = Glob.with('**', confined);
    expect(all.matches('a/b')).toBe(true);
    expect(all.matches('/etc/passwd')).toBe(false);
    expect(all.matches('a/../../b')).toBe(false);
});

/**
 * Whether `text` matches `glob` with classes and escapes read as `classes` and `escapes` say,
 * worked out from the definition by trying every split, for globs without `/`.
 */
function referenceRead(
    glob: readonly string[],
    text: readonly string[],
    classes: boolean,
    escapes: boolean,
): boolean {
    const [first, ...rest] = glob;
    if (first === undefined) {
        return text.length === 0;
    }
    const one = (wanted: (character: string) => boolean, after: readonly string[]) =>
        text[0] !== undefined &&
        wanted(text[0]) &&
        referenceRead(after, text.slice(1), classes, escapes);
    if (first === '*') {
        return [...text.keys(), text.length].some((at) =>
            referenceRead(rest, text.slice(at), classes, escapes),
        );
    }
    if (first === '?') {
        return one((character) => character !== '/', rest);
    }
    if (first === '\\' && escapes) {
        const [taken, ...after] = rest;
        return taken === undefined
            ? one((character) => character === '\\', rest)
            : one((character) => character === taken, after);
    }
    const found = first === '[' && classes ? referenceClass(rest, escapes) : undefined;
    if (found !== undefined) {
        const [negated, members, after] = found;
        return one(
            (character) =>
                character !== '/' &&
                members.some(([low, high]) => low <= character && character <= high) !== negated,
            rest.slice(after),
        );
    }
    return one((character) => character === first, rest);
}

/** The class `rest` opens, where it closes: whether it is negated, its ranges, and its length. */
function referenceClass(
    rest: readonly string[],
    escapes: boolean,
): [boolean, [string, string][], number] | undefined {
    const negated = rest[0] === '!' || rest[0] === '^';
    const start = negated ? 1 : 0;
    let at = start;
    const members: [string, string][] = [];
    const member = (from: number): [string, number] | undefined => {
        const written = rest[from];
        if (escapes && written === '\\') {
            const next = rest[from + 1];
            return next === undefined ? undefined : [next, 2];
        }
        return written === undefined ? undefined : [written, 1];
    };
    for (;;) {
        if (rest[at] === undefined) {
            return undefined;
        }
        if (rest[at] === ']' && at > start) {
            return [negated, members, at + 1];
        }
        const low = member(at);
        if (low === undefined) {
            return undefined;
        }
        at += low[1];
        if (rest[at] === '-' && rest[at + 1] !== undefined && rest[at + 1] !== ']') {
            const high = member(at + 1);
            if (high === undefined) {
                return undefined;
            }
            at += 1 + high[1];
            members.push([low[0], high[0]]);
        } else {
            members.push([low[0], low[0]]);
        }
    }
}

test('every short class and escape matches every short path as its definition says', () => {
    const globs = textsOf(['a', 'b', '[', ']', '-', '!', '\\'], 4);
    const paths = textsOf(['a', 'b', '-', ']', '\\', '/', '['], 2);
    for (const [classes, escapes] of [
        [true, true],
        [true, false],
        [false, true],
        [false, false],
    ] as const) {
        const options = new Options().classes(classes).escapes(escapes);
        for (const glob of globs) {
            const read = Glob.with(glob, options);
            for (const path of paths) {
                const expected = referenceRead(
                    Array.from(glob),
                    Array.from(path),
                    classes,
                    escapes,
                );
                if (read.matches(path) !== expected) {
                    expect([glob, path, classes, escapes, read.matches(path)]).toEqual([
                        glob,
                        path,
                        classes,
                        escapes,
                        expected,
                    ]);
                }
            }
        }
    }
});

test('every short glob matches every short path as its definition says', () => {
    const globs = textsOf(['a', '/', '*', '?'], 5);
    const paths = textsOf(['a', 'b', '/'], 4);
    for (const deep of [true, false]) {
        for (const glob of globs) {
            const read = Glob.with(glob, new Options().deep(deep));
            for (const path of paths) {
                if (read.matches(path) !== reference(glob, path, deep)) {
                    expect([glob, path, deep, read.matches(path)]).toEqual([
                        glob,
                        path,
                        deep,
                        reference(glob, path, deep),
                    ]);
                }
            }
        }
    }
});

test('over a name, a slash is a character like any other', () => {
    const named = (glob: string, name: string) =>
        Glob.with(glob, new Options().segments(false).classes(true)).matches(name);
    for (const [glob, name, matched] of [
        ['review/*', 'review/1', true],
        ['review/*', 'review/a/b', true],
        ['review/?', 'review//', true],
        ['*', 'a/b/c', true],
        ['a?b', 'a/b', true],
        ['a[/]b', 'a/b', true],
        ['a[!x]b', 'a/b', true],
        ['a[!/]b', 'a/b', false],
        ['**', 'a/b', true],
        ['a/**/b', 'a/x/y/b', true],
        ['a/**/b', 'a/b', false],
        ['main', 'main/x', false],
    ] as const) {
        expect(named(glob, name), `${glob} ${name}`).toBe(matched);
    }
    const flat = Glob.with('release/v*/x', new Options().segments(false));
    expect([flat.base(), flat.depth()]).toEqual(['release/v', undefined]);
    const literal = Glob.with('a/b', new Options().segments(false));
    expect([literal.base(), literal.depth(), literal.isLiteral()]).toEqual([
        'a/b',
        undefined,
        true,
    ]);
    // Kept below its root, a name that leaves it is still matched by no glob.
    const kept = new Options().segments(false).confined(true);
    expect(Glob.with('*', kept).matches('../x')).toBe(false);
    expect(refused(() => Glob.with('../*', kept))).toBe('parent');
});

test('read strictly, a class written wrongly is refused', () => {
    const strict = new Options().classes(true).strict(true);
    for (const [glob, kind] of [
        ['a[b', 'unclosed'],
        ['[]', 'unclosed'],
        ['[!]', 'unclosed'],
        ['x/[ab/c]', 'unclosed'],
        ['[c-a]', 'backward'],
        ['[ac-a]', 'backward'],
        ['[!z-a]', 'backward'],
    ] as const) {
        expect(
            refused(() => Glob.with(glob, strict)),
            glob,
        ).toBe(kind);
        expect(
            refused(() => Glob.with(glob, strict.strict(false))),
            glob,
        ).toBeUndefined();
    }
    for (const glob of ['[]]', '[!]]', '[a-c]', '[a-a]', '[-]', '[a-]']) {
        expect(
            refused(() => Glob.with(glob, strict)),
            glob,
        ).toBeUndefined();
    }
    // Without classes there is no class to write wrongly.
    expect(refused(() => Glob.with('a[b', new Options().strict(true)))).toBeUndefined();
    const overAName = strict.segments(false);
    expect(Glob.with('a[b/c]', overAName).matches('a/')).toBe(true);
    expect(refused(() => Glob.with('a[b', overAName))).toBe('unclosed');
});

test('read strictly, a slot of an unknown form is refused where it is', () => {
    const strict = new Options().slots(true).strict(true);
    for (const [glob, at] of [
        ['{to:wrod}', 0],
        ['a/b{to:Word}', 3],
        ['é/{w:words}', 3],
        ['{a}/{b:word}/{c:x1_}', 13],
    ] as const) {
        for (const options of [strict, strict.segments(false)]) {
            let thrown: unknown;
            try {
                Glob.with(glob, options);
            } catch (error) {
                thrown = error;
            }
            expect(thrown, glob).toBeInstanceOf(GlobError);
            expect([(thrown as GlobError).kind, (thrown as GlobError).at], glob).toEqual([
                'unknown_form',
                at,
            ]);
        }
        // Read as `fnmatch` reads it, it stands for itself.
        expect(Glob.with(glob, strict.strict(false)).matches(glob), glob).toBe(true);
    }
    // Only a name and a form, closed, is a form: anything else stands for itself, strict or not.
    for (const glob of ['{}', '{w:}', '{:word}', '{w:word', '{w:a-b}', '{w:word:x}', '{w word}']) {
        const read = Glob.with(glob, strict);
        expect([read.isLiteral(), read.matches(glob)], glob).toEqual([true, true]);
    }
    expect(refused(() => Glob.with('{w:word}', strict))).toBeUndefined();
    // Without slots there is no slot to write wrongly.
    expect(Glob.with('{to:wrod}', new Options().strict(true)).isLiteral()).toBe(true);
});

test('a glob counts the characters every path it matches holds', () => {
    for (const [glob, characters] of [
        ['src/*.rs', 7],
        ['*.rs', 3],
        ['src/lib.rs', 10],
        ['**/b', 1],
        ['a/**/b', 3],
        ['a/**', 2],
        ['**', 0],
        ['', 0],
        ['a?b', 2],
        ['[ab]c', 1],
    ] as const) {
        expect(Glob.with(glob, new Options().classes(true)).literalCharacters(), glob).toBe(
            characters,
        );
    }
    expect(Glob.with('a\\*b', new Options().escapes(true)).literalCharacters()).toBe(3);
    expect(Glob.with('a/**/b', new Options().deep(false)).literalCharacters()).toBe(4);
    expect(Glob.with('a/**/b', new Options().segments(false)).literalCharacters()).toBe(4);
});

test('a class as a set is its ranges in order, none touching, and takes what it takes', () => {
    for (const written of [
        'a-cx-z]',
        'a-cd-f]',
        'x-za-c]',
        'a-mc-f]',
        'a-cc-b]',
        'z-a]',
        '\0-a]',
        '\0-\uD7FE]',
        'a-ce-gx-z]',
        '/]',
        '.-0]',
        '\uD7FF-\uE000]',
        '\uE000-\u{10FFFF}]',
    ]) {
        for (const negated of [false, true]) {
            const text = negated ? `!${written}` : written;
            const [found] = readClass(Array.from(text), 0, false) ?? [new Class(false, [])];
            for (const segments of [false, true]) {
                const set = found.set(segments);
                for (const [at, [low, high]] of set.entries()) {
                    expect(low <= high, text).toBe(true);
                    const next = set[at + 1];
                    if (next !== undefined) {
                        expect(high + 1 < next[0], text).toBe(true);
                    }
                }
                // Each range of these classes begins and ends in one of these windows, so a value
                // between them is held as its neighbours are.
                const edges = [
                    ...Array.from({ length: 0x201 }, (_, at) => at),
                    ...Array.from({ length: 0xa01 }, (_, at) => 0xd700 + at),
                    ...Array.from({ length: 0x100 }, (_, at) => 0x10_ff00 + at),
                ];
                for (const value of edges) {
                    const held = set.some(([low, high]) => low <= value && value <= high);
                    const surrogate = value >= 0xd800 && value <= 0xdfff;
                    const taken = !surrogate && found.takes(String.fromCodePoint(value), segments);
                    if (held !== taken) {
                        expect([text, segments, value, held]).toEqual([
                            text,
                            segments,
                            value,
                            taken,
                        ]);
                    }
                }
            }
        }
    }
});

test('ranges are put in order and joined, and cut out of one another', () => {
    expect(
        normal([
            [5, 9],
            [1, 3],
            [4, 4],
            [20, 30],
            [9, 2],
        ]),
    ).toEqual([
        [1, 9],
        [20, 30],
    ]);
    expect(
        normal([
            [1, 5],
            [1, 3],
        ]),
    ).toEqual([[1, 5]]);
    expect(
        normal([
            [1, 3],
            [5, 6],
        ]),
    ).toEqual([
        [1, 3],
        [5, 6],
    ]);
    expect(
        without(
            [[0, 10]],
            [
                [0, 0],
                [3, 4],
                [10, 12],
            ],
        ),
    ).toEqual([
        [1, 2],
        [5, 9],
    ]);
    expect(
        without(
            [
                [5, 6],
                [8, 9],
            ],
            [
                [1, 2],
                [6, 8],
            ],
        ),
    ).toEqual([
        [5, 5],
        [9, 9],
    ]);
    expect(without([[1, 2]], [])).toEqual([[1, 2]]);
});

test('a class is read up to its bracket, or not at all', () => {
    const at = (text: string, escapes = false) => readClass(Array.from(text), 0, escapes);
    expect(at('ab]x')?.[1]).toBe(3);
    expect(at('!]]')?.[1]).toBe(3);
    expect(at('a-c]')?.[0].ranges).toEqual([[97, 99]]);
    expect(at('a-]')?.[0].ranges).toEqual([
        [97, 97],
        [45, 45],
    ]);
    expect(at('\\]]', true)?.[0].ranges).toEqual([[93, 93]]);
    expect(at('\\]]', true)?.[1]).toBe(3);
    expect(at('a-\\]]', true)?.[0].ranges).toEqual([[97, 93]]);
    expect(at('ab')).toBeUndefined();
    expect(at('a-')).toBeUndefined();
    expect(at('a\\', true)).toBeUndefined();
    expect(at('a-\\', true)).toBeUndefined();
    expect(at('')).toBeUndefined();
    expect(new Class(false, [[1, 0]]).backward()).toBe(true);
    expect(new Class(false, [[0, 0]]).backward()).toBe(false);
});

test('options are made anew by each change, and the defaults read a path glob', () => {
    const plain = new Options();
    const deep = plain.deep(false);
    expect(plain.settings()).toEqual({
        deep: true,
        confined: false,
        segments: true,
        classes: false,
        questions: true,
        strict: false,
        escapes: false,
        slots: false,
        limits: new Limits(),
    });
    expect(deep.settings().deep).toBe(false);
    expect(plain.settings().deep).toBe(true);
    const all = plain
        .confined(true)
        .segments(false)
        .classes(true)
        .questions(false)
        .strict(true)
        .escapes(true)
        .slots(true)
        .limits(new Limits(1, 2, 3));
    expect(all.settings()).toEqual({
        deep: true,
        confined: true,
        segments: false,
        classes: true,
        questions: false,
        strict: true,
        escapes: true,
        slots: true,
        limits: new Limits(1, 2, 3),
    });
    const limits = new Limits(1, 2, 3);
    expect([limits.mostBytes(), limits.mostProduct(), limits.mostSlot()]).toEqual([1, 2, 3]);
    const changed = limits.bytes(4).product(5).slot(6);
    expect([changed.mostBytes(), changed.mostProduct(), changed.mostSlot()]).toEqual([4, 5, 6]);
    expect([limits.mostBytes(), limits.mostProduct(), limits.mostSlot()]).toEqual([1, 2, 3]);
});

test('a token holds nothing but what its step reads', () => {
    expect(token('one')).toEqual({
        kind: 'one',
        character: '',
        past: 0,
        class: new Class(false, []),
        name: '',
    });
    expect(token('one').class.takes('a', false)).toBe(false);
    const held = token('slot', { character: 'c', past: 3, class: new Class(true, []), name: 'n' });
    expect(held).toEqual({
        kind: 'slot',
        character: 'c',
        past: 3,
        class: new Class(true, []),
        name: 'n',
    });
});
