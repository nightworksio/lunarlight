import { expect, test } from 'vitest';

import { JsonNumber, RPC_FAILURES, parse, parseUnique } from '@nightworksio/lunarlight-json';

import { Limits } from '../src/index.ts';
import { isObject, member, objectOf, saidOf, writtenAt } from '../src/read.ts';
import { Refusal, failureOf, invalidParams } from '../src/refusal.ts';
import { keyOf, markOf, usable } from '../src/session/mark.ts';
import { MOST_COUNTED, counted, squeezed, zipped } from '../src/wire.ts';
import { said, titled } from '../src/written.ts';

test('space outside a string is left out and a string is kept whole', () => {
    expect(squeezed('{\n  "a b" : [ 1,\t2 ],\r\n  "c": "d e"\n}\n')).toBe(
        '{"a b":[1,2],"c":"d e"}',
    );
    expect(squeezed(' 1.50 ')).toBe('1.50');
    expect(squeezed('')).toBe('');
    expect(squeezed('"a\tb\nc\rd e"')).toBe('"a\tb\nc\rd e"');
});

test('an escaped quote does not end its string', () => {
    expect(squeezed(String.raw`[ "a\" b", "c\\", 1 ]`)).toBe(String.raw`["a\" b","c\\",1]`);
    expect(squeezed(String.raw`[ "\\\" x", 2 ]`)).toBe(String.raw`["\\\" x",2]`);
    expect(squeezed(String.raw`[ "\\" , "a b" ]`)).toBe(String.raw`["\\","a b"]`);
});

test('a count is written in decimal the one way', () => {
    expect(counted('0', 9)).toBe(0);
    expect(counted('9', 9)).toBe(9);
    expect(counted('10', 9)).toBeUndefined();
    expect(counted('7', 10)).toBe(7);
    expect(counted('10', 10)).toBe(10);
    expect(counted('11', 10)).toBeUndefined();
    expect(counted('9', 10)).toBe(9);
    expect(MOST_COUNTED).toBe(9_007_199_254_740_991);
    expect(counted('9007199254740991', MOST_COUNTED)).toBe(MOST_COUNTED);
    expect(counted('9007199254740992', MOST_COUNTED)).toBeUndefined();
    expect(counted('9007199254740992', MOST_COUNTED + 1)).toBe(MOST_COUNTED + 1);
    expect(counted('9007199254740993', MOST_COUNTED + 1)).toBeUndefined();
    for (const bad of [
        '',
        '+1',
        '-1',
        '01',
        '00',
        '1.0',
        '1e1',
        ' 1',
        '1 ',
        'a',
        'a1',
        '1a',
        '1\n',
        '99999999999999999999',
    ]) {
        expect(counted(bad, MOST_COUNTED), bad).toBeUndefined();
    }
});

test('two lists are paired for as many as both hold', () => {
    expect(zipped([1, 2], ['a', 'b'])).toEqual([
        [1, 'a'],
        [2, 'b'],
    ]);
    expect(zipped([1, 2, 3], ['a'])).toEqual([[1, 'a']]);
    expect(zipped([1], ['a', 'b'])).toEqual([[1, 'a']]);
    expect(zipped([], [])).toEqual([]);
});

test('a member is found by its name, and an array has none', () => {
    const root = parse('{"a":"x","b":{"c":1},"d":[2],"é":"y"}').root();
    expect(member(root, 'a')?.said).toBe('x');
    expect(member(root, 'z')).toBeUndefined();
    expect(member(undefined, 'a')).toBeUndefined();
    expect(member(parse('["a"]').root(), 'a')).toBeUndefined();
    expect(saidOf(root, 'a')).toBe('x');
    expect(saidOf(root, 'b')).toBeUndefined();
    expect(saidOf(root, 'z')).toBeUndefined();
    expect(saidOf(undefined, 'a')).toBeUndefined();
    expect(objectOf(root, 'b')?.kind).toBe('object');
    expect(objectOf(root, 'a')).toBeUndefined();
    expect(objectOf(root, 'd')).toBeUndefined();
    expect(objectOf(root, 'z')).toBeUndefined();
});

