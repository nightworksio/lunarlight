// What a path keeps below its directory, beside what the vectors of `vectors/glob/kept/` ask: each
// test here is one a change to `keptBelow` fails.
import { expect, test } from 'vitest';

import { GlobError, type Kind, keptBelow, staysBelow } from '../src/index.ts';

/** The kind `run` is refused with, or nothing where it is not. */
function refused(run: () => unknown): Kind | undefined {
    try {
        run();
        return undefined;
    } catch (error) {
        expect(error).toBeInstanceOf(GlobError);
        return (error as GlobError).kind;
    }
}

test('a path keeps its segments but the empty ones and each dot', () => {
    for (const [path, kept] of [
        ['a', ['a']],
        ['a/b.txt', ['a', 'b.txt']],
        ['./a//b/', ['a', 'b']],
        ['./a//b/./c/', ['a', 'b', 'c']],
        ['a/./b', ['a', 'b']],
        ['a/..b/c..', ['a', '..b', 'c..']],
        ['.hidden/...', ['.hidden', '...']],
        ['caf\u00e9/\u65e5', ['caf\u00e9', '\u65e5']],
        ['a/ /b', ['a', ' ', 'b']],
        // The directory itself and an empty path keep no segment.
        ['', []],
        ['.', []],
        ['./', []],
        ['././/', []],
    ] as const) {
        expect(keptBelow(path), path).toEqual(kept);
    }
});

test('a path that leaves as it is written is refused as it is, before what it keeps', () => {
    for (const [path, left] of [
        ['/etc/passwd', 'absolute'],
        ['//', 'absolute'],
        ['\\etc', 'absolute'],
        ['C:\\Windows', 'absolute'],
        ['c:relative', 'absolute'],
        ['a\\b', 'backslash'],
        ['./a\\b', 'backslash'],
        ['..', 'parent'],
        ['../a', 'parent'],
        ['a/../b', 'parent'],
        ['./..', 'parent'],
        ['./C:\\x', 'backslash'],
        ['./C:/..', 'parent'],
    ] as const) {
        expect(
            refused(() => keptBelow(path)),
            path,
        ).toBe(left);
    }
});

test('a drive that passing over a dot leaves first is refused, and no other colon is', () => {
    for (const hidden of [
        './C:/Windows',
        './/./c:x',
        './C:x',
        '././/C:',
        './z:/./a',
        './A:',
        './Z:',
        './a:',
    ]) {
        // The written path only hides it.
        expect(
            refused(() => {
                staysBelow(hidden);
            }),
            hidden,
        ).toBeUndefined();
        expect(
            refused(() => keptBelow(hidden)),
            hidden,
        ).toBe('absolute');
    }
    for (const [path, kept] of [
        ['./ab:c', ['ab:c']],
        ['./a/C:x', ['a', 'C:x']],
        ['./:c', [':c']],
        ['./1:x', ['1:x']],
        // The characters either side of the letters are none.
        ['./@:x', ['@:x']],
        ['./[:x', ['[:x']],
        ['./`:x', ['`:x']],
        ['./{:x', ['{:x']],
        ['./\u00e9:x', ['\u00e9:x']],
        // One letter is a name, and a colon of the next segment its own.
        ['./C', ['C']],
        ['./C/:', ['C', ':']],
    ] as const) {
        expect(keptBelow(path), path).toEqual(kept);
    }
});

test('what is kept, joined, is kept as itself', () => {
    for (const path of ['a', './a//b/./c/', './ab:c', './a/C:x', '.hidden/...', 'a/ /b', '', '.']) {
        const kept = keptBelow(path);
        expect(keptBelow(kept.join('/')), path).toEqual(kept);
    }
});
