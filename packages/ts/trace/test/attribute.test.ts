import { inspect } from 'node:util';

import { Redactor } from '@nightworksio/lunarlight-redact';
import { expect, test } from 'vitest';

import { Attribute, Double, type Scrub, held } from '../src/index.ts';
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
