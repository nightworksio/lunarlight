// A value at a path of a JSON file: the cases of `vectors/config/`, by their names, and what the
// vectors leave to each language.
import { expect, test } from 'vitest';

import { DEPTH } from '@nightworksio/lunarlight-json';

import { get, Limits, set } from '../src/index.ts';
import { refusal } from './refusal.ts';

test.each([
    [
        'a string',
        '{\n  "server": {\n    "port": 80,\n    "on": true,\n    "ratio": 1.5,\n    "big": 12345678901234567890,\n    "none": null,\n    "name": "\\u00e9 \\"x\\"",\n    "list": ["a", {"b": -1}]\n  },\n  "": "nameless"\n}\n',
        ['server', 'name'],
        '\u{e9} "x"',
    ],
    [
        'an integer',
        '{\n  "server": {\n    "port": 80,\n    "on": true,\n    "ratio": 1.5,\n    "big": 12345678901234567890,\n    "none": null,\n    "name": "\\u00e9 \\"x\\"",\n    "list": ["a", {"b": -1}]\n  },\n  "": "nameless"\n}\n',
        ['server', 'port'],
        '80',
    ],
    [
        'an integer past 64 bits is as written',
        '{\n  "server": {\n    "port": 80,\n    "on": true,\n    "ratio": 1.5,\n    "big": 12345678901234567890,\n    "none": null,\n    "name": "\\u00e9 \\"x\\"",\n    "list": ["a", {"b": -1}]\n  },\n  "": "nameless"\n}\n',
        ['server', 'big'],
        '12345678901234567890',
    ],
    [
        'a boolean',
        '{\n  "server": {\n    "port": 80,\n    "on": true,\n    "ratio": 1.5,\n    "big": 12345678901234567890,\n    "none": null,\n    "name": "\\u00e9 \\"x\\"",\n    "list": ["a", {"b": -1}]\n  },\n  "": "nameless"\n}\n',
        ['server', 'on'],
        'true',
    ],
    [
        'a fraction is none',
        '{\n  "server": {\n    "port": 80,\n    "on": true,\n    "ratio": 1.5,\n    "big": 12345678901234567890,\n    "none": null,\n    "name": "\\u00e9 \\"x\\"",\n    "list": ["a", {"b": -1}]\n  },\n  "": "nameless"\n}\n',
        ['server', 'ratio'],
        undefined,
    ],
    [
        'a null is none',
        '{\n  "server": {\n    "port": 80,\n    "on": true,\n    "ratio": 1.5,\n    "big": 12345678901234567890,\n    "none": null,\n    "name": "\\u00e9 \\"x\\"",\n    "list": ["a", {"b": -1}]\n  },\n  "": "nameless"\n}\n',
        ['server', 'none'],
        undefined,
    ],
    [
        'an object is none',
        '{\n  "server": {\n    "port": 80,\n    "on": true,\n    "ratio": 1.5,\n    "big": 12345678901234567890,\n    "none": null,\n    "name": "\\u00e9 \\"x\\"",\n    "list": ["a", {"b": -1}]\n  },\n  "": "nameless"\n}\n',
        ['server'],
        undefined,
    ],
    [
        'an array is none',
        '{\n  "server": {\n    "port": 80,\n    "on": true,\n    "ratio": 1.5,\n    "big": 12345678901234567890,\n    "none": null,\n    "name": "\\u00e9 \\"x\\"",\n    "list": ["a", {"b": -1}]\n  },\n  "": "nameless"\n}\n',
        ['server', 'list'],
        undefined,
    ],
    [
        'an item',
        '{\n  "server": {\n    "port": 80,\n    "on": true,\n    "ratio": 1.5,\n    "big": 12345678901234567890,\n    "none": null,\n    "name": "\\u00e9 \\"x\\"",\n    "list": ["a", {"b": -1}]\n  },\n  "": "nameless"\n}\n',
        ['server', 'list', '0'],
        'a',
    ],
    [
        'through an item',
        '{\n  "server": {\n    "port": 80,\n    "on": true,\n    "ratio": 1.5,\n    "big": 12345678901234567890,\n    "none": null,\n    "name": "\\u00e9 \\"x\\"",\n    "list": ["a", {"b": -1}]\n  },\n  "": "nameless"\n}\n',
        ['server', 'list', '1', 'b'],
        '-1',
    ],
    [
        'an item not there',
        '{\n  "server": {\n    "port": 80,\n    "on": true,\n    "ratio": 1.5,\n    "big": 12345678901234567890,\n    "none": null,\n    "name": "\\u00e9 \\"x\\"",\n    "list": ["a", {"b": -1}]\n  },\n  "": "nameless"\n}\n',
        ['server', 'list', '2'],
        undefined,
    ],
    [
        'an index with a leading zero',
        '{\n  "server": {\n    "port": 80,\n    "on": true,\n    "ratio": 1.5,\n    "big": 12345678901234567890,\n    "none": null,\n    "name": "\\u00e9 \\"x\\"",\n    "list": ["a", {"b": -1}]\n  },\n  "": "nameless"\n}\n',
        ['server', 'list', '00'],
        undefined,
    ],
    [
        'through a scalar',
        '{\n  "server": {\n    "port": 80,\n    "on": true,\n    "ratio": 1.5,\n    "big": 12345678901234567890,\n    "none": null,\n    "name": "\\u00e9 \\"x\\"",\n    "list": ["a", {"b": -1}]\n  },\n  "": "nameless"\n}\n',
        ['server', 'port', 'x'],
        undefined,
    ],
    [
        'not there',
        '{\n  "server": {\n    "port": 80,\n    "on": true,\n    "ratio": 1.5,\n    "big": 12345678901234567890,\n    "none": null,\n    "name": "\\u00e9 \\"x\\"",\n    "list": ["a", {"b": -1}]\n  },\n  "": "nameless"\n}\n',
        ['server', 'missing'],
        undefined,
    ],
    [
        'the empty key',
        '{\n  "server": {\n    "port": 80,\n    "on": true,\n    "ratio": 1.5,\n    "big": 12345678901234567890,\n    "none": null,\n    "name": "\\u00e9 \\"x\\"",\n    "list": ["a", {"b": -1}]\n  },\n  "": "nameless"\n}\n',
        [''],
        'nameless',
    ],
    ['an exponent is none', '{"a": 1e3}', ['a'], undefined],
    ['the document s own value', '"x"', [], 'x'],
    ['a key of digits', '{"a": "y", "0": "x"}', ['0'], 'x'],
    ['a key twice is the last', '{"a": 1, "a": 2}', ['a'], '2'],
] as const)('a value is read: %s', (_, text, path, value) => {
    expect(get('json', text, path)).toBe(value);
});

