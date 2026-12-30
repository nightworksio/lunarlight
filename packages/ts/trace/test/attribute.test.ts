import { inspect } from 'node:util';

import { Redactor } from '@nightworksio/lunarlight-redact';
import { Said, list, privately, publicly, text, whole } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import { Attribute, Double, type Scrub, type Value, held } from '../src/index.ts';
import { cut, unfinite } from '../src/attribute.ts';

const SHIPPED = new Redactor();

test('a value is held as the kind it is', () => {
    expect(held('a')).toEqual({ kind: 'text', value: 'a' });
    expect(held(true)).toEqual({ kind: 'bool', value: true });
    expect(held(7)).toEqual({ kind: 'int', value: 7n });
    expect(held(-7n)).toEqual({ kind: 'int', value: -7n });
    expect(held(0.5)).toEqual({ kind: 'double', value: 0.5 });
    expect(held(new Double(2))).toEqual({ kind: 'double', value: 2 });
    expect(() => held(2n ** 63n)).toThrow(RangeError);
    expect(() => held(-(2n ** 63n) - 1n)).toThrow(
        '-9223372036854775809 is past what a whole number of 64 bits holds',
    );
    // The bounds themselves are held.
    expect(held(2n ** 63n - 1n)).toEqual({ kind: 'int', value: 2n ** 63n - 1n });
    expect(held(-(2n ** 63n))).toEqual({ kind: 'int', value: -(2n ** 63n) });
});

test('a double that is no number is named as proto3’s JSON writes it', () => {
    expect([NaN, Infinity, -Infinity, 1.5].map(unfinite)).toEqual([
        'NaN',
        'Infinity',
        '-Infinity',
        undefined,
    ]);
});

test('an attribute is kept as the redactor leaves it, its text cut at a character’s edge', () => {
    const kept = (key: string, value: Parameters<typeof Attribute.scrubbed>[2], most = 64) =>
        Attribute.scrubbed(SHIPPED, key, value, most);
    expect(kept('token', 12n).value()).toBe('[REDACTED]');
    expect(kept('size', 12n).value()).toBe(12n);
    expect(kept('ratio', NaN).value()).toEqual(new Double(NaN));
    expect(kept('ratio', -Infinity).held()).toEqual({ kind: 'double', value: -Infinity });
    expect(kept('ratio', Infinity).held()).toEqual({ kind: 'double', value: Infinity });
    expect(kept('name', 'héllo', 2).value()).toBe('h');
    expect(kept('name', '😀😀', 5).value()).toBe('😀');
    expect(kept('__proto__', 'x').value()).toBe('x');
    expect(cut('abc', 0)).toBe('');
    // A redactor that leaves no object, or no text, is what is kept.
    const whole: Scrub = { text: (text) => text, value: () => '[TOO MANY]' };
    expect(Attribute.scrubbed(whole, 'a', 'b', 64).value()).toBe('[TOO MANY]');
    const numbered: Scrub = { text: (text) => text, value: () => ({ a: 1 }) };
    expect(Attribute.scrubbed(numbered, 'a', 'b', 64).value()).toBe('1');
    const nothing: Scrub = { text: (text) => text, value: () => null };
    expect(Attribute.scrubbed(nothing, 'a', 'b', 64).value()).toBe('null');
});

test('two attributes are the same where their keys, kinds and values are, and show no value', () => {
    const one = Attribute.scrubbed(SHIPPED, 'a', 1n, 64);
    expect(one.equals(Attribute.scrubbed(SHIPPED, 'a', 1n, 64))).toBe(true);
    expect(one.equals(Attribute.scrubbed(SHIPPED, 'b', 1n, 64))).toBe(false);
    expect(one.equals(Attribute.scrubbed(SHIPPED, 'a', new Double(1), 64))).toBe(false);
    expect(one.equals(Attribute.scrubbed(SHIPPED, 'a', 2n, 64))).toBe(false);
    const secret = Attribute.scrubbed(SHIPPED, 'note', 'hunter2', 64);
    expect([JSON.stringify(secret), inspect(secret)]).toEqual([
        '"note: text"',
        "Attribute { shown: 'note: text' }",
    ]);
});

