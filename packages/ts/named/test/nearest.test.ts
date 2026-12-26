import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { Budget, edits, nearest, within } from '../src/index.ts';

test("the standard budget is the Rust crate's", () => {
    expect(tables('named')['STANDARD_BUDGET']).toEqual({
        fewest: Budget.STANDARD.fewest(),
        letters_per_edit: Budget.STANDARD.lettersPerEdit(),
    });
});

test('the known name a misspelt one most likely meant is suggested', () => {
    const cases: [string, string, string[]][] = [
        ['newcode', 'newCode', ['uncovered', 'newCode', 'trees']],
        ['tress', 'trees', ['runner', 'trees']],
        ['co', 'ci', ['trees', 'ci']],
        ['abcxyf', 'abcdef', ['abcdef']],
        ['prePshBdgt', 'prePushBudget', ['watchBudget', 'prePushBudget']],
        ['max', 'may', ['may', 'mix']],
        ['abcdef', 'abcdxf', ['abxyef', 'abcdxf']],
        ['abcdef', 'abcdxf', ['abxyef', 'abcdxf', 'abcdyf']],
        ['trees', 'trees', ['tree', 'trees', 'treess']],
        ['abc', 'abcd', ['abcde', 'abcd']],
        ['abcdef', 'abcd', ['abc', 'abcd']],
        ['', 'a', ['ab', 'a']],
    ];
    for (const [name, meant, known] of cases) {
        expect(nearest(name, known), name).toBe(meant);
    }
});

test('nothing is suggested where no known name is close', () => {
    const cases: [string, string[]][] = [
        ['abc', ['ci']],
        // Two letters swapped are two edits, which only the last row of the count goes past.
        ['abc', ['acb']],
        ['abcde', ['abxye']],
        ['preBudgetPushed', ['prePushBudget']],
        ['workers', []],
        ['abc', ['abcde']],
        ['abcdef', ['abc']],
        ['', ['ab']],
    ];
    for (const [name, known] of cases) {
        expect(nearest(name, known), name).toBeUndefined();
    }
});

test('of equally near names, one the name begins wins, and then the first', () => {
    expect(nearest('Ki', ['kB', 'KiB'])).toBe('KiB');
    expect(nearest('gi', ['GB', 'GiB', 'Gib'])).toBe('GiB');
    expect(nearest('max', ['may', 'mix'])).toBe('may');
    expect(nearest('abcdef', ['abcdefg', 'abcdxf'])).toBe('abcdefg');
    expect(nearest('abcdef', ['abcdefgh', 'abcdxf'])).toBe('abcdxf');
    expect(nearest('abcdef', ['abcdxf', 'abcdefgh', 'abcdefg'])).toBe('abcdefg');
    expect(nearest('abcdef', ['abcdefg', 'abcdeg'])).toBe('abcdefg');
    expect(nearest('ab', ['ab', 'abc'])).toBe('ab');
    expect(nearest('abc', ['abcd', 'abcde'])).toBe('abcd');
    expect(nearest('abcdef', ['abcdefg', 'abcdefgh'])).toBe('abcdefg');
});

test('known names are read as they come, and the first of equals is the one', () => {
    function* known(): Generator<string> {
        yield 'mix';
        yield 'may';
    }
    expect(nearest('max', known())).toBe('mix');
    expect(nearest('cat', new Set(['bat', 'cut', 'car']))).toBe('bat');
});

test('only ASCII letters are folded, and the name is answered as it is known', () => {
    expect(nearest('NEWCODE', ['newCode'])).toBe('newCode');
    expect(nearest('Max', ['MAX', 'max'])).toBe('MAX');
    expect(nearest('ÉCOLE', ['école'])).toBe('école');
    expect(nearest('ÀÉ', ['àé'])).toBeUndefined();
    expect(nearest('K', ['k'])).toBe('k');
    expect(nearest('KKKK', ['kkkk'])).toBeUndefined();
});

test('a budget counts code points, and not UTF-16 units', () => {
    expect(nearest('🦀🦀🦀🦀🦀🦀', ['🦁🦁🦀🦀🦀🦀'])).toBe('🦁🦁🦀🦀🦀🦀');
    expect(nearest('🦀🦀🦀🦀🦀🦀', ['🦁🦁🦁🦀🦀🦀'])).toBeUndefined();
    expect(Budget.STANDARD.allows('🦀🦀🦀')).toBe(1);
    expect(Budget.STANDARD.allows('éééééé')).toBe(2);
});

test('the distance counts code points, and case', () => {
    expect(edits('kitten', 'sitting')).toBe(3);
    expect(edits('', 'abc')).toBe(3);
    expect(edits('abc', '')).toBe(3);
    expect(edits('', '')).toBe(0);
    expect(edits('flaw', 'lawn')).toBe(2);
    expect(edits('a', 'A')).toBe(1);
    expect(edits('🦀', '🐘')).toBe(1);
    expect(edits('🦀🦀', '🦁🦁')).toBe(2);
});

test('half a character is read as U+FFFD', () => {
    expect(edits('a\ud800', 'a�')).toBe(0);
    expect(edits('\udc00\ud800', '��')).toBe(0);
    expect(Budget.STANDARD.allows('\ud800\ud800\ud800\ud800\ud800\ud800')).toBe(2);
    expect(nearest('abc', ['ab\ud800'])).toBe('ab\ud800');
});

