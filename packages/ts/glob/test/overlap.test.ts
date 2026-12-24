import { expect, test } from 'vitest';

import { Glob, Limits, MOST_BYTES, MOST_PRODUCT, Options } from '../src/index.ts';
import { Row, meet } from '../src/overlap.ts';
import { quick } from '../../tools/quick.ts';
import { textsOf } from '../../tools/texts.ts';

/** Whether the two globs overlap, read with `options`, either way round. */
function overlap(one: string, other: string, options: Options): boolean {
    const [mine, theirs] = [Glob.with(one, options), Glob.with(other, options)];
    const both = mine.overlaps(theirs);
    expect(theirs.overlaps(mine), `${one} ${other}`).toBe(both);
    return both;
}

test('two globs overlap where one path matches both', () => {
    const paths = new Options().classes(true);
    for (const [one, other, shared] of [
        ['src/*.rs', 'src/lib.*', true],
        ['src/*.rs', 'tests/*.rs', false],
        ['src/**', 'src/a/b/c.rs', true],
        ['**/b', 'b', true],
        ['**/b', 'a/c', false],
        ['a/*', 'a/b/c', false],
        ['a/**/c', 'a/b/c', true],
        ['*', 'a/b', false],
        ['[a-c]x', '[c-e]x', true],
        ['[a-b]x', '[c-e]x', false],
        ['[!a]', 'a', false],
        ['[!a]', '[ab]', true],
        ['[!a]', '/', false],
        ['?', '/', false],
        ['a?c', 'a/c', false],
        ['', '', true],
        ['', '*', true],
        ['', '?', false],
        ['x*y*z', '*q*', true],
        ['a', 'b', false],
        ['é', '?', true],
        ['😀', '[😀-😂]', true],
    ] as const) {
        expect(overlap(one, other, paths), `${one} ${other}`).toBe(shared);
    }
    const names = new Options().segments(false).classes(true);
    for (const [one, other, shared] of [
        ['*', 'a/b', true],
        ['a?c', 'a/c', true],
        ['[!a]', '/', true],
        ['review/*', '*/1', true],
        ['review/*', 'main', false],
    ] as const) {
        expect(overlap(one, other, names), `${one} ${other}`).toBe(shared);
    }
});

test('two globs overlap exactly where some short path matches both', () => {
    const alphabet = ['a', 'b', '/'];
    const wildcards = ['a', '*', '?', '/'];
    for (const options of [
        new Options(),
        new Options().deep(false),
        new Options().segments(false),
    ]) {
        const read = (globs: string[]) => globs.map((glob) => Glob.with(glob, options));
        // A shortest path both match takes a character of one glob or the other at each step, so
        // globs of two characters that share a path share one of four at most, and the answer is
        // exact.
        const [short, paths] = [read(textsOf(wildcards, 2)), textsOf(alphabet, 4)];
        for (const one of short) {
            for (const other of short) {
                const shared = paths.some((path) => one.matches(path) && other.matches(path));
                if (one.overlaps(other) !== shared) {
                    expect([one.toString(), other.toString(), one.overlaps(other)]).toEqual([
                        one.toString(),
                        other.toString(),
                        shared,
                    ]);
                }
            }
        }
        // Longer globs that share a short path overlap.
        const [longer, few] = [read(textsOf(wildcards, 3)), textsOf(alphabet, 3)];
        for (const one of longer) {
            for (const other of longer) {
                if (few.some((path) => one.matches(path) && other.matches(path))) {
                    expect(one.overlaps(other), `${one.toString()} ${other.toString()}`).toBe(true);
                }
            }
        }
    }
});

test('no path holds a surrogate, so no two globs meet on one', () => {
    const classes = new Options().classes(true);
    // Each takes U+D7FF and U+E000 alone of the code points either side of the surrogates, which the
    // other leaves out.
    for (const [one, other, shared] of [
        ['[퟿-]', '[!퟿]', false],
        ['[퟿-]', '[!퟿]', true],
        ['[퟿-]', '?', true],
        ['[!퟿]', '*', true],
    ] as const) {
        expect(overlap(one, other, classes), `${one} ${other}`).toBe(shared);
    }
    expect(overlap('[퟿-]', '[!퟿]', classes.segments(false))).toBe(false);
});

test('two globs of the longest are compared exactly', () => {
    // Each run of `*a` meets each of `*b`, so nearly every pair of places is reached before the
    // last characters part the two. Where every mutant runs the tests, globs of a sixteenth of the
    // longest ask it: the bound itself is asked by the test past it.
    const length = quick(MOST_BYTES, MOST_BYTES / 16);
    const half = length / 2 - 1;
    const one = Glob.new(`${'*a'.repeat(half)}x`);
    expect(one.overlaps(Glob.new(`${'*b'.repeat(half)}y`))).toBe(false);
    expect(one.overlaps(Glob.new(`${'*b'.repeat(half)}*x`))).toBe(true);
    expect(MOST_PRODUCT).toBe((MOST_BYTES + 1) * (MOST_BYTES + 1));
    const longest = Glob.new('a'.repeat(length));
    expect(longest.overlaps(Glob.new('b'.repeat(length)))).toBe(false);
});