test.each([
    ['an integer stays one', '{ "a" : 80 }\n', ['a'], '8080', '{ "a" : 8080 }\n'],
    ['an integer below zero', '{ "a" : 80 }\n', ['a'], '-1', '{ "a" : -1 }\n'],
    [
        'an integer given a leading zero is text',
        '{ "a" : 80 }\n',
        ['a'],
        '080',
        '{ "a" : "080" }\n',
    ],
    ['an integer given a fraction is text', '{ "a" : 80 }\n', ['a'], '1.5', '{ "a" : "1.5" }\n'],
    ['an integer given a word is text', '{ "a" : 80 }\n', ['a'], 'eighty', '{ "a" : "eighty" }\n'],
    ['an integer given nothing is text', '{ "a" : 80 }\n', ['a'], '', '{ "a" : "" }\n'],
    ['a boolean stays one', '{ "a" : true }\n', ['a'], 'false', '{ "a" : false }\n'],
    ['a boolean given a number is text', '{ "a" : true }\n', ['a'], '1', '{ "a" : "1" }\n'],
    ['a null is text once set', '{ "a" : null }\n', ['a'], '80', '{ "a" : "80" }\n'],
    ['text given a number stays text', '{ "a" : "x" }\n', ['a'], '80', '{ "a" : "80" }\n'],
    ['text is escaped', '{ "a" : "x" }\n', ['a'], 'a"\\\n', '{ "a" : "a\\"\\\\\\n" }\n'],
    [
        'the keys on the way are added',
        '{\n  "a": 1\n}\n',
        ['b', 'c'],
        'x',
        '{\n  "a": 1,\n  "b": {\n    "c": "x"\n  }\n}\n',
    ],
    ['in an item', '{"a": [{"b": 1}]}', ['a', '0', 'b'], '2', '{"a": [{"b": 2}]}'],
    ['the empty key', '{"": "x"}', [''], 'y', '{"": "y"}'],
] as const)('a value is written: %s', (_, text, path, value, written) => {
    expect(set('json', text, path, value)).toBe(written);
});

test.each([
    [
        'that does not read',
        '{\n"\u{e9}" 1}',
        ['\u{e9}'],
        undefined,
        'unexpected',
        [7, 2, 5],
        false,
        undefined,
    ],
    [
        'past the bytes',
        '{"a": 1}',
        ['a'],
        undefined,
        'too_large',
        [7, 1, 8],
        false,
        new Limits().bytes(7),
    ],
    [
        'past the lines',
        '{\n"a": 1}',
        ['a'],
        undefined,
        'too_many_lines',
        [2, 2, 1],
        false,
        new Limits().lines(1),
    ],
    [
        'an object written over',
        '{\n  "a": {}\n}',
        ['a'],
        'v',
        'not_scalar',
        [9, 2, 8],
        true,
        undefined,
    ],
    ['an array written over', '{"a": [1]}', ['a'], 'v', 'not_scalar', [6, 1, 7], true, undefined],
    ['an item not there', '{"a": [1]}', ['a', '1'], 'v', 'no_path', [6, 1, 7], true, undefined],
    [
        'a step that is no index',
        '{"a": [1]}',
        ['a', 'x'],
        'v',
        'mismatch',
        [6, 1, 7],
        true,
        undefined,
    ],
    ['a step into a scalar', '{"a": 1}', ['a', 'b'], 'v', 'mismatch', [6, 1, 7], true, undefined],
] as const)(
    'a refusal says why and where: %s',
    (_, text, path, value, kind, place, named, limits) => {
        const error = refusal(() =>
            value === undefined
                ? get('json', text, path, limits)
                : set('json', text, path, value, limits),
        );
        expect([error.kind, error.at, error.line, error.column]).toEqual([kind, ...place]);
        expect(error.path).toEqual(named ? path : undefined);
    },
);