test('a value is written as its message writes it, by its bytes', () => {
    const message = '{"é":"x", "b" : { "c" : [1, 2] } }';
    const root = parse(message).root();
    expect(writtenAt(message, member(root, 'b') ?? root)).toBe('{ "c" : [1, 2] }');
    expect(writtenAt(message, member(root, 'é') ?? root)).toBe('"x"');
    expect(writtenAt(message, root)).toBe(message);
});

test('an object is told from any other value, read once or with each member once', () => {
    const limits = new Limits().json();
    expect(isObject('{"a":1}', limits, parse)).toBe(true);
    expect(isObject('[]', limits, parse)).toBe(false);
    expect(isObject('true', limits, parse)).toBe(false);
    expect(isObject('{', limits, parse)).toBe(false);
    expect(isObject('{"a":1,"a":2}', limits, parse)).toBe(true);
    expect(isObject('{"a":1,"a":2}', limits, parseUnique)).toBe(false);
    expect(isObject('{"a":[1]}', new Limits().depth(1).json(), parse)).toBe(false);
});

test('a mark is a string or a number as it is written', () => {
    const root = parse('["a",1,1.0,true,null,{}]').root();
    const marks = root.children.map(markOf);
    expect(marks[0]).toBe('a');
    expect(marks[1]).toEqual(new JsonNumber('1'));
    expect(marks[2]).toEqual(new JsonNumber('1.0'));
    expect(marks[2]).not.toEqual(new JsonNumber('1'));
    expect(marks.slice(3)).toEqual([undefined, undefined, undefined]);
    expect(markOf(undefined)).toBeUndefined();
});

test('an id is a string or an integer as it is written', () => {
    expect(usable('a')).toBe(true);
    expect(usable('')).toBe(true);
    expect(usable(new JsonNumber('12'))).toBe(true);
    expect(usable(new JsonNumber('-7'))).toBe(true);
    expect(usable(new JsonNumber('0'))).toBe(true);
    expect(usable(new JsonNumber('1.5'))).toBe(false);
    expect(usable(new JsonNumber('1e2'))).toBe(false);
    expect(usable(new JsonNumber('1E2'))).toBe(false);
    expect(usable(null)).toBe(false);
    expect(usable(undefined)).toBe(false);
});

test('two marks are told apart as JSON writes them', () => {
    expect(keyOf('1')).toBe('"1"');
    expect(keyOf(new JsonNumber('1'))).toBe('1');
    expect(keyOf(new JsonNumber('1.0'))).toBe('1.0');
    expect(keyOf('a"b')).toBe(String.raw`"a\"b"`);
});

test('a member is written where it has something to say', () => {
    expect(said('a', undefined)).toEqual([]);
    expect(said('a', 'b').map(([name, value]) => [name, value.compact()])).toEqual([['a', '"b"']]);
    expect(said('a', '').map(([name, value]) => [name, value.compact()])).toEqual([['a', '""']]);
    expect(titled('2025-03-26', 'T')).toEqual([]);
    expect(titled('2025-06-18', undefined)).toEqual([]);
    for (const revision of ['2025-06-18', '2025-11-25'] as const) {
        expect(titled(revision, 'T').map(([name, value]) => [name, value.compact()])).toEqual([
            ['title', '"T"'],
        ]);
    }
});

test('a refusal carries its failure, and anything else is thrown on', () => {
    const refusal = new Refusal(RPC_FAILURES.methodNotFound);
    expect(refusal.name).toBe('Refusal');
    expect(refusal.message).toBe('Method not found');
    expect(failureOf(refusal)).toBe(RPC_FAILURES.methodNotFound);
    const other = new TypeError('other');
    expect(() => failureOf(other)).toThrow(other);
    let thrown: unknown;
    try {
        invalidParams();
    } catch (error) {
        thrown = error;
    }
    expect(thrown).toBeInstanceOf(Refusal);
    expect(failureOf(thrown)).toBe(RPC_FAILURES.invalidParams);
});