test('past their bound, two globs are said to overlap', () => {
    const lowered = (product: number) => new Options().limits(new Limits().product(product));
    expect(Glob.with('a', lowered(4)).overlaps(Glob.with('b', lowered(4)))).toBe(false);
    const [a, b] = [Glob.with('a', lowered(3)), Glob.new('b')];
    // The lower bound of the two holds, either way round.
    expect([a.overlaps(b), b.overlaps(a)]).toEqual([true, true]);
    // The product is of bytes of UTF-8.
    const [é, è] = [Glob.with('é', lowered(6)), Glob.with('è', lowered(6))];
    expect(é.overlaps(è)).toBe(true);
    expect(Glob.with('é', lowered(9)).overlaps(Glob.with('è', lowered(9)))).toBe(false);
    // A long glob is compared without holding a place for every pair: its rows are kept, not its
    // pairs.
    const long = 1 << 16;
    const lifted = new Options().limits(
        new Limits().bytes(Number.MAX_SAFE_INTEGER).product(Number.MAX_SAFE_INTEGER),
    );
    const many = Glob.with('a'.repeat(long), lifted);
    expect(many.overlaps(Glob.with('b'.repeat(long), lifted))).toBe(false);
    expect(many.overlaps(Glob.with('a'.repeat(long), lifted))).toBe(true);
});

test('a deep segment leaps rows ahead when two globs are compared', () => {
    for (const [one, other, shared] of [
        ['**/**/**/b', 'b', true],
        ['**/**/b', 'a/c/d/b', true],
        ['a/**/b/**/c', 'a/b/c', true],
        ['a/**/b/**/c', 'a/c', false],
        ['**/x/**', 'x', false],
        ['**/x/**', '*/*/x/*', true],
    ] as const) {
        expect(overlap(one, other, new Options()), `${one} ${other}`).toBe(shared);
    }
});

/** A row of 400 places, with the places `marked` reached. */
function row(marked: readonly number[]): Row {
    const made = new Row(400);
    for (const on of marked) {
        made.mark(on);
    }
    return made;
}

/** Every place of `row` that is reached, in order, as a sweep reads them. */
function swept(row: Row): number[] {
    const places: number[] = [];
    for (let on = row.next(0); on !== undefined; on = row.next(on + 1)) {
        places.push(on);
    }
    return places;
}

test('a row answers the places it reached from where it is asked', () => {
    const marked = row([5, 63, 64, 70, 330]);
    expect(marked.next(0)).toBe(5);
    expect(marked.next(5)).toBe(5);
    expect(marked.next(6)).toBe(63);
    expect(marked.next(65)).toBe(70);
    expect(marked.next(71)).toBe(330);
    expect(marked.next(331)).toBeUndefined();
    expect(marked.next(1000)).toBeUndefined();
    expect(row([]).next(0)).toBeUndefined();
    expect(swept(marked)).toEqual([5, 63, 64, 70, 330]);
    // Places marked out of order are answered in order.
    expect(swept(row([9, 2, 7]))).toEqual([2, 7, 9]);
});

test('a word overlaps as a star does, with a run of any length', () => {
    const slots = new Options().slots(true);
    expect(overlap('{w:word}', 'ab', slots)).toBe(true);
    expect(overlap('x{w:word}y', 'xabcy', slots)).toBe(true);
    expect(overlap('x{w:word}y', 'xabcz', slots)).toBe(false);
});

test('two sets meet where a range of each shares a value', () => {
    const [low, high] = [
        [
            [1, 2],
            [10, 12],
        ] as const,
        [
            [3, 9],
            [12, 20],
        ] as const,
    ];
    expect(meet(low, high)).toBe(true);
    expect(meet(high, low)).toBe(true);
    expect(
        meet(
            [
                [1, 2],
                [10, 11],
            ],
            high,
        ),
    ).toBe(false);
    expect(
        meet(high, [
            [1, 2],
            [10, 11],
        ]),
    ).toBe(false);
    expect(meet([], high)).toBe(false);
    expect(meet(high, [])).toBe(false);
    expect(meet([[5, 5]], [[5, 5]])).toBe(true);
    expect(meet([[4, 4]], [[5, 5]])).toBe(false);
    expect(meet([[6, 6]], [[5, 5]])).toBe(false);
    // A range that starts where the other ends, either way round.
    expect(meet([[5, 9]], [[5, 5]])).toBe(true);
    expect(meet([[5, 5]], [[5, 9]])).toBe(true);
    expect(meet([[1, 5]], [[5, 9]])).toBe(true);
    expect(meet([[5, 9]], [[1, 5]])).toBe(true);
});