test("a refusal of the reader is this package's, and says what the reader says", () => {
    const error = refusal(() => get('json', '{\r"a" 1}', ['a']));
    expect([error.reason, error.line, error.column]).toEqual(['json', 2, 5]);
    expect(error.message).toBe('line 2, column 5: a character stands where JSON allows none');
    expect(error.cause).toMatchObject({ name: 'JsonError' });
    const held = refusal(() => set('json', '{\r"a": {}}', ['a'], '1'));
    expect([held.reason, held.line, held.column]).toEqual(['not_scalar', 2, 6]);
    expect(held.message).toBe('line 2, column 6: the path names what is no single value');
});

test('a file is held to the limits as it is read and as it is written', () => {
    const text = '{"a": "x"}\n';
    const limits = new Limits().bytes(12);
    expect(set('json', text, ['a'], 'xy', limits)).toBe('{"a": "xy"}\n');
    expect(refusal(() => set('json', text, ['a'], 'xyz', limits)).kind).toBe('too_large');
    expect(refusal(() => get('json', text, ['a'], limits.bytes(10))).kind).toBe('too_large');
    expect(refusal(() => get('json', text, ['a'], limits.lines(0))).kind).toBe('too_many_lines');
    // An edit past the bytes is refused as a file past them is, where the edit is.
    const past = refusal(() => set('json', text, ['a'], 'xyz', limits));
    expect([past.reason, past.at, past.line, past.column, past.limit]).toEqual([
        'too_large',
        7,
        1,
        8,
        12,
    ]);
    // Its column is counted on the line a lone `\r` starts, as the reader counts its lines.
    const after = refusal(() => set('json', '{\r"a": "x"}\n', ['a'], 'xy', limits));
    expect([after.reason, after.at, after.line, after.column]).toEqual(['too_large', 8, 2, 7]);
    // Arrays nested past the reader's depth are a bound, as in every format.
    const deep = refusal(() => get('json', '['.repeat(DEPTH + 1), ['a']));
    expect([deep.reason, deep.kind, deep.limit, deep.isBound()]).toEqual([
        'too_deep',
        'too_deep',
        DEPTH,
        true,
    ]);
    expect(refusal(() => get('json', '{', ['a'])).isBound()).toBe(false);
});

test('keys added under a wide indentation stop at the bytes', () => {
    // The file indents by half its bytes, so each key added is indented as wide as the file, and
    // wider: what is written stops once it passes the bytes, and is refused for them.
    const text = `{\n${' '.repeat(500_000)}"a": 1\n}\n`;
    const path = ['b', ...Array.from({ length: 60 }, (_, name) => `k${name}`)];
    expect(refusal(() => set('json', text, path, '1')).reason).toBe('too_large');
});

test('a number is a whole one from its first character to its last', () => {
    for (const value of ['1.', '1 ', ' 1', '--1', '-', '1e3', '+1']) {
        expect(set('json', '[1]', ['0'], value), value).toBe(JSON.stringify([value]));
        expect(set('json', '[1.5]', ['0'], '2'), value).toBe('["2"]');
    }
    expect(set('json', '["1"]', ['0'], '2')).toBe('["2"]');
    expect(set('json', '["true"]', ['0'], 'false')).toBe('["false"]');
    expect(set('json', '[false]', ['0'], 'true')).toBe('[true]');
    expect(set('json', '[[1]]', ['0', '0'], '-20')).toBe('[[-20]]');
    expect(set('json', '1', [], '2')).toBe('2');
});

test('an index past any a list has names nothing, and a key is no item', () => {
    const past = '9'.repeat(400);
    expect(get('json', '["x"]', [past])).toBeUndefined();
    expect(refusal(() => set('json', '["x"]', [past], 'y')).kind).toBe('no_path');
    expect(get('json', '["x"]', [''])).toBeUndefined();
    expect(get('json', '"x"', ['0'])).toBeUndefined();
    expect(get('json', '{"a": 1}', ['b', 'a'])).toBeUndefined();
});
