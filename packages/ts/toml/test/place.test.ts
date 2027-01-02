import { describe, expect, test } from 'vitest';

import { utf8 } from '@nightworksio/lunarlight-shared';

import { quick } from '../../tools/quick.ts';
import { TomlError } from '../src/index.ts';
import {
    missingKey,
    TOML_FIXES,
    tomlPath,
    tomlPlace,
    tomlReason,
    type TomlReason,
} from '../src/place.ts';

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
        const error = TomlError.refused(
            text,
            { start: 16, end: 24 },
            'invalid type: string "eighty", expected u16',
        );
        expect([error.reason, error.kind, error.at, error.line, error.column, error.path]).toEqual([
            'refused',
            'invalid_type',
            16,
            2,
            8,
            ['server', 'port'],
        ]);
        expect(error.message).toBe(
            'line 2, column 8: a value is not of the type its setting takes',
        );
        expect(error.withPath().english).toBe(
            'line 2, column 8, setting server.port: a value is not of the type its setting takes',
        );
        expect(error).toBeInstanceOf(TomlError);
    });

    test('with no span has no place and no path', () => {
        const error = TomlError.refused('a = 1\n', undefined, 'missing field `b`');
        expect([error.kind, error.at, error.line, error.column, error.path]).toEqual([
            'missing_field',
            undefined,
            undefined,
            undefined,
            undefined,
        ]);
        expect(error.message).toBe('a setting that is needed is missing');
        expect(error.withPath().english).toBe(error.message);
    });

    test('never writes what the reader quoted', () => {
        const message = 'invalid type: string "hunter2", expected u16';
        const error = TomlError.refused(
            '[server]\ntoken = "hunter2"\n',
            { start: 17, end: 26 },
            message,
        );
        expect(error.message).toBe(
            'line 2, column 9: a value is not of the type its setting takes',
        );
        expect(error.withPath().english).not.toContain('hunter2');
        expect(JSON.stringify(error)).not.toContain('hunter2');
    });

    test('names a missing key only as serde writes it', () => {
        const missing = (text: string, start: number, end: number, message: string) =>
            TomlError.refused(text, { start, end }, message).path;
        expect(missing('[a]\n', 0, 3, 'missing field `b')).toEqual(['a']);
        // A missing key of the file's own table is the one step, its table given the empty span
        // at the start, which names no byte of the file.
        expect(missing('x = 1\n', 6, 6, 'missing field `b`')).toEqual(['b']);
        expect(missing('x = 1\n', 0, 0, 'missing field `b`')).toEqual(['b']);
        expect(missing('x = 1\n', 0, 1, 'missing field `b`')).toEqual(['x', 'b']);
        expect(missing('[a]\n', 0, 3, 'unknown field `b`')).toEqual(['a']);
        expect(missing('= 1\n', 0, 0, 'unquoted keys cannot be empty')).toBeUndefined();
        expect(missingKey('missing field `')).toBeUndefined();
        expect(missingKey('missing field ``')).toBe('');
        expect(missingKey('no field `a`')).toBeUndefined();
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
            // A program's refusal of a setting is asked by its path, never read from words.
            ['refused_setting', 'toml'],
            ['the program refuses the setting', 'toml'],
            ['', 'toml'],
        ];
        for (const [message, reason] of said) {
            expect(tomlReason(message), message).toBe(reason);
        }
    });

    test('says each reason in its own words', () => {
        const says = {
            toml: 'the TOML reader refuses the file',
            refused_setting: 'the program refuses the setting',
            duplicate_key: 'a key is written twice',
            unknown_field: 'a setting is not one that is read',
            missing_field: 'a setting that is needed is missing',
            duplicate_field: 'a setting is given twice',
            invalid_type: 'a value is not of the type its setting takes',
            invalid_value: 'a value is not one its setting takes',
            invalid_length: 'a value holds more or fewer items than its setting takes',
            unknown_variant: 'a value is not one of the names its setting takes',
        } as const;
        for (const [reason, sentence] of Object.entries(says)) {
            const error = new TomlError(reason as keyof typeof says);
            expect(error.message).toBe(sentence);
            expect(error.said.id).toBe(`toml.reason.${reason}`);
        }
        const refused = TomlError.refused('a = 1', { start: 4, end: 5 }, 'nothing serde says');
        expect([refused.reason, refused.kind, refused.message]).toEqual([
            'refused',
            'toml',
            'line 1, column 5: the TOML reader refuses the file',
        ]);
        expect(JSON.parse(JSON.stringify(refused.said))).toEqual({
            id: 'said.joined.at_line',
            arguments: { line: 1, column: 5, what: { id: 'toml.reason.toml', arguments: {} } },
        });
    });
});

