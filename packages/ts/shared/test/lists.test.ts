// A list grown, its largest and smallest number and the text of its code points, at any length.

import { expect, test } from 'vitest';

import { append, fromPoints, itemAt, largest, smallest } from '../src/index.ts';

/** More items than an engine takes as the arguments of one call. */
const MANY = 300_000;

test('an item a list is known to hold is that item, and one it does not hold is a fault', () => {
    expect(itemAt(['a', 'b'], 1)).toBe('b');
    expect(() => itemAt(['a'], 1)).toThrow(new RangeError('there is no item 1 of 1'));
    expect(() => itemAt(['a'], -1)).toThrow(new RangeError('there is no item -1 of 1'));
});

test('a list is grown by every item, in order, however many there are', () => {
    const list = [0];
    append(list, [1, 2]);
    append(list, new Set([3]));
    append(list, []);
    expect(list).toEqual([0, 1, 2, 3]);
    const long: number[] = [];
    append(
        long,
        Array.from({ length: MANY }, (_, at) => at),
    );
    expect([long.length, long[0], long[MANY - 1]]).toEqual([MANY, 0, MANY - 1]);
});

test('the largest and smallest of a list are found at any length, and the bound alone of none', () => {
    expect([largest([2, 7, -1]), smallest([2, 7, -1])]).toEqual([7, -1]);
    expect([largest([]), smallest([])]).toEqual([-Infinity, Infinity]);
    expect([largest([-3], 0), smallest([3], 0), largest([3], 0), smallest([-3], 0)]).toEqual([
        0, 0, 3, -3,
    ]);
    expect(largest([1, Number.NaN, 2])).toBeNaN();
    const many = Array.from({ length: MANY }, (_, at) => at);
    expect([largest(many), smallest(many)]).toEqual([MANY - 1, 0]);
});

test('code points are a text at any length', () => {
    expect(fromPoints([0x61, 0xe9, 0x1f600])).toBe('aé\u{1F600}');
    expect(fromPoints(Uint8Array.of(0x41, 0xff))).toBe('A\u00ff');
    expect(fromPoints([])).toBe('');
    expect(fromPoints(new Uint8Array(MANY).fill(0x61))).toBe('a'.repeat(MANY));
});
