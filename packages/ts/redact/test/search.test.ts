import { expect, test } from 'vitest';

import { Exact } from '../src/exact.ts';
import { Filter, MOST_STATES } from '../src/filter.ts';
import { Pattern } from '../src/pattern.ts';
import { numbers } from './numbers.ts';
import { utf8 } from './texts.ts';

test('every text is found, also within and over another', () => {
    const below = numbers(0x51ed_270b);
    const word = (longest: number) =>
        Array.from({ length: below(longest) + 1 }, () => 'abc'.charAt(below(3))).join('');
    for (let turn = 0; turn < 300; turn++) {
        const texts = Array.from({ length: below(6) }, () => word(4));
        const text = word(30);
        const found = new Exact(texts.map(utf8))
            .found(utf8(text))
            .map(({ which, range }) => `${which} ${range.join(' ')}`);
        const expected = texts.flatMap((known, which) =>
            Array.from(text, (_, at) => at)
                .filter((at) => text.startsWith(known, at))
                .map((at) => `${which} ${at} ${at + known.length}`),
        );
        expect(found.sort(), `${texts.join()} in ${text}`).toEqual(expected.sort());
    }
});

/** More states than are kept, so they are made again and again. */
test('a filter misses nothing that one of its patterns finds', () => {
    const below = numbers(0x2545_f491);
    const patterns = ['a[ab]{12}c', '^bab', 'cc$', 'b{0}cab'].map((source) => new Pattern(source));
    const filter = new Filter(patterns);
    let missed = 0;
    let left = 0;
    let most = 0;
    for (let turn = 0; turn < 3_000; turn++) {
        const letters = turn % 2 === 0 ? 'ab' : 'aaabbbc';
        const text = utf8(
            Array.from({ length: below(40) }, () => letters.charAt(below(letters.length))).join(''),
        );
        const passes = filter.test(text);
        missed += !passes && patterns.some((pattern) => pattern.test(text)) ? 1 : 0;
        left += passes ? 0 : 1;
        most = Math.max(most, filter.size);
    }
    expect(missed).toBe(0);
    expect(left).toBeGreaterThan(0);
    // It came near as many states as it keeps, and held no more.
    expect(most).toBeGreaterThan(MOST_STATES - 10);
    expect(most).toBeLessThanOrEqual(MOST_STATES);
});

test('a filter says no where no pattern can be', () => {
    const filter = new Filter([new Pattern('ab')]);
    expect(filter.test(utf8('xxxxxxxx'))).toBe(false);
    expect(filter.test(utf8('xxab'))).toBe(true);
});

test('a filter keeps each state it has been in, once', () => {
    const filter = new Filter([new Pattern('abc')]);
    // Before an `a`, after it, and after `ab`: an `x` goes back to the first.
    filter.test(utf8('xabx'));
    expect(filter.size).toBe(3);
    filter.test(utf8('xabx'));
    expect(filter.size).toBe(3);
});
