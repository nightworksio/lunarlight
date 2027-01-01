// What a refusal says, whole: a caller is told what is wrong and what to do.
import { expect, test } from 'vitest';

import { Secret } from '@nightworksio/lunarlight-secret';

import { Learned, Redactor, RuleError } from '../src/index.ts';

test('a text that cannot replace a value is refused in the words of every language', () => {
    expect(() => new Redactor({ known: [{ value: 'hunter2', replacement: '*' }] })).toThrow(
        new RuleError(
            'replacement',
            'a text that replaces a known value cannot stand in its place; use one line of text, ' +
                '3 bytes or more, that holds no known value and neither begins nor ends as it or ' +
                'another marker does, such as [GONE]',
        ),
    );
});

test('a shortest known value that is no count is refused, and what was given is said', () => {
    for (const shortest of [0, 1.5, -1]) {
        expect(() => new Redactor({ shortestKnown: shortest })).toThrow(
            new RangeError(
                `the shortest known value is a whole number of characters above 0, and not ${shortest}`,
            ),
        );
    }
});

test('a secret in an object is said to be in one where its value is no text', () => {
    const value = new Secret(7 as unknown as string);
    expect(() => new Redactor({ known: [{ value }] })).toThrow(
        /^known value 0 is an object whose value is a number; /,
    );
});

test('no way to hold the values is set once one is learned', () => {
    for (const set of [
        (learned: Learned) => learned.timed({ now: () => new Date(0) }),
        (learned: Learned) => learned.forGood(),
        (learned: Learned) => learned.margin(1),
        (learned: Learned) => learned.retained(1),
        (learned: Learned) => learned.crowdedPast(1),
        (learned: Learned) => learned.spelled(),
    ]) {
        const learned = set(new Learned(4));
        learned.keep(new Secret('hunter2'));
        expect(() => set(learned), String(set)).toThrow(
            new TypeError('how the values are held is set before the first is learned'),
        );
    }
});

test('a flag in the place of a value is one where either of what it says has a value', () => {
    // The login of `-u` is one, and the key that is glued to it has none.
    expect(new Redactor().text('token: !x -uab:zq9x;password')).toBe(
        'token: !x [REDACTED][REDACTED]',
    );
});
