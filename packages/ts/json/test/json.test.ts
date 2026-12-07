import { describe, expect, test } from 'vitest';

import {
    BYTES,
    DEPTH,
    JsonError,
    JsonNumber,
    JsonObject,
    type Limits,
    parse,
    quoted,
    read,
} from '../src/index.ts';

function error(text: string, limits: Limits = {}): JsonError {
    try {
        read(text, limits);
    } catch (thrown) {
        return thrown as JsonError;
    }
    throw new Error(`${text} was read`);
}

describe('a text', () => {
    test('is read as the value it says', () => {
        const value = read(
            '\ufeff {"a": [true, false, null, "x\\u00e9\\ud83d\\ude00\\n", -1.5e+3], "1": {}, "b": null}',
        );
        expect(value).toBeInstanceOf(JsonObject);
        const object = value as JsonObject;
        expect(object.member('a')).toEqual([
            true,
            false,
            null,
            'x\u00e9\u{1f600}\n',
            new JsonNumber('-1.5e+3'),
        ]);
        expect(object.member('1')).toEqual(new JsonObject(new Map()));
        expect(object.member('b')).toBeUndefined();
        expect([object.has('b'), object.has('c')]).toEqual([true, false]);
        expect(object.members().map(([name]) => name)).toEqual(['a', '1', 'b']);
        expect(read('[]')).toEqual([]);
        expect(read('""')).toBe('');
        expect(read('"\\u0000"')).toBe('\0');
        expect(read('"é\\/"')).toBe('é/');
    });

    test('with a key written twice is noticed, and its value is not given', () => {
        const document = parse('{"a": {"b": 1, "b": 2, "b": 3}, "a": 4}');
        expect(document.duplicates).toEqual([
            [
                [7, 10],
                [15, 18],
            ],
            [
                [15, 18],
                [23, 26],
            ],
            [
                [1, 4],
                [32, 35],
            ],
        ]);
        expect(document.values.map((node) => node.shadowed)).toEqual([
            false,
            true,
            true,
            true,
            false,
            false,
        ]);
        expect(document.root().children).toHaveLength(2);
        const failed = error('{"a": 1, "a": 2}');
        expect([failed.kind, failed.at, failed.line, failed.name]).toEqual([
            'repeated',
            9,
            1,
            'JsonError',
        ]);
        expect(failed.message).toBe('line 1: an object has a key more than once');
    });

    test('is counted in bytes of UTF-8', () => {
        expect(parse('["é", 1]').values.map((node) => node.span)).toEqual([
            [0, 9],
            [1, 5],
            [7, 8],
        ]);
    });
});

describe('a refusal', () => {
    test('says where and never what the text says', () => {
        const failed = error('{\n"secret-value": tru\r\n}');
        expect([failed.kind, failed.at, failed.line]).toEqual(['unexpected', 18, 2]);
        expect(failed.message).not.toContain('secret');
        expect(error('[\r\r1,]').line).toBe(3);
        expect(error('').message).toBe('line 1: the text ends before the value does');
    });

    test.each([
        ['an escape cut short', '"\\u12', 'end', 5],
        ['a backslash at the end', '"\\', 'end', 2],
        ['a high half then no escape', '"\\ud800x"', 'surrogate', 1],
        ['a high half at the end', '"\\ud800', 'surrogate', 1],
        ['a high half then a cut escape', '"\\ud800\\u00', 'end', 11],
        ['a high half then a wrong escape', '"\\ud800\\u00g0"', 'escape', 7],
        ['a low half alone', '"\\udc00"', 'surrogate', 1],
        ['a high half then another', '"\\ud800\\ud800"', 'surrogate', 1],
        ['an unknown escape', '"\\x"', 'escape', 1],
        ['a control character', '"\t"', 'control', 1],
        ['a string that ends the text', '"ab', 'end', 3],
        ['a word cut short', 'nul', 'unexpected', 0],
        ['a capital', 'True', 'unexpected', 0],
        ['a number with a leading zero', '-01', 'number', 0],
        ['a sign before no digit', '-a', 'number', 0],
        ['a point before no digit', '1.e3', 'number', 0],
        ['an exponent before no digit', '1e+', 'number', 0],
        ['a key with no colon', '{"a" 1}', 'unexpected', 5],
        ['a key that is no string', '{1:2}', 'unexpected', 1],
        ['a key that ends the text', '{"a"', 'end', 4],
        ['an object that ends after a comma', '{"a":1,', 'end', 7],
        ['a comma before a brace', '{"a":1,}', 'unexpected', 7],
        ['an array without a comma', '[1 2]', 'unexpected', 3],
        ['a comma before a bracket', '[1,]', 'unexpected', 3],
        ['a second value', '1 2', 'trailing', 2],
        ['nothing', ' ', 'end', 1],
    ])('%s is refused', (_, text, kind, at) => {
        const failed = error(text);
        expect([failed.kind, failed.at]).toEqual([kind, at]);
    });
});

describe('the limits', () => {
    test('bound the bytes and the depth', () => {
        expect([BYTES, DEPTH]).toEqual([1024 * 1024, 128]);
        const large = error('[1, 2]', { bytes: 5 });
        expect([large.kind, large.at, large.message]).toEqual([
            'too_large',
            5,
            'line 1: the text is longer than 5 bytes',
        ]);
        const deep = error('[[[]]]', { bytes: 64, depth: 2 });
        expect([deep.kind, deep.at, deep.message]).toEqual([
            'too_deep',
            2,
            'line 1: the text nests deeper than 2',
        ]);
        expect(read('[[[]]]', { bytes: 6, depth: 3 })).toEqual([[[]]]);
        expect(parse('1', { bytes: 1, depth: 0 }).root().said).toBe('1');
    });
});

describe('a string', () => {
    test('is quoted as JSON.stringify writes it', () => {
        expect(quoted('\b\f\n\r\t\u0001\u001f \u007f /é"\\')).toBe(
            '"\\b\\f\\n\\r\\t\\u0001\\u001f \u007f /é\\"\\\\"',
        );
        expect(quoted('\ud800')).toBe('"\\ud800"');
    });
});
