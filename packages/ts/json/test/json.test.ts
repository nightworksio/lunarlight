import { inspect } from 'node:util';

import { describe, expect, test } from 'vitest';

import {
    BYTES,
    DEPTH,
    JsonError,
    JsonNumber,
    JsonObject,
    Limits,
    asString,
    parse,
    parseFrame,
    parseObject,
    number,
    parseUnique,
    quoted,
    read,
    type Reason,
} from '../src/index.ts';

function error(text: string, limits: Limits = new Limits()): JsonError {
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

    test('is refused with a key twice where each key is asked for once', () => {
        const refused = (text: string, limits?: Limits): unknown[] => {
            try {
                parseUnique(text, limits);
            } catch (thrown) {
                if (thrown instanceof JsonError) {
                    return [thrown.kind, thrown.at, thrown.line];
                }
                throw thrown;
            }
            throw new Error(`${text} was read`);
        };
        // The later key of the first pair, by where it is written, deep or not.
        expect(refused('{"a": {"x": 1,\n "x": 2}, "a": 3}')).toEqual(['repeated', 16, 2]);
        expect(refused('{"a": 1, "b": 2, "a": 3}')).toEqual(['repeated', 17, 1]);
        expect(refused('[{"\\u00e9": 1, "é": 2}]')).toEqual(['repeated', 15, 1]);
        // The limits and the grammar are held first.
        const narrow = new Limits().bytes(20).depth(2);
        expect(refused('{"a": 1, "a": 2, "b": 3}', narrow)).toEqual(['too_large', 20, 1]);
        expect(refused('{"a":[[1]],"a":1}', narrow)).toEqual(['too_deep', 6, 1]);
        const read = parseUnique('[{"a": 1}, {"a": 2}]', narrow, { indent: 'tab' });
        expect(read.duplicates).toEqual([]);
        expect(read.root().children).toHaveLength(2);
    });

    test('is read from bytes as one object with each key once', () => {
        const narrow = new Limits().bytes(16).depth(2);
        const refused = (bytes: Uint8Array): unknown[] => {
            try {
                parseObject(bytes, narrow);
            } catch (thrown) {
                if (thrown instanceof JsonError) {
                    return [thrown.kind, thrown.at, thrown.line];
                }
                throw thrown;
            }
            throw new Error('the bytes were read');
        };
        const bytes = (...parts: (string | number)[]): Uint8Array =>
            Uint8Array.from(
                parts.flatMap((part) =>
                    typeof part === 'number' ? [part] : Array.from(new TextEncoder().encode(part)),
                ),
            );
        const read = parseObject(bytes(0xef, 0xbb, 0xbf, ' {"a": [1]}'), narrow);
        expect(read.root().span).toEqual([4, 14]);
        // Past the limit, before a byte is read, whatever the bytes are.
        expect(refused(bytes('{"a": "', 0xff, '", "b": 1}'))).toEqual(['too_large', 16, 1]);
        // A byte that is no part of a character, where it stands.
        expect(refused(bytes('{\n"', 0xc3, '": 1}'))).toEqual(['unexpected', 3, 2]);
        expect(refused(bytes('{"a": 1, "a": 2}'))).toEqual(['repeated', 9, 1]);
        expect(refused(bytes('{"a": [[1]]}'))).toEqual(['too_deep', 7, 1]);
        expect(refused(bytes('{"a": 1'))).toEqual(['end', 7, 1]);
        // Any other value is no object, at where it starts.
        expect(refused(bytes('\n [1]'))).toEqual(['not_an_object', 2, 2]);
        expect(refused(bytes('null'))).toEqual(['not_an_object', 0, 1]);
        expect(parseObject(bytes('{}')).root().kind).toBe('object');
    });

    test("is read as a frame within its reader's limits, refused in its reader's words", () => {
        const refused = (text: string, bytes = 64, depth = 8): unknown[] => {
            try {
                parseFrame(text, bytes, depth, (why, at) => new RangeError(`${why} ${at}`));
            } catch (thrown) {
                if (thrown instanceof RangeError) {
                    return [thrown.message];
                }
                throw thrown;
            }
            throw new Error('the text was read');
        };
        expect(() => parseFrame('{}', -1, 8, () => new Error('refused'))).toThrow(RangeError);
        const root = parseFrame('{"op": 1, "t": "a"}', 64, 8, () => new Error('refused'));
        expect(root.kind).toBe('object');
        expect(root.children.map((child) => asString(child))).toEqual([undefined, 'a']);
        expect(asString(undefined)).toBeUndefined();
        expect(refused('{')).toEqual(['unreadable 1']);
        expect(refused('[]')).toEqual(['not_an_object 0']);
        expect(refused(' 7')).toEqual(['not_an_object 0']);
        expect(refused('{"op": 1, "op": 2}')).toEqual(['repeated 10']);
        expect(refused('{"d": {"a": 1, "a": 1}}')).toEqual(['repeated 15']);
        expect(refused('{"op": 10}', 9)).toEqual(['too_large 9']);
        expect(refused('{"d":{}}', 64, 1)).toEqual(['too_deep 5']);
        expect(parseFrame('{"op": 1}', 9, 1, () => new Error('refused')).kind).toBe('object');
        // Past the parser's own megabyte and its own depth, where the reader allows it.
        const long = `{"d": "${'a'.repeat(2 * 1024 * 1024)}"}`;
        expect(parseFrame(long, 4 * 1024 * 1024, 8, () => new Error('refused')).kind).toBe(
            'object',
        );
        const nested = `{"d": ${'['.repeat(200)}${']'.repeat(200)}}`;
        expect(parseFrame(nested, 1024, 201, () => new Error('refused')).kind).toBe('object');
        expect(refused(nested, 1024, 200)[0]).toMatch(/^too_deep /u);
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
        const large = error('[1, 2]', new Limits().bytes(5));
        expect([large.kind, large.at, large.message]).toEqual([
            'too_large',
            5,
            'line 1: the text is longer than 5 bytes',
        ]);
        const deep = error('[[[]]]', new Limits().depth(2));
        expect([deep.kind, deep.at, deep.message]).toEqual([
            'too_deep',
            2,
            'line 1: the text nests deeper than 2',
        ]);
        expect(read('[[[]]]', new Limits().bytes(6).depth(3))).toEqual([[[]]]);
        expect(parse('1', new Limits().bytes(1).depth(0)).root().said).toBe('1');
    });

    test('may let a text be deeper than the stack, read without a call for each level', () => {
        const levels = 100_000;
        const text = `${'['.repeat(levels)}{"a":1}${']'.repeat(levels)}`;
        const limits = new Limits().bytes(text.length + 2).depth(levels + 1);
        const document = parse(text, limits);
        const number = document.values.at(-1);
        expect(number?.said).toBe('1');
        expect(number?.path).toEqual([...Array.from({ length: levels }, () => 0), 'a']);
        let value = read(text, limits);
        let depth = 0;
        while (Array.isArray(value)) {
            value = (value as readonly (typeof value)[])[0] ?? null;
            depth += 1;
        }
        expect(depth).toBe(levels);
        expect((value as JsonObject).member('a')).toEqual(new JsonNumber('1'));
        expect(error(`[${text}]`, limits).kind).toBe('too_deep');
    });

    test('are the defaults, each set alone, and whole numbers that are not negative', () => {
        const limits = new Limits();
        expect([limits.mostBytes(), limits.mostDepth()]).toEqual([BYTES, DEPTH]);
        const set = limits.bytes(5);
        expect([set.mostBytes(), set.mostDepth()]).toEqual([5, DEPTH]);
        expect([set.depth(4).mostBytes(), set.depth(4).mostDepth()]).toEqual([5, 4]);
        expect([limits.mostBytes(), limits.mostDepth()]).toEqual([BYTES, DEPTH]);
        const none = limits.bytes(0).depth(0);
        expect([none.mostBytes(), none.mostDepth()]).toEqual([0, 0]);
        expect(error('1', none).kind).toBe('too_large');
        // Past the bound in code units, and in bytes alone, each at the bound's line.
        const long = error('[1,\n2,\n3]', limits.bytes(5));
        expect([long.kind, long.at, long.line]).toEqual(['too_large', 5, 2]);
        const wide = error('"\u00e9\u00e9\u00e9"', limits.bytes(5));
        expect([wide.kind, wide.at, wide.line]).toEqual(['too_large', 5, 1]);
        for (const wrong of [-1, 0.5, Number.NaN, Number.POSITIVE_INFINITY]) {
            expect(() => limits.bytes(wrong)).toThrow(
                new RangeError(`a limit is a count, not ${String(wrong)}`),
            );
            expect(() => limits.depth(wrong)).toThrow(RangeError);
        }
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

describe('a double', () => {
    test('is written as ECMAScript writes it, and one with no number is nothing', () => {
        expect(number(0)).toBe('0');
        expect(number(-0)).toBe('0');
        expect(number(-2.5)).toBe('-2.5');
        expect(number(1e21)).toBe('1e+21');
        expect(number(1.5e-7)).toBe('1.5e-7');
        expect(number(Number.MAX_VALUE)).toBe('1.7976931348623157e+308');
        for (const value of [Number.NaN, Infinity, -Infinity]) {
            expect(number(value), String(value)).toBeUndefined();
        }
    });
});

describe('nothing a document holds', () => {
    test('is shown by its JSON or the inspector', () => {
        const text =
            '{"access_token": "hunter2", "hunter3": [4545, {"pin": true}], "refresh": null}';
        const document = parse(text);
        const root = document.root();
        const [token, keyed] = root.children;
        const value = document.value() as JsonObject;
        const number = (value.member('hunter3') as readonly unknown[])[0];
        const shown = [document, root, token, keyed?.key, value, number];
        for (const one of shown) {
            for (const printed of [
                JSON.stringify(one),
                inspect(one),
                inspect(one, { showHidden: true, depth: 9 }),
            ]) {
                for (const secret of ['hunter', '4545', 'pin', 'true', 'access', 'refresh']) {
                    expect(printed).not.toContain(secret);
                }
            }
        }
        expect(shown.map((one) => JSON.stringify(one))).toEqual([
            '{"bytes":78,"values":7}',
            '{"kind":"object","span":[0,78]}',
            '{"kind":"string","span":[17,26]}',
            '{"span":[28,37]}',
            '{"members":3}',
            '{}',
        ]);
        expect(shown.map((one) => inspect(one))).toEqual([
            'Document { bytes: 78, values: 7 }',
            "Node { kind: 'object', span: [ 0, 78 ] }",
            "Node { kind: 'string', span: [ 17, 26 ] }",
            'Key { span: [ 28, 37 ] }',
            'JsonObject { members: 3 }',
            'JsonNumber {}',
        ]);
        expect([token?.said, keyed?.key?.name, (number as JsonNumber).written]).toEqual([
            'hunter2',
            'hunter3',
            '4545',
        ]);
        // A member is named by what its key says, and the root or an item by nothing.
        expect([keyed?.name(), root.name(), keyed?.children[0]?.name()]).toEqual([
            'hunter3',
            '',
            '',
        ]);
    });
});

describe('a text at its edges', () => {
    test('passes over a byte order mark, and no other character of the same bytes', () => {
        const refusal = (text: string): [string, number] => {
            const wrong = error(text);
            return [wrong.kind, wrong.at];
        };
        expect(read('﻿1')).toEqual(new JsonNumber('1'));
        expect(refusal('໿')).toEqual(['unexpected', 0]);
        expect(refusal('')).toEqual(['unexpected', 0]);
        expect(refusal('ﻀ')).toEqual(['unexpected', 0]);
        expect(refusal('1¿')).toEqual(['trailing', 1]);
    });

    test('reads an escape of a whole character, and refuses one of half of it', () => {
        expect(read('"\\ud7ff\\ue000"')).toBe('퟿');
        expect(read('"\\ud800\\udc00\\udbff\\udfff"')).toBe('\u{10000}\u{10ffff}');
        for (const text of [
            '"\\ud800"',
            '"\\udbff\\ue000"',
            '"\\ud800\\udbff"',
            '"\\udc00\\udc00"',
            '"\\udfff"',
            '"\\ud800xudc00"',
            '"\\ud800\\ndc00"',
        ]) {
            const wrong = error(text);
            expect([wrong.kind, wrong.at], text).toEqual(['surrogate', 1]);
        }
    });

    test('may be as long as the limits allow, in bytes', () => {
        expect(read('[1]', new Limits(3))).toEqual([new JsonNumber('1')]);
        expect(error('[1] ', new Limits(3)).kind).toBe('too_large');
        expect(read('"é"', new Limits(4))).toBe('é');
        expect(error('"é"', new Limits(3)).kind).toBe('too_large');
    });

    test('is refused in the words every language says it in', () => {
        // A text longer or deeper than is read is said as every reader says it.
        const ids: Partial<Record<Reason, string>> = {
            too_large: 'said.refused.text_too_long',
            too_deep: 'said.refused.too_deep',
        };
        const says = (kind: Reason, limit = 0): string => {
            const refused = new JsonError(kind, new Uint8Array(), 0, limit);
            expect(JSON.parse(JSON.stringify(refused.said))).toMatchObject({
                id: 'lines.on_line',
                arguments: { line: 1, fault: { id: ids[kind] ?? `json.kind.${kind}` } },
            });
            return refused.message;
        };
        expect(says('end')).toBe('line 1: the text ends before the value does');
        expect(says('unexpected')).toBe('line 1: a character stands where JSON allows none');
        expect(says('number')).toBe('line 1: a number is not written as JSON writes one');
        expect(says('escape')).toBe('line 1: a string holds a backslash that starts no escape');
        expect(says('surrogate')).toBe('line 1: an escape names half of a character');
        expect(says('control')).toBe('line 1: a string holds a control character unescaped');
        expect(says('trailing')).toBe('line 1: something follows the value');
        expect(says('too_large', 7)).toBe('line 1: the text is longer than 7 bytes');
        expect(says('too_large', 1)).toBe('line 1: the text is longer than 1 byte');
        expect(says('too_deep', 7)).toBe('line 1: the text nests deeper than 7');
        expect(says('repeated')).toBe('line 1: an object has a key more than once');
        expect(says('not_an_object')).toBe('line 1: the value is no object');
        expect(says('no_path')).toBe('line 1: the path names no value');
        expect(says('mismatch')).toBe('line 1: the path steps into a value of another kind');
        expect(says('key_exists')).toBe('line 1: the object has that key already');
        expect(says('duplicate_key')).toBe('line 1: the object has that key more than once');
        expect(says('spelling')).toBe('line 1: the new value is not spelled as JSON spells one');
        expect(says('range')).toBe('line 1: a replacement does not fit the text');
        expect(says('too_wide', 16)).toBe('line 1: an indent is wider than 16 spaces');
    });
});