describe('a fix', () => {
    test('says how to put each reason right', () => {
        const english = Object.entries(TOML_FIXES).map(([reason, fix]) => {
            expect(fix().said.id).toBe(`toml.fix.${reason}`);
            return [reason, fix().english];
        });
        expect(Object.fromEntries(english)).toEqual({
            toml: 'Correct the file at that place, as TOML writes it.',
            refused_setting: 'Change the setting at that place to one this application takes.',
            duplicate_key: 'Keep one of the two, or move one into the table it belongs in.',
            unknown_field: 'Take the setting out, or correct its name.',
            missing_field: 'Add the setting to the table it belongs in.',
            duplicate_field: 'Keep one of the two.',
            invalid_type: 'Write the value as the type the setting takes, such as text in quotes.',
            invalid_value: 'Write a value the setting takes.',
            invalid_length: 'Give the setting as many items as it takes.',
            unknown_variant: 'Write one of the names the setting takes.',
        });
    });

    test('is carried by every TOML refusal, placed or not, and by no other error', () => {
        const said: [string, TomlReason][] = [
            ['invalid basic string', 'toml'],
            ['duplicate key', 'duplicate_key'],
            ['missing field `b`', 'missing_field'],
            ['invalid type: integer `1`, expected a string', 'invalid_type'],
        ];
        for (const [message, reason] of said) {
            const placed = TomlError.refused('a = 1\n', { start: 4, end: 5 }, message);
            const unplaced = TomlError.refused('a = 1\n', undefined, message);
            const fix = TOML_FIXES[reason]().english;
            expect([placed.fix?.english, unplaced.fix?.english], message).toEqual([fix, fix]);
        }
        expect(TomlError.setting('a = 1\n', ['a']).fix?.english).toBe(
            TOML_FIXES.refused_setting().english,
        );
        // The fix is said apart from the message, which keeps its own words.
        expect(TomlError.refused('a = 1\n', { start: 4, end: 5 }, 'duplicate key').message).toBe(
            'line 1, column 5: a key is written twice',
        );
        // A path that names nothing is no reader's refusal, and has no fix.
        expect(new TomlError('no_path').fix).toBeUndefined();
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
        // Each text with the needle whose last place is asked about: spaces, tabs and line ends, a
        // lone `\r` among them, between keys and items, a float's dot, a date's space, the quotes
        // that open and close a string, a comment or a line with no end at the end of the text, and
        // a line with no value.
        const cases: [string, string, string][] = [
            ["a = [1 'x']", 'x', 'a.1'],
            ['a = [1 "x"]', 'x', 'a.1'],
            ["a = '''x\ny'''\nb = 1", 'y', 'a'],
            ["a = { b = 'x' }", 'x', 'a.b'],
            ['a = { b = .5 }', '.', 'a.b'],
            ['[a\t.\tb]\nc = 1', 'c', 'a.b.c'],
            ['  [t]\na = 1', 'a', 't.a'],
            ['a = [1,\r\n2]', '2', 'a.1'],
            ['a = [\r1, 2]', '2', 'a.1'],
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
            ['a = { .b = 1 }', 11, 'a.b'],
            ['a.', 2, 'a'],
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
            ['\uFEFFa = 1', 3, 'a'],
            ['\uFEFF', 3, ''],
            // A character whose UTF-8 has two of a byte order mark's three bytes where the mark has
            // them is a key's, not a mark.
            ['\uFEFEa = 1', 3, '\uFEFEa'],
            ['\u1EFFa = 1', 3, '\u1EFFa'],
            ['\uFF3Fa = 1', 3, '\uFF3Fa'],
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

/**
 * Where the setting at the dotted `path` of `text` is placed, as the line, the column and the text
 * the place starts with. The path's steps are parted by `.`, a `.` within a step behind a `\`.
 */
function placed(text: string, path: string): [number | undefined, number | undefined, string] {
    const steps = (path.match(/(?:\\.|[^.\\])+/gu) ?? []).map((step) =>
        step.replace(/\\(.)/gu, '$1'),
    );
    const error = TomlError.setting(text, steps);
    // A decoder drops a byte order mark it starts at, unless told to keep it.
    const rest = new TextDecoder('utf-8', { ignoreBOM: true }).decode(
        utf8(text).subarray(error.at ?? 0),
    );
    return [error.line, error.column, Array.from(rest).slice(0, 3).join('')];
}

/** The files the Rust crate places every key and item of where its TOML reader reads them. */
const FILES = [
    'title = "x"\n[owner]\nname = "Tom"\ndob = 1979-05-27 07:32:00-08:00\n',
    '[a.b.c]\nd = 1\n[a]\ne = 2\n[a."f.g"]\nh = 3\n[\'i\'.j]\nk = 4\n',
    '[[fruits]]\nname = "apple"\n[fruits.physical]\ncolor = "red"\n[[fruits.varieties]]\nname = "red delicious"\n[[fruits.varieties]]\nname = "granny smith"\n[[fruits]]\nname = "banana"\n[[fruits.varieties]]\nname = "plantain"\n',
    'a.b.c = 1\na.d = "x"\n"q.r".s = true\nsite."google.com" = true\n',
    'points = [ { x = 1, y = 2 }, { x = 7, y = 8, z = { w = [1, 2] } } ]\n',
    'multi = [\n  1, # one\n  2,\n  # nothing\n  [3, 4],\n]\n',
    's1 = """\n[not a table]\nx = 1\n"""\ns2 = \'\'\'\n# no comment ]\n\'\'\'\ns3 = "a\\"b"\nafter = 1\n',
    'inline = {\n  a = 1, # one\n  b = { c = [ "x", \'y\' ] },\n}\n',
    '﻿bom = 1\n[t]\nv = 2\n',
    'crlf = 1\r\n[t]\r\nv = [1,\r\n2]\r\n',
    '"é" = 1\n["ü".\'ö\']\n"\\u00e9\\n" = 2\n',
    'f = [1.5, -0.0, inf, nan, 1e10, 0x1F, 1979-05-27, 07:32:00, 1979-05-27T07:32:00.999]\n',
    'quote = """a"""""\nnext = \'\'\'b\'\'\'\'\'\nlast = 1\n',
    'x.a = 1\na.a = 2\n[b]\nc.d = 3\n[b.e]\nf = 4\n[[g]]\nh = [5, 6]\n[[g]]\nh = [7]\n',
    '[[v]]\nid = 1\n[[v.s]]\nb = 1\n[[v]]\nid = 2\n[[v.s]]\nb = 2\n[[v.s]]\nb = 3\n[v.t]\nc = 4\n',
];

describe('the place of a key path', () => {
    test('is the first byte that names it, however it is written', () => {
        const cases: [string, string, [number, number, string]][] = [
            // A key of a table a header opens, and the header's own keys.
            ['[app]\nport = 1\n', 'app.port', [2, 1, 'por']],
            ['[app]\nport = 1\n', 'app', [1, 2, 'app']],
            ['[a.b]\nc = 1\n', 'a', [1, 2, 'a.b']],
            ['[a.b]\nc = 1\n', 'a.b', [1, 4, 'b]\n']],
            ['[ a . "b c" ]\nd = 1\n', 'a.b c.d', [2, 1, 'd =']],
            ['[ a . "b c" ]\nd = 1\n', 'a.b c', [1, 7, '"b ']],
            // A dotted key, each of its steps where it is written.
            ['a.b.c = 1\n', 'a.b.c', [1, 5, 'c =']],
            ['a.b.c = 1\n', 'a.b', [1, 3, 'b.c']],
            ["x = 0\nsite.'b.c' = 1\n", 'site.b\\.c', [2, 6, "'b."]],
            ['[t]\nu.v = 1\n', 't.u.v', [2, 3, 'v =']],
            // An inline table's entries, and its own dotted keys.
            ['server = { port = 1, host = "h" }\n', 'server.host', [1, 22, 'hos']],
            ['a = { b.c = 1, d = { e = 2 } }\n', 'a.b.c', [1, 9, 'c =']],
            ['a = { b.c = 1, d = { e = 2 } }\n', 'a.d.e', [1, 22, 'e =']],
            // An array's items, by their index, in arrays and inline tables.
            ['a = [1, 2, [3, 4]]\n', 'a.1', [1, 9, '2, ']],
            ['a = [1, 2, [3, 4]]\n', 'a.2.1', [1, 16, '4]]']],
            ['a = [\n  { b = 1 },\n  { b = 2 },\n]\n', 'a.1', [3, 3, '{ b']],
            ['a = [\n  { b = 1 },\n  { b = 2 },\n]\n', 'a.1.b', [3, 5, 'b =']],
            // An entry of an array of tables is the key that names it in its header, the array
            // itself its first; one within another's entry is counted within it.
            ['[[v]]\nid = 1\n[[v]]\nid = 2\n', 'v.1', [3, 3, 'v]]']],
            ['[[v]]\nid = 1\n[[v]]\nid = 2\n', 'v.1.id', [4, 1, 'id ']],
            ['[[v]]\nid = 1\n[[v]]\nid = 2\n', 'v', [1, 3, 'v]]']],
            ['[[v]]\n[[v.s]]\n[[v]]\n[[v.s]]\n[[v.s]]\nb = 1\n', 'v.1.s.1.b', [6, 1, 'b =']],
            ['[[v]]\n[[v.s]]\n[[v]]\n[[v.s]]\n[[v.s]]\nb = 1\n', 'v.1.s.1', [5, 5, 's]]']],
        ];
        for (const [text, path, expected] of cases) {
            expect(placed(text, path), `${JSON.stringify(text)} ${path}`).toEqual(expected);
        }
    });

    test('of a setting the file leaves out is the deepest table it writes', () => {
        const cases: [string, string, [number, number, string]][] = [
            ['[app]\nport = 1\n', 'app.host', [1, 2, 'app']],
            ['[app]\nport = 1\n', 'app.tls.cert', [1, 2, 'app']],
            ['a.b = 1\n', 'a.c', [1, 1, 'a.b']],
            ['a = { b = 1 }\n', 'a.c', [1, 1, 'a =']],
            ['a = [1, 2]\n', 'a.5', [1, 1, 'a =']],
            // Through a value that is no table, the value's key.
            ['a = 1\n', 'a.b', [1, 1, 'a =']],
            // A first step the file leaves out is the file's own table's, at its start, a byte
            // order mark before it or not.
            ['﻿[a]\nb = 1\n', 'c.d', [1, 1, '﻿[a']],
        ];
        for (const [text, path, expected] of cases) {
            expect(placed(text, path), `${JSON.stringify(text)} ${path}`).toEqual(expected);
        }
        const error = TomlError.setting('', ['a']);
        expect([error.at, error.line, error.column]).toEqual([0, 1, 1]);
    });

    test('of a path written in several places is the first', () => {
        // A table some of whose keys are dotted and others in a header.
        let text = 'a.b = 1\n[a.c]\nd = 2\n[a.c.e]\n';
        expect(placed(text, 'a')).toEqual([1, 1, 'a.b']);
        expect(placed(text, 'a.c')).toEqual([2, 4, 'c]\n']);
        // A header that opens a table after one within it names it.
        text = '[a.b]\nx = 1\n[a]\ny = 2\n';
        expect(placed(text, 'a')).toEqual([1, 2, 'a.b']);
        expect(placed(text, 'a.y')).toEqual([4, 1, 'y =']);
        // The table a header opens is where its first header names it.
        expect(placed('[a]\nx = 1\n[b]\n[a.c]\n', 'a.z')).toEqual([1, 2, 'a]\n']);
    });

    test('takes a step as the sought one only after the steps before it', () => {
        // A key of the same name in another table is not the setting.
        expect(placed('x.a = 1\na.a = 2\n', 'a.a')).toEqual([2, 3, 'a =']);
        // After a header, the steps of the table before it are no longer held.
        expect(placed('[a]\n[c]\nb = 1\n', 'a.b')).toEqual([1, 2, 'a]\n']);
        // Nor after a line, or an array's item, or an inline table's entry.
        expect(placed('a.x = 1\nb = 1\n', 'a.b')).toEqual([1, 1, 'a.x']);
        expect(placed('a = [[1], 2]\n', 'a.0.1')).toEqual([1, 6, '[1]']);
        const text = 'a = { x = { y = 1 }, y = 2 }\n';
        expect(placed(text, 'a.x.y')).toEqual([1, 13, 'y =']);
        expect(placed(text, 'a.y')).toEqual([1, 22, 'y =']);
        // An index is a step written as the reader counts it, from `0`.
        expect(placed('a = [1, 2]\n', 'a.01')).toEqual([1, 1, 'a =']);
        // A key that is written as a number is a key all the same.
        expect(placed('[t]\n"0" = 1\n', 't.0')).toEqual([2, 1, '"0"']);
    });

    test('names its path whole, and neither its message nor its JSON does', () => {
        const text = '[server]\ntoken = "hunter2"\n';
        const error = TomlError.setting(text, ['server', 'token']);
        expect([error.reason, error.kind, error.at, error.path]).toEqual([
            'refused',
            'refused_setting',
            9,
            ['server', 'token'],
        ]);
        expect(error.message).toBe('line 2, column 1: the program refuses the setting');
        expect(error.withPath().english).toBe(
            'line 2, column 1, setting server.token: the program refuses the setting',
        );
        expect(JSON.stringify(error)).not.toContain('hunter2');
        expect(error).toBeInstanceOf(TomlError);
        // The path is for the file's author, and in no JSON of what the message says.
        expect(JSON.parse(JSON.stringify(error.withPath().said))).toEqual({
            id: 'toml.placed_setting',
            arguments: {
                line: 2,
                column: 1,
                setting: null,
                fault: { id: 'toml.reason.refused_setting', arguments: {} },
            },
        });
        // The path asked is the error's, the steps the file leaves out among it.
        const missing = TomlError.setting(text, ['server', 'tls', 'cert']);
        expect([missing.path, missing.line, missing.column]).toEqual([
            ['server', 'tls', 'cert'],
            1,
            2,
        ]);
        // An empty path is the file's own table, which names no setting.
        const own = TomlError.setting(text, []);
        expect([own.at, own.line, own.column, own.path]).toEqual([0, 1, 1, undefined]);
        expect(own.withPath().english).toBe('line 1, column 1: the program refuses the setting');
        expect(own.withPath().said.id).toBe(own.said.id);
    });

    test('of the path of every byte is where that path is read back', () => {
        for (const file of FILES) {
            for (let offset = 0; offset <= utf8(file).length; offset += 1) {
                const steps = tomlPath(file, offset);
                // The file's own table names no setting, and is at the start.
                if (steps.length > 0) {
                    const found = tomlPlace(file, steps);
                    expect(tomlPath(file, found), `${JSON.stringify(file)} at ${offset}`).toEqual(
                        steps,
                    );
                }
            }
        }
    });

    test('of a file nested deep or headed deep is found in the time of its text', () => {
        const depth = quick(100_000, 10_000);
        const deep = `a = ${'['.repeat(depth)}1${']'.repeat(depth)}`;
        expect(tomlPlace(deep, ['a', ...Array.from({ length: depth }, () => '0')])).toBe(depth + 4);
        // A header of many steps, then many lines under it: each line's steps are pushed onto the
        // header's, not a copy of it.
        const steps = depth / 2;
        const header = `[${Array.from({ length: steps }, () => 'a').join('.')}]\n`;
        const text = `${header}${'b = 1\n'.repeat(steps)}`;
        expect(tomlPlace(text, [...Array.from({ length: steps }, () => 'a'), 'c'])).toBe(
            header.length - 3,
        );
        expect(tomlPath(text, text.length - 2)).toHaveLength(steps + 1);
    });
});
