import { expect, test } from 'vitest';

import { textsOf } from '../../tools/texts.ts';
import { type Captures, Glob, GlobError, Limits, Options } from '../src/index.ts';

const slots = () => new Options().slots(true);

/** What `glob` throws filled from `captures` with `values`, or what it writes. */
function written(
    glob: Glob,
    captures: Captures | undefined,
    values: Readonly<Record<string, string>> = {},
): string {
    try {
        return glob.fill(captures ?? fail(), values);
    } catch (error) {
        expect(error).toBeInstanceOf(GlobError);
        return (error as GlobError).kind;
    }
}

function fail(): never {
    throw new Error('the path is not captured');
}

/** `glob` filled from its own captures of `path`, with `values`. */
function filled(glob: Glob, path: string, values: Readonly<Record<string, string>> = {}): string {
    return written(glob, glob.captures(path), values);
}

test('a slot given a value writes the path again with it', () => {
    const docs = Glob.with('docs/{locale}/**', slots());
    expect(filled(docs, 'docs/en/a/b.md', { locale: 'nl' })).toBe('docs/nl/a/b.md');
    const lang = Glob.with('lang/{locale}/{locale}.po', slots());
    expect(filled(lang, 'lang/en/en.po', { locale: 'pt-BR' })).toBe('lang/pt-BR/pt-BR.po');
    // A value for a name the glob has no slot of is passed over.
    expect(filled(docs, 'docs/en/a.md', { module: 'x', locale: 'de' })).toBe('docs/de/a.md');
    expect(filled(docs, 'docs/en/a.md', { constructor: 'x' })).toBe('docs/en/a.md');
    // A half of a character is written as U+FFFD, as Rust holds a string.
    expect(filled(docs, 'docs/en/a.md', { locale: '\uD800' })).toBe('docs/�/a.md');
});

test('without values, a path is written back as it was', () => {
    for (const [glob, path, options] of [
        ['src/**/*.rs', 'src/a/b/c.rs', new Options()],
        ['src/**/*.rs', 'src/c.rs', new Options()],
        ['**', 'a/b', new Options()],
        ['lang/??/*.php', 'lang/nl/auth.php', new Options()],
        ['a\\*[b-c]{s}', 'a*bxy', slots().classes(true).escapes(true)],
        ['v*', 'v1/2', new Options().segments(false)],
        ['a/b', 'a/b', new Options()],
        ['é/?', 'é/😀', new Options()],
    ] as const) {
        const read = Glob.with(glob, options);
        expect(filled(read, path), glob).toBe(path);
    }
});

test('captures of another glob fill one with its wildcards in order', () => {
    const captures = Glob.with('lang/{locale}/*.php', slots()).captures('lang/en/auth.php');
    const moved = Glob.with('resources/lang/{locale}/*.php', slots());
    expect(written(moved, captures, { locale: 'nl' })).toBe('resources/lang/nl/auth.php');
    // Fewer captures than wildcards: a run takes nothing, a `?` cannot.
    expect(written(Glob.with('a/*/*/**', slots()), captures)).toBe('a/en/auth/');
    const none = Glob.new('x').captures('x');
    expect(written(Glob.with('*/**/{s}', slots()), none)).toBe('/');
    expect(written(Glob.new('?'), none)).toBe('unfilled');
    expect(written(Glob.with('[ab]', new Options().classes(true)), none)).toBe('unfilled');
});

test('a text a wildcard does not take is refused', () => {
    const docs = Glob.with('docs/{locale}/*.md', slots());
    expect(filled(docs, 'docs/en/a.md', { locale: 'pt/BR' })).toBe('slash');
    const bounded = Glob.with('{s}', slots().limits(new Limits().slot(3)));
    expect(filled(bounded, 'abc', { s: 'aé' })).toBe('aé');
    expect(filled(bounded, 'abc', { s: 'abcé' })).toBe('slot_too_long');
    let thrown: unknown;
    try {
        bounded.fill(bounded.captures('abc') ?? fail(), { s: 'abcé' });
    } catch (error) {
        thrown = error;
    }
    expect([
        (thrown as GlobError).message,
        (thrown as GlobError).length,
        (thrown as GlobError).most,
    ]).toEqual(['a text given a slot is 5 bytes long, and a slot takes at most 3', 5, 3]);
    expect(
        [
            new GlobError('too_long', 1, 0),
            new GlobError('too_long', 2, 1),
            new GlobError('too_long', 3, 2),
            new GlobError('slot_too_long', 1, 0),
        ].map((error) => error.message),
    ).toEqual([
        'the glob is 1 byte long, and at most 0 are read',
        'the glob is 2 bytes long, and at most 1 is read',
        'the glob is 3 bytes long, and at most 2 are read',
        'a text given a slot is 1 byte long, and a slot takes at most 0',
    ]);
    // Over a name a `/` is a character like any other.
    const name = Glob.with('{branch}', slots().segments(false));
    expect(filled(name, 'main', { branch: 'review/1' })).toBe('review/1');
    // Captures of a glob whose wildcards take more than these do.
    const wide = Glob.with('*', new Options().segments(false));
    for (const [glob, path, refused] of [
        ['*', 'a/b', 'slash'],
        ['?', '/', 'slash'],
        ['?', 'ab', 'untaken'],
        ['?', '', 'untaken'],
        ['**/x', 'ab', 'untaken'],
        ['{s}', 'a/b', 'slash'],
    ] as const) {
        expect(written(Glob.with(glob, slots()), wide.captures(path)), `${glob} ${path}`).toBe(
            refused,
        );
    }
    const classes = Glob.with('[a-c]', new Options().classes(true));
    expect(written(classes, wide.captures('b'))).toBe('b');
    expect(written(classes, wide.captures('d'))).toBe('untaken');
    expect(written(classes, wide.captures('/'))).toBe('slash');
    const deep = Glob.new('**/x');
    expect(written(deep, wide.captures('a/b/'))).toBe('a/b/x');
    expect(written(deep, wide.captures(''))).toBe('x');
    expect(written(Glob.new('x/**'), wide.captures('a/b'))).toBe('x/a/b');
});

