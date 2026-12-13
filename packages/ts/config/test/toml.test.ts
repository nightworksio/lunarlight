import { describe, expect, test } from 'vitest';

import { utf8 } from '@nightworksio/lunarlight-bytes';

import { quick } from '../../tools/quick.ts';
import { ConfigError } from '../src/index.ts';
import { missingKey, TOML_SAYS, tomlPath, tomlReason, type TomlReason } from '../src/toml.ts';

/** The key path at byte `at` of `text`, dotted. */
function at(text: string, offset: number): string {
    return tomlPath(text, offset).join('.');
}

/** The byte `needle` starts at, the last of them, in `text`'s UTF-8. */
function byteOf(text: string, needle: string): number {
    return utf8(text.slice(0, text.lastIndexOf(needle))).length;
}

/** The key path at each byte of `text`, as `[byte, dotted path]` where it changes. */
function paths(text: string): [number, string][] {
    const changes: [number, string][] = [];
    for (let offset = 0; offset <= utf8(text).length; offset += 1) {
        const dotted = at(text, offset);
        if (changes.at(-1)?.[1] !== dotted) {
            changes.push([offset, dotted]);
        }
    }
    return changes;
}

describe('a TOML reader refusal', () => {
    test('is read at its setting, with its reason', () => {
        const text = '[server]\nport = "eighty"\n';
        const error = ConfigError.toml(
            text,
            { start: 16, end: 24 },
            'invalid type: string "eighty", expected u16',
        );
        expect([error.reason, error.kind, error.at, error.line, error.column, error.path]).toEqual([
            'toml',
            'invalid_type',
            16,
            2,
            8,
            ['server', 'port'],
        ]);
        expect(error.message).toBe(
            'line 2, column 8: a value is not of the type its setting takes',
        );
        expect(error.withPath()).toBe(
            'line 2, column 8, setting server.port: a value is not of the type its setting takes',
        );
        expect(error).toBeInstanceOf(ConfigError);
    });

    test('with no span has no place and no path', () => {
        const error = ConfigError.toml('a = 1\n', undefined, 'missing field `b`');
        expect([error.kind, error.at, error.line, error.column, error.path]).toEqual([
            'missing_field',
            undefined,
            undefined,
            undefined,
            undefined,
        ]);
        expect(error.message).toBe('a setting that is needed is missing');
        expect(error.withPath()).toBe(error.message);
    });

    test('never writes what the reader quoted', () => {
        const message = 'invalid type: string "hunter2", expected u16';
        const error = ConfigError.toml(
            '[server]\ntoken = "hunter2"\n',
            { start: 17, end: 26 },
            message,
        );
        expect(error.message).toBe(
            'line 2, column 9: a value is not of the type its setting takes',
        );
        expect(error.withPath()).not.toContain('hunter2');
        expect(JSON.stringify(error)).not.toContain('hunter2');
    });

    test('names a missing key only as serde writes it', () => {
        const missing = (text: string, start: number, end: number, message: string) =>
            ConfigError.toml(text, { start, end }, message).path;
        expect(missing('[a]\n', 0, 3, 'missing field `b')).toEqual(['a']);
        // A missing key of the file's own table is the one step, its table given the empty span
        // at the start, which names no byte of the file.
        expect(missing('x = 1\n', 6, 6, 'missing field `b`')).toEqual(['b']);
        expect(missing('x = 1\n', 0, 0, 'missing field `b`')).toEqual(['b']);
        expect(missing('x = 1\n', 0, 1, 'missing field `b`')).toEqual(['x', 'b']);
        expect(missing('[a]\n', 0, 3, 'unknown field `b`')).toEqual(['a']);
        expect(missing('= 1\n', 0, 0, 'unquoted keys cannot be empty')).toBe(undefined);
        expect(missingKey('missing field `')).toBe(undefined);
        expect(missingKey('missing field ``')).toBe('');
        expect(missingKey('no field `a`')).toBe(undefined);
    });

    test('is told by the words its message starts with', () => {
        const said: [string, TomlReason][] = [
            ['duplicate key', 'duplicate_key'],
            ['unknown field `a`, expected `b` or `c`', 'unknown_field'],
            ['missing field `a`', 'missing_field'],
            ['duplicate field `a`', 'duplicate_field'],
            ['invalid type: string "a", expected u16', 'invalid_type'],
            ['invalid value: integer `7`, expected u8', 'invalid_value'],
            ['invalid length 1, expected 2', 'invalid_length'],
            ['unknown variant `a`, expected `b`', 'unknown_variant'],
            ['invalid value, expected `=`', 'toml'],
            ['string values must be quoted', 'toml'],
            ['the port is taken', 'toml'],
            ['', 'toml'],
        ];
        for (const [message, reason] of said) {
            expect(tomlReason(message), message).toBe(reason);
        }
    });

    test('says each reason in its own words', () => {
        expect(TOML_SAYS).toEqual({
            toml: 'the TOML reader refuses the file',
            duplicate_key: 'a key is written twice',
            unknown_field: 'a setting is not one that is read',
            missing_field: 'a setting that is needed is missing',
            duplicate_field: 'a setting is given twice',
            invalid_type: 'a value is not of the type its setting takes',
            invalid_value: 'a value is not one its setting takes',
            invalid_length: 'a value holds more or fewer items than its setting takes',
            unknown_variant: 'a value is not one of the names its setting takes',
        });
        const refused = ConfigError.toml('a = 1', { start: 4, end: 5 }, 'nothing serde says');
        expect([refused.reason, refused.kind, refused.message]).toEqual([
            'toml',
            'toml',
            'line 1, column 5: the TOML reader refuses the file',
        ]);
    });
});

