// JSON read as the Rust crates read it with serde_json, where `JSON.parse` would read it otherwise.

import { expect, test } from 'vitest';

import { isList, jsonMembers, jsonObject, jsonTree, jsonUnique, utf8 } from '../src/index.ts';

const read = (text: string): unknown => jsonTree(utf8(text))?.[0];

const nested = (depth: number, open = '[', close = ']'): string =>
    open.repeat(depth) + close.repeat(depth);

test('JSON is read as deep as the Rust crates reads it, and no deeper', () => {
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

test('of a name written twice the last value is kept, and what is dropped is read as strictly', () => {
    expect(read('{"a":1,"b":2,"a":3}')).toEqual({ a: 3, b: 2 });
    expect(read('[{"a":"{\\":}","a":"{:}"}]')).toEqual([{ a: '{:}' }]);
    expect(read('{"a":{"b":[],"b":{}},"a":{"c":1}}')).toEqual({ a: { c: 1 } });
    for (const dropped of ['"\\ud800"', '1e400', '-1e400', '["\\udc00"]', '{"\\ud800":1}']) {
        expect(read(`{"a":${dropped},"a":1}`), dropped).toBeUndefined();
        expect(read(`[{"b":{"a":${dropped},"a":1}}]`), dropped).toBeUndefined();
    }
    expect(jsonTree('{"a":1,"a":2}', true)).toEqual([{ a: 2n }]);
});

test('an object is unique where no object in it names a member twice', () => {
    expect(jsonUnique('{}')).toEqual({});
    expect(jsonUnique(utf8('{"a":{"a":1,"b":[{"a":":"},{"a":"\\":"}]},"b":2.0}'))).toEqual({
        a: { a: 1, b: [{ a: ':' }, { a: '":' }] },
        b: 2,
    });
    expect(jsonUnique('{"__proto__":1,"a:":2}')).toBeDefined();
    for (const refused of [
        '{"a":1,"a":1}',
        '{"a":1,"\\u0061":1}',
        '{"__proto__":1,"__proto__":1}',
        '{"b":{"a":1,"a":1}}',
        '{"b":[{"a":1,"a":1}]}',
        '{"b":{"a":1,"a":1},"b":1}',
        '[{"a":1}]',
        '1',
        '{',
    ]) {
        expect(jsonUnique(refused), refused).toBeUndefined();
    }
    expect(jsonUnique(Uint8Array.of(0x7b, 0xff, 0x7d))).toBeUndefined();
});

test('what is not JSON, or not UTF-8, is nothing', () => {
    expect(read('[')).toBeUndefined();
    expect(jsonTree(Uint8Array.of(0x5b, 0xff, 0x5d))).toBeUndefined();
    expect(jsonTree(Uint8Array.of(0xef, 0xbb, 0xbf, 0x31))).toBeUndefined();
});

test('JSON is read as its grammar writes it, and nothing else is', () => {
    expect(
        read(' \t\n\r{ "a" : [ 1 , -2.5e+1 , 0.5E-1 , true , false , null ] , "b" : { } } \r\n'),
    ).toEqual({
        a: [1, -25, 0.05, true, false, null],
        b: {},
    });
    expect(read('[ ]')).toEqual([]);
    expect(read('"\\"\\\\\\/\\b\\f\\n\\r\\t\\u00e9\\u00C9 é"')).toBe('"\\/\b\f\n\r\téÉ é');
    expect(read('["a\\u0062c","\\u0022",""]')).toEqual(['abc', '"', '']);
    expect(Object.keys(jsonTree('{"__proto__":1,"2":2,"1":1}')?.[0] ?? {})).toEqual([
        '1',
        '2',
        '__proto__',
    ]);
    expect(Object.getPrototypeOf(read('{"__proto__":{"a":1}}'))).toBe(Object.prototype);
    expect(Object.getOwnPropertyDescriptor(read('{"a":1}'), 'a')).toEqual({
        value: 1,
        writable: true,
        enumerable: true,
        configurable: true,
    });
    for (const refused of [
        '',
        ' ',
        'tru',
        'nul',
        'True',
        '[1,]',
        '[,1]',
        '[1 2]',
        '[x,1]',
        '{"a":1,}',
        '{"a" 1}',
        '{a":1}',
        '{"a":}',
        '{a:1}',
        '{1:1}',
        '{"a":1 "b":2}',
        '[1}',
        '{"a":1]',
        '[1]]',
        '1 1',
        '"a',
        '"\\',
        '"\\x"',
        '"\\u12G4"',
        '"\\u12"',
        '"\u0001"',
        '"\u001f"',
        '"a\nb"',
        '01',
        '-',
        '1.',
        '.5',
        '1e',
        '1e+',
        '+1',
        '-01',
        'NaN',
        'Infinity',
        "'a'",
        '\u00a01',
        '1\u00a0',
    ]) {
        expect(read(refused), refused).toBeUndefined();
    }
    expect(read('["\u007f\u2028"]')).toEqual(['\u007f\u2028']);
    expect(read('-0')).toBe(-0);
    expect(read(`1${'0'.repeat(400)}`)).toBeUndefined();
    expect(jsonTree(`1${'0'.repeat(400)}`, true)).toBeUndefined();
});

test('read exact, a number written as an integer is its exact value, and no other number is', () => {
    const exact = (text: string): unknown => jsonTree(text, true)?.[0];
    expect(exact('[0,7,-7,9007199254740993,-9223372036854775809,18446744073709551616]')).toEqual([
        0n,
        7n,
        -7n,
        9007199254740993n,
        -9223372036854775809n,
        18446744073709551616n,
    ]);
    expect(exact('[1.0,1e3,1E3,-0,0.5,-0.0]')).toEqual([1, 1000, 1000, -0, 0.5, -0]);
    expect(Object.is(exact('-0'), -0)).toBe(true);
    expect(exact('{"a":{"b":[2]}}')).toEqual({ a: { b: [2n] } });
    expect(exact('["1",true,null]')).toEqual(['1', true, null]);
    expect(exact('[1e400]')).toBeUndefined();
    expect(read('[7,1.0]')).toEqual([7, 1]);
    expect(jsonObject('{"a":7}', true)).toEqual({ a: 7n });
    expect(jsonUnique('{"a":7}', true)).toEqual({ a: 7n });
    expect(jsonUnique('{"a":7}')).toEqual({ a: 7 });
    expect(jsonUnique('{"a":7,"a":7}', true)).toBeUndefined();
    expect(jsonObject('{"a":7}')).toEqual({ a: 7 });
});

test('the members of an object are those of an object alone', () => {
    const members = { a: 1 };
    expect(jsonMembers(members)).toBe(members);
    expect([jsonMembers(null), jsonMembers([]), jsonMembers('a'), jsonMembers(1)]).toEqual([
        undefined,
        undefined,
        undefined,
        undefined,
    ]);
});

test('a list is told from every other value, read-only or not', () => {
    const held: readonly number[] | { readonly a: number } = [1];
    expect(isList(held)).toBe(true);
    expect([isList({ a: 1 }), isList('a'), isList(null)]).toEqual([false, false, false]);
});