test('a list is held as values of one kind, of doubles where any number is one', () => {
    expect(held(['a', 'b'])).toEqual({
        kind: 'list',
        value: [
            { kind: 'text', value: 'a' },
            { kind: 'text', value: 'b' },
        ],
    });
    expect(held([1, 2n])).toEqual({
        kind: 'list',
        value: [
            { kind: 'int', value: 1n },
            { kind: 'int', value: 2n },
        ],
    });
    expect(held([1, 0.5])).toEqual({
        kind: 'list',
        value: [
            { kind: 'double', value: 1 },
            { kind: 'double', value: 0.5 },
        ],
    });
    expect(held([-0, 0.5, 2n]).value).toEqual([
        { kind: 'double', value: -0 },
        { kind: 'double', value: 0.5 },
        { kind: 'double', value: 2 },
    ]);
    expect(held([0.5]).value).toEqual([{ kind: 'double', value: 0.5 }]);
    expect(held([true]).value).toEqual([{ kind: 'bool', value: true }]);
    expect(held([]).value).toEqual([]);
    const several: Value[] = [
        ['a', 1],
        [true, 1],
        [true, 0.5],
        ['a', 0.5],
        [1, 0.5, 'a'],
    ];
    for (const mixed of several) {
        expect(() => held(mixed)).toThrow(new TypeError('a list holds values of one kind'));
    }
});

test('a list is kept as the redactor leaves each of its values', () => {
    const kept = (key: string, value: Value) => Attribute.scrubbed(SHIPPED, key, value, 64).value();
    expect(kept('note.tags', ['a', 'b'])).toEqual(['a', 'b']);
    expect(kept('note.links', ['a', 'password=swordfish'])).toEqual(['a', 'password=[REDACTED]']);
    expect(kept('note.sizes', [1, 2])).toEqual([1n, 2n]);
    expect(kept('note.weights', [0.5, NaN])).toEqual([new Double(0.5), new Double(NaN)]);
    expect(kept('token', [1, 2])).toBe('[REDACTED]');
    const left = (value: unknown): Scrub => ({
        text: (text) => text,
        value: () => ({ a: value }),
    });
    const of = (value: unknown) => Attribute.scrubbed(left(value), 'a', [1, 2], 64).value();
    // What a redactor leaves that is neither the list nor one of texts is the text it wrote.
    expect(of([1n, 2n])).toEqual([1n, 2n]);
    expect(of(['x', 'y'])).toEqual(['x', 'y']);
    expect(of(['x', 1])).toBe('["x",1]');
    expect(of(['x'])).toEqual(['x']);
    expect(of([])).toEqual([]);
    expect(Attribute.scrubbed(left([1]), 'a', 'b', 64).value()).toBe('[1]');
    // A text is no list, whatever its characters are.
    expect(Attribute.scrubbed(left('xy'), 'a', ['x', 'y'], 64).value()).toBe('xy');
});

test('a list is cut to the values that fit whole', () => {
    const cutTo = (value: Value, most: number) =>
        Attribute.scrubbed(SHIPPED, 'k', value, most).value();
    // Each text takes its bytes of UTF-8 and one more.
    expect(cutTo(['a', 'b', 'c'], 5)).toEqual(['a', 'b']);
    expect(cutTo(['a', 'b'], 4)).toEqual(['a', 'b']);
    expect(cutTo(['a', 'b'], 3)).toEqual(['a']);
    expect(cutTo(['é', 'b'], 3)).toEqual(['é']);
    expect(cutTo(['é', 'b'], 2)).toEqual([]);
    expect(cutTo(['', '', ''], 2)).toEqual(['', '']);
    expect(cutTo(['abcd', ''], 4)).toEqual([]);
    // Any other value takes eight.
    expect(cutTo([1, 2, 3], 23)).toEqual([1n, 2n]);
    expect(cutTo([true, false], 16)).toEqual([true, false]);
});

test('two lists are the same where their values are, and one shows its kind alone', () => {
    const of = (value: Value, key = 'a') => Attribute.scrubbed(SHIPPED, key, value, 64);
    expect(of([1, 2]).equals(of([1n, 2n]))).toBe(true);
    expect(of([1, 2]).equals(of([1, 3]))).toBe(false);
    expect(of([1, 2]).equals(of([1]))).toBe(false);
    expect(of([1]).equals(of([1, 2]))).toBe(false);
    expect(of([1]).equals(of([1], 'b'))).toBe(false);
    expect(of([1]).equals(of(1))).toBe(false);
    expect(of(1).equals(of([1]))).toBe(false);
    expect(of([1]).toJSON()).toBe('a: list');
});

test('what an error said is told by the fields it is, each a value', () => {
    const said = new Said('acme.name.too_long', [
        publicly('most', whole(8)),
        publicly('names', list(['ada'])),
        privately('name', text('s3cret')),
    ]);
    const told = said.fields().map(([key, value]) => [key, held(value)]);
    expect(told).toEqual([
        ['message.id', { kind: 'text', value: 'acme.name.too_long' }],
        ['message.arguments.most', { kind: 'int', value: 8n }],
        ['message.arguments.names', { kind: 'list', value: [{ kind: 'text', value: 'ada' }] }],
    ]);
});
