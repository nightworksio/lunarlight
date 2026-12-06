import { utf8 } from '@nightworksio/lunarlight-bytes';

import { expect, test } from 'vitest';

import { cut, json } from '../src/bytes.ts';

test('a text is cut at its first separator, wherever that is', () => {
    expect([cut('a=b=c', '='), cut('=a', '='), cut('a', '=')]).toEqual([
        ['a', 'b=c'],
        ['', 'a'],
        undefined,
    ]);
});

const read = (text: string): unknown => json(utf8(text));

const nested = (depth: number, open = '[', close = ']'): string =>
    open.repeat(depth) + close.repeat(depth);

test('JSON is read as deep as the Rust implementation reads it, and no deeper', () => {
    expect(read(nested(127))).toBeDefined();
    expect(read(nested(128))).toBeUndefined();
    expect(read(`{"a":${nested(126)}}`)).toBeDefined();
    expect(read(`{"a":${nested(127)}}`)).toBeUndefined();
});

test('only lists and objects that are still open count to the depth', () => {
    const closed = '[],'.repeat(200);
    expect(read(`[${closed}${nested(126)}]`)).toBeDefined();
    expect(read(`[${'{},'.repeat(200)}{}]`)).toBeDefined();
});

test('brackets within a string are not lists, and an escaped quote does not end it', () => {
    expect(read(`["${'['.repeat(200)}"]`)).toEqual(['['.repeat(200)]);
    expect(read(`["\\"${'['.repeat(200)}"]`)).toEqual([`"${'['.repeat(200)}`]);
    expect(read(`["\\\\",${nested(126)}]`)).toBeDefined();
    expect(read(`["\\\\",${nested(127)}]`)).toBeUndefined();
});

test('half of a character is refused, in a name as in a value, and a whole one is read', () => {
    expect(read('["\\ud800"]')).toBeUndefined();
    expect(read('["\\udc00"]')).toBeUndefined();
    expect(read('["\\udc00\\ud800"]')).toBeUndefined();
    expect(read('{"\\ud800":1}')).toBeUndefined();
    expect(read('{"\\udc00":1}')).toBeUndefined();
    expect(read('["\\ud83d\\ude00"]')).toEqual(['\u{1F600}']);
    expect(read('{"\\ud83d\\ude00":1}')).toEqual({ '\u{1F600}': 1 });
});

test('a number past the largest there is is refused, and one that rounds to zero is read', () => {
    expect(read('[1e400]')).toBeUndefined();
    expect(read('[-1e400]')).toBeUndefined();
    expect(read('{"a":1e400}')).toBeUndefined();
    expect(read('[1.7e308,1e-400,-1.7e308]')).toEqual([1.7e308, 0, -1.7e308]);
});

test('what is not JSON, or not UTF-8, is nothing', () => {
    expect(read('[')).toBeUndefined();
    expect(json(Uint8Array.of(0x5b, 0xff, 0x5d))).toBeUndefined();
    expect(json(Uint8Array.of(0xef, 0xbb, 0xbf, 0x31))).toBeUndefined();
    expect(json(undefined)).toBeUndefined();
});