describe('the key path of a byte', () => {
    test('in a header is its table, and in a key of it the table that key names', () => {
        expect(paths('[a.b]\n[[c.d]]\n')).toEqual([
            [0, 'a.b'],
            [1, 'a'],
            [3, 'a.b'],
            [6, 'c.d.0'],
            [8, 'c'],
            [10, 'c.d.0'],
        ]);
    });

    test('counts an array of tables within the item of the one it is in', () => {
        const text = '[[a]]\n[[a.b]]\n[[a.b]]\n[[a]]\n[[a.b]]\nx = 1\n[a.c]\ny = 2\n';
        expect(at(text, byteOf(text, 'x'))).toBe('a.1.b.0.x');
        expect(at(text, byteOf(text, 'y'))).toBe('a.1.c.y');
        expect(at(text, 14)).toBe('a.0.b.1');
    });

    test("in a line is its key's, its value's, or what follows them", () => {
        expect(paths('a.b = [1, { c = 2 }] # note\n\nd = 3')).toEqual([
            [0, 'a'],
            [2, 'a.b'],
            [7, 'a.b.0'],
            [8, 'a.b'],
            [10, 'a.b.1'],
            [12, 'a.b.1.c'],
            [17, 'a.b.1'],
            [19, 'a.b'],
            [28, ''],
            [29, 'd'],
        ]);
    });

    test('counts a value after a value as the next item of an array', () => {
        const text = 'a = [1 "b" , , 3]';
        expect(at(text, 7)).toBe('a.1');
        expect(at(text, 15)).toBe('a.2');
        // Words parted by spaces are one value, as a date and its time are.
        expect(at('a = [1979-05-27 07:32:00Z, 2]', 16)).toBe('a.0');
        expect(at('a = [1979-05-27 07:32:00Z, 2]', 27)).toBe('a.1');
        expect(at('a = [1 .5, 2]', 7)).toBe('a.1');
        expect(at('a = [1 \t x, 2]', 9)).toBe('a.0');
    });

    test('reads a string to its closing quotes', () => {
        // The `2` after each string is the array's second item: brackets, a `#`, a comma and an
        // escaped quote within a string are the string's.
        const second = [
            'a = ["],#\\"", 2]',
            "a = ['],#', 2]",
            'a = ["""]\n,""", 2]',
            "a = ['''x,''''', 2]",
            'a = ["""x,""""", 2]',
            'a = ["""\\",""""", 2]',
            'a = ["\\\\", 2]',
        ];
        for (const text of second) {
            expect(at(text, byteOf(text, '2')), text).toBe('a.1');
        }
        // A string on one line that nothing closes ends at its line end; one of several lines goes
        // on to the end of the text.
        expect(at('a = "x\nb = 1', 8)).toBe('b');
        expect(at("a = 'x\nb = 1", 8)).toBe('b');
        expect(at("a = '''x\nb = 1", 8)).toBe('a');
        expect(at('a = """x\\', 8)).toBe('a');
    });

    test('names a quoted key by its text, its escapes read', () => {
        const key = (text: string) => tomlPath(text, text.indexOf('=') - 1);
        expect(key('"a.b" = 1')).toEqual(['a.b']);
        expect(key("'a\\n' = 1")).toEqual(['a\\n']);
        expect(key('"\\b\\e\\f\\n\\r\\t\\\\\\"" = 1')).toEqual(['\b\u001b\f\n\r\t\\"']);
        expect(key('"\\x41\\u00e9\\U0001F600" = 1')).toEqual(['Aé\u{1f600}']);
        // What escapes nothing is kept, and a code too short or of no character is U+FFFD.
        expect(key('"\\q" = 1')).toEqual(['\\q']);
        expect(key('"\\u00" = 1')).toEqual(['�']);
        expect(key('"\\u00g" = 1')).toEqual(['�g']);
        expect(key('"\\uD800" = 1')).toEqual(['�']);
        expect(key('"\\UFFFFFFFF" = 1')).toEqual(['�']);
        expect(key('"\\U00110000" = 1')).toEqual(['�']);
        expect(key('"\\uE000" = 1')).toEqual(['']);
        expect(key('"\\uDFFF" = 1')).toEqual(['\uFFFD']);
        expect(key('"\\U0010FFFF" = 1')).toEqual(['\u{10ffff}']);
        expect(key('"""a""" = 1')).toEqual(['a']);
        expect(key('a"b = 1')).toEqual(['a"b']);
        expect(tomlPath('"a\\', 1)).toEqual(['a\\']);
    });

    test("reads each byte a reader's lexer turns on as it reads it", () => {
        // Each text with the needle whose last place is asked about: spaces, tabs and line ends
        // between keys and items, a float's dot, a date's space, the quotes that open and close a
        // string, a comment or a line with no end at the end of the text, and a line with no value.
        const cases: [string, string, string][] = [
            ["a = [1 'x']", 'x', 'a.1'],
            ['a = [1 "x"]', 'x', 'a.1'],
            ["a = '''x\ny'''\nb = 1", 'y', 'a'],
            ["a = { b = 'x' }", 'x', 'a.b'],
            ['a = { b = .5 }', '.', 'a.b'],
            ['[a\t.\tb]\nc = 1', 'c', 'a.b.c'],
            ['  [t]\na = 1', 'a', 't.a'],
            ['a = [1,\r\n2]', '2', 'a.1'],
            ['a = [1\t, 2]', '2', 'a.1'],
            ['a = [1.5, 2]', '2', 'a.1'],
            ['a = [1\tx, 2]', 'x', 'a.0'],
            ['a = [1\tx, 2]', '2', 'a.1'],
            ['a = [1  ', ' ', 'a'],
            ['a = { b.c = 1 }', 'b', 'a.b'],
            ['a = { b = }', '=', 'a.b'],
            ['a = [[1], 2]', '], 2', 'a.0'],
            ['a = 1\n# end', 'd', ''],
            ['[t]\na = 1 # x', '', 't.a'],
            ['[t]\na = 1\n', '', 't'],
            ['a = ""\nb = 1', 'b', 'b'],
            ["a = ''\nb = 1", 'b', 'b'],
            ['a = "x\\\nb = 1', 'b', 'b'],
            ['a = """ "a" ""a \n[t]\n"""\nb = 1', 'b', 'b'],
            ['a = ["""x"""""""", 1]', '1', 'a.1'],
            ['["""a""""]\nb = 1', 'b', 'a".b'],
            ['a x [\nb = 1', 'b', 'b'],
            ['a =\nb = 1', 'b', 'b'],
        ];
        for (const [text, needle, expected] of cases) {
            const offset = byteOf(text, needle);
            expect(at(text, offset), `${JSON.stringify(text)} at ${offset}`).toBe(expected);
        }
    });

    test('reads on past what no reader takes', () => {
        const cases: [string, number, string][] = [
            ['a = { ] , = 1 }', 7, 'a'],
            ['a = { ] , = 1 }', 12, 'a'],
            ['a = { b c = 1 }', 8, 'a.b'],
            ['a = { b }', 8, 'a'],
            ['a = { b = }', 10, 'a'],
            ['a = { b. = 1 }', 7, 'a.b'],
            ['a = { éé }', 7, 'a.éé'],
            ['a = { = 1, ] }', 11, 'a'],
            ['a = [ } ]', 6, 'a.0'],
            ['a = [ = ]', 6, 'a.0'],
            ['a = [ } \u{1f600} ]', 8, 'a.1'],
            ['a = ,1', 5, 'a'],
            ['a 1\n', 2, 'a'],
            ['[a\nb = 1', 1, 'a'],
            ['[a\nb = 1', 4, 'a.b'],
            ['[]\nb = 1', 1, ''],
            ['[ ]\n', 1, ''],
            [']\nb = 1', 0, ''],
            ['﻿a = 1', 3, 'a'],
            ['a = [1,', 99, 'a'],
            ['a = {', 99, 'a'],
            ['a =', 99, 'a'],
            ['', 0, ''],
            ['é = 1', 1, 'é'],
        ];
        for (const [text, offset, expected] of cases) {
            expect(at(text, offset), `${JSON.stringify(text)} at ${offset}`).toBe(expected);
        }
        for (const [text] of cases) {
            for (let offset = 0; offset < utf8(text).length + 3; offset += 1) {
                expect(Array.isArray(tomlPath(text, offset))).toBe(true);
            }
        }
    });

    test('of a file nested deep is read on a stack of its own', () => {
        const depth = quick(100_000, 10_000);
        const deep = `a = ${'['.repeat(depth)}1${']'.repeat(depth)}`;
        expect(tomlPath(deep, depth + 4)).toHaveLength(depth + 1);
        const tables = `a = ${'{ b = '.repeat(depth / 2)}`;
        expect(tomlPath(tables, tables.length)).toHaveLength(depth / 2 + 1);
    });
});