test('a word is written whole, with what ends it after it', () => {
    const title = Glob.with('* to {to:word}*', slots().segments(false));
    expect(filled(title, 'bump a to 1.2 now', { to: '2.0' })).toBe('bump a to 2.0 now');
    expect(filled(title, 'bump a to 1.2', { to: 'v/2' })).toBe('bump a to v/2');
    for (const value of ['', '2 0', '2\u00a00']) {
        expect(filled(title, 'bump a to 1.2', { to: value }), value).toBe('untaken');
    }
    // What follows a word may not go on with it.
    const captures = Glob.with('{a:word} x', slots()).captures('1 x');
    expect(written(Glob.with('{a:word}x', slots()), captures)).toBe('untaken');
    expect(written(Glob.with('{a:word} {b:word}', slots()), captures, { b: 'y' })).toBe('1 y');
    expect(written(Glob.with('{a:word}/x', slots()), captures)).toBe('1/x');
    // Over paths, it holds no `/`; with no text, it cannot be written.
    const path = Glob.with('{dir:word}/x', slots());
    expect(filled(path, 'a/x', { dir: 'a/b' })).toBe('slash');
    const none = Glob.new('x').captures('x');
    expect(written(path, none)).toBe('unfilled');
    expect(written(path, none, { dir: 'b' })).toBe('b/x');
    // It is of any length.
    const long = 'x'.repeat(4096);
    expect(filled(path, 'a/x', { dir: long })).toBe(`${long}/x`);
});

test('every short glob of words writes back what it captured', () => {
    const globs = textsOf(['a', ' ', '/', '*', '?', '{w:word}'], 3);
    const paths = textsOf(['a', ' ', '/'], 4);
    for (const options of [new Options(), new Options().segments(false)]) {
        for (const glob of globs) {
            const read = Glob.with(glob, options.slots(true));
            for (const path of paths) {
                const captures = read.captures(path);
                if (captures === undefined) {
                    continue;
                }
                expect(written(read, captures), glob).toBe(path);
                for (const value of ['', 'b', 'a b', 'a/']) {
                    const again = written(read, captures, { w: value });
                    if (again !== 'slash' && again !== 'untaken') {
                        expect(read.matches(again), `${glob} ${again}`).toBe(true);
                    }
                }
            }
        }
    }
});

test('a confined glob writes no path that leaves its root', () => {
    const confined = Glob.with('{dir}/x', slots().confined(true));
    expect(filled(confined, 'a/x', { dir: '..' })).toBe('parent');
    expect(filled(confined, 'a/x', { dir: 'b' })).toBe('b/x');
    expect(filled(Glob.with('{dir}/x', slots()), 'a/x', { dir: '..' })).toBe('../x');
});

test('every short glob writes back what it captured', () => {
    const globs = textsOf(['a', '/', '*', '?', '**', '{s}', '[ab]'], 3);
    const paths = textsOf(['a', 'b', '/'], 4);
    for (const options of [
        new Options(),
        new Options().deep(false),
        new Options().segments(false),
        new Options().limits(new Limits().slot(1)),
    ]) {
        for (const glob of globs) {
            const read = Glob.with(glob, options.slots(true).classes(true));
            for (const path of paths) {
                const captures = read.captures(path);
                if (captures === undefined) {
                    continue;
                }
                expect(written(read, captures), glob).toBe(path);
                for (const value of ['', 'b', 'ab', 'a/']) {
                    const again = written(read, captures, { s: value });
                    if (again !== 'slash' && again !== 'slot_too_long') {
                        expect(read.matches(again), `${glob} ${again}`).toBe(true);
                    }
                }
            }
        }
    }
});
