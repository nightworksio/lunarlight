import { describe, expect, test } from 'vitest';

import { JsonError, Limits, parse } from '../src/index.ts';

/** The reason `text` has no canonical form, and the byte it is refused at. */
function refused(text: string, integers?: 'exact' | 'rounded'): [string, number] {
    try {
        parse(text).canonical(integers);
    } catch (thrown) {
        const { kind, at } = thrown as JsonError;
        return [kind, at];
    }
    throw new Error(`${text} has a canonical form`);
}

describe('a canonical form', () => {
    test('sorts every object, however deep, by its keys’ UTF-16 code units', () => {
        expect(
            parse('{"b": [{"d": 1, "c": null}], "a": "x", "\u{10000}": 0, "｡": 1}').canonical(),
        ).toBe('{"a":"x","b":[{"c":null,"d":1}],"\u{10000}":0,"｡":1}');
        const deep = `${'['.repeat(20_000)}{"b": 1, "a": 2}${']'.repeat(20_000)}`;
        const limits = new Limits().depth(30_000);
        expect(parse(deep, limits).canonical()).toBe(
            `${'['.repeat(20_000)}{"a":2,"b":1}${']'.repeat(20_000)}`,
        );
    });

    test('writes integers exactly unless asked to round them', () => {
        expect(parse('[-12, -0, 1e2]').canonical()).toBe('[-12,0,100]');
        expect(refused('[1, -9007199254740993]')).toEqual(['inexact', 4]);
        expect(parse('[-9007199254740993]').canonical('rounded')).toBe('[-9007199254740992]');
        expect(refused('[0, 1e400]', 'rounded')).toEqual(['overflow', 4]);
    });

    test('refuses a key twice at the later of the first two, in sorted order', () => {
        expect(refused('{"b": 1, "a": 1, "b": 2, "a": 2, "a": 3}')).toEqual(['repeated', 25]);
        expect(refused('{"x": {"a": 1}, "y": {"a": 1, "a": 2}}')).toEqual(['repeated', 30]);
    });

    test('says why it has none', () => {
        for (const [text, says] of [
            ['1e400', 'a number is past the largest double'],
            ['9007199254740993', 'an integer reads as a double written otherwise'],
        ] as const) {
            expect(() => parse(text).canonical()).toThrow(says);
        }
    });

    test('meets its faults in the order it is written in', () => {
        expect(refused('{"b": {"c": 1, "c": 2}, "a": 1e400}')).toEqual(['overflow', 29]);
        expect(refused('{"a": {"c": 1, "c": 2}, "b": 1e400}')).toEqual(['repeated', 15]);
    });
});