test('a budget allows its fewest or its share of the length', () => {
    const lengths = ['', 'abcde', 'abcdef', 'abcdefgh', 'abcdefghi'];
    expect(lengths.map((name) => Budget.STANDARD.allows(name))).toEqual([1, 1, 2, 2, 3]);
    expect(Budget.of(0, 0).allows('abcdefghi')).toBe(0);
    expect(Budget.of(2, 0).allows('abcdefghi')).toBe(2);
    expect(Budget.of(0, 4).allows('abcdefgh')).toBe(2);
    expect(Budget.of(5, 1).allows('abc')).toBe(5);
});

test('a budget that adds allows its fewest and its share of the length', () => {
    const adding = Budget.adding(2, 4);
    expect([adding.fewest(), adding.lettersPerEdit(), adding.adds()]).toEqual([2, 4, true]);
    expect([Budget.of(2, 4).adds(), Budget.STANDARD.adds()]).toEqual([false, false]);
    const names = ['', 'abc', 'abcd', 'abcdefg', 'abcdefgh'];
    expect(names.map((name) => adding.allows(name))).toEqual([2, 2, 3, 3, 4]);
    expect(Budget.adding(2, 0).allows('abcdefgh')).toBe(2);
    expect(nearest('abcd', ['axyz'], adding)).toBe('axyz');
    expect(nearest('abcd', ['axyz'], Budget.of(2, 4))).toBeUndefined();
    expect(() => Budget.adding(-1, 4)).toThrow(RangeError);
});

test('a tighter or a looser budget moves what is near', () => {
    expect(nearest('tress', ['trees'], Budget.of(0, 0))).toBeUndefined();
    expect(nearest('trees', ['trees'], Budget.of(0, 0))).toBe('trees');
    expect(nearest('abc', ['xyz'], Budget.of(3, 0))).toBe('xyz');
    expect(nearest('abc', ['xyz'], Budget.of(2, 0))).toBeUndefined();
    expect(nearest('abcd', ['abxy'], Budget.of(0, 2))).toBe('abxy');
});

test('a budget of what is no count is refused', () => {
    for (const [fewest, lettersPerEdit] of [
        [-1, 3],
        [1, -1],
        [1.5, 3],
        [1, Number.NaN],
    ] as const) {
        expect(() => Budget.of(fewest, lettersPerEdit)).toThrow(RangeError);
    }
});

test('a long name far from every known one is answered without counting it', () => {
    expect(nearest('a'.repeat(1 << 20), ['a', 'b'])).toBeUndefined();
});

test('a name found as it is ends the search, and no known name after it is read', () => {
    function* known(): Generator<string> {
        yield 'mix';
        yield 'MAX';
        throw new Error('a known name after an exact one was read');
    }
    expect(nearest('max', known())).toBe('MAX');
});

// Each of these would count a table of some billions of cells, which no test waits for.
test('a known name whose length alone is past the budget is passed over uncounted', () => {
    const asked = 'a'.repeat(1 << 12);
    expect(nearest(asked, [asked + 'b'.repeat(1 << 20)], Budget.of(0, 0))).toBeUndefined();
});

test('a count stops at the first row whose every cell is past the budget', () => {
    expect(nearest('a'.repeat(1 << 16), ['b'.repeat(1 << 16)], Budget.of(0, 0))).toBeUndefined();
});

test('a count within a small bound takes no more than the cells near the diagonal', () => {
    const long = Array.from('ab'.repeat(50_000));
    const changed = [...long.slice(0, 70_000), 'c', ...long.slice(70_001), 'd'];
    expect(within(long, changed, 2)).toBe(2);
    expect(within(long, changed, 1)).toBeUndefined();
});

test('a count within a bound answers as the whole count does', () => {
    const texts = ['', 'a', 'b', 'ab', 'ba', 'abc', 'cab', 'acb', 'bca', 'aab', 'abab', 'baba'];
    for (const one of texts) {
        for (const other of texts) {
            const whole = edits(one, other);
            for (let most = 0; most <= 4; most += 1) {
                expect(
                    within(Array.from(one), Array.from(other), most),
                    `${one} ${other} ${most}`,
                ).toBe(whole <= most ? whole : undefined);
            }
        }
    }
});

// Each of these would count some billions of cells, which no test waits for.
test('two texts whose lengths alone are too far apart are answered uncounted', () => {
    const one = Array.from({ length: 1 << 20 }, () => 'a');
    const other = Array.from({ length: (1 << 20) + 2001 }, () => 'a');
    expect(within(one, other, 2000)).toBeUndefined();
});

/**
 * `length` letters of `a` and `b`, each as a generator of random numbers from `seed` picks it, so
 * that two such are as far apart compared as they are with each letter taken for the other.
 */
function coinTosses(seed: number, length: number): string[] {
    let state = seed;
    return Array.from({ length }, () => {
        state = (Math.imul(state, 1_103_515_245) + 12_345) | 0;
        return state < 0 ? 'a' : 'b';
    });
}

test('a count within a bound stops at the first row whose every cell is past it', () => {
    expect(within(coinTosses(1, 1 << 20), coinTosses(2, 1 << 20), 1 << 11)).toBeUndefined();
});
