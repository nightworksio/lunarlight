// Edits planned on a document, the changes they are made of, and the style what they add is
// written in, as the Rust crate's own tests of `edit`, `edits` and `style` have them. The vectors
// of `edit/` pin the rest.
import { inspect } from 'node:util';

import { describe, expect, test } from 'vitest';

import { Live } from '../src/live.ts';
import { punctuation } from '../src/marks.ts';
import { line, Style } from '../src/style.ts';
import {
    BYTES,
    Edits,
    JsonError,
    type Layout,
    Limits,
    NewValue,
    parse,
    read,
    type Step,
} from '../src/index.ts';

/** The style `text` is written in, with `layout` where it shows none. */
function style(text: string, layout: Layout = {}): Style {
    return new Live(parse(text, new Limits(), layout).source).style();
}

/** What `make` throws, as its reason and its byte. */
function refused(make: () => unknown): [string, number] {
    try {
        make();
    } catch (wrong) {
        if (wrong instanceof JsonError) {
            return [wrong.kind, wrong.at];
        }
        throw wrong;
    }
    throw new Error('it was made');
}

/** `edits` made to `text`, checked to read again. */
function applied(text: string, edits: Edits): string {
    const written = edits.apply(text);
    parse(written);
    return written;
}

describe('edits', () => {
    test('leave a text without any as it is', () => {
        const edits = new Edits();
        expect(edits.isEmpty()).toBe(true);
        expect(edits.apply('één\r\n')).toBe('één\r\n');
    });

    test('are made where they belong, in any order', () => {
        const edits = new Edits();
        edits.replace(8, 11, '3');
        edits.replace(4, 7, '');
        edits.replace(4, 4, 'a');
        edits.replace(4, 4, 'b');
        edits.replace(11, 11, '!');
        expect(edits.isEmpty()).toBe(false);
        expect(edits.replacements().map(({ range }) => range)).toEqual([
            [4, 4],
            [4, 4],
            [4, 7],
            [8, 11],
            [11, 11],
        ]);
        expect(edits.replacements().map(({ text }) => text)).toEqual(['a', 'b', '', '3', '!']);
        expect(edits.apply('one two six')).toBe('one ab 3!');
    });

    test('of another list come after those at the same place', () => {
        const edits = new Edits();
        edits.replace(1, 1, 'a');
        const other = new Edits();
        other.replace(1, 1, 'b');
        other.replace(0, 1, 'c');
        edits.extend(other);
        expect(edits.apply('xy')).toBe('caby');
        // One that replaces more from the same byte comes after one that replaces less, whichever
        // list it is of.
        const more = new Edits();
        more.replace(1, 3, 'b');
        const less = new Edits();
        less.replace(1, 2, 'a');
        less.replace(0, 0, 'c');
        more.extend(less);
        expect(more.replacements().map(({ range }) => range)).toEqual([
            [0, 0],
            [1, 2],
            [1, 3],
        ]);
    });

    test('refuse a replacement that does not fit the text', () => {
        for (const [start, end] of [
            [2, 3],
            [1, 2],
            [5, 6],
            [3, 9],
            [4, 1],
            [0.5, 1],
            [-1, 0],
        ] as const) {
            const edits = new Edits();
            edits.replace(start, end, '');
            expect(refused(() => edits.apply('aéb'))).toEqual(['range', start]);
        }
        const overlapping = new Edits();
        overlapping.replace(0, 2, 'x');
        overlapping.replace(1, 1, 'y');
        expect(() => overlapping.apply('abc')).toThrow('a replacement does not fit the text');
        // Ranges that touch do not overlap.
        const touching = new Edits();
        touching.replace(0, 1, 'x');
        touching.replace(1, 2, 'y');
        touching.replace(2, 2, 'z');
        touching.replace(3, 3, '!');
        expect(touching.apply('abc')).toBe('xyzc!');
    });

    test('count the length after in bytes, what goes and what comes', () => {
        const edits = new Edits();
        expect(edits.lengthAfter(5)).toBe(5);
        edits.replace(0, 3, 'é');
        edits.replace(3, 3, 'bcd');
        expect(edits.lengthAfter(5)).toBe(7);
    });

    test('show their ranges and lengths, and not their text', () => {
        const edits = new Edits();
        edits.replace(1, 2, 'secret');
        expect(JSON.stringify(edits)).toBe('{"replacements":[{"range":[1,2],"bytes":6}]}');
        expect(inspect(edits)).not.toContain('secret');
        expect(inspect(edits.replacements())).not.toContain('secret');
    });
});

describe('the style of a document', () => {
    test('lays out as the first member of its own value is laid out', () => {
        for (const [text, lead, indent, colon] of [
            ['{\n  "a": 1\n}', '\n', '  ', ': '],
            ['{\r\n\t"a" :1}', '\r\n', '\t', ' :'],
            ['{\n\n    "a":1}', '\n', '    ', ':'],
            ['{"a": 1}', '', '', ': '],
            ['{ "a"  :  1 }', '', ' ', '  :  '],
            ['[\n 1,\n {"a":2}\n]', '\n', ' ', ':'],
            ['[ 1 ]', '', ' ', ': '],
            ['{}', '\n', '  ', ': '],
            ['"a"', '\n', '  ', ': '],
            ['{\r\n}', '\r\n', '  ', ': '],
            ['[\n]', '\n', '  ', ': '],
        ] as const) {
            const shown = style(text);
            expect([shown.lead, shown.indent, shown.colon], text).toEqual([lead, indent, colon]);
        }
    });

    test('takes the caller’s layout where the document shows none', () => {
        const layout: Layout = { indent: 4, lineEnd: 'crlf' };
        expect([style('{}', layout).lead, style('{}', layout).indent]).toEqual(['\r\n', '    ']);
        // A line end of the document's own wins.
        expect([style('{}\n', layout).lead, style('{}\n', layout).indent]).toEqual(['\n', '    ']);
        expect([style('{"a":1}', layout).lead, style('{"a":1}', layout).indent]).toEqual(['', '']);
        expect(style('[]', { indent: 'tab' }).indent).toBe('\t');
    });

    test('follows the first comma on one line', () => {
        for (const [text, comma] of [
            ['[1, 2]', ' '],
            ['[1,2]', ''],
            ['[1,\n2, 3]', ' '],
            ['[1,\n 2]', undefined],
            ['{"a": [1]}', undefined],
            ['{"a": 1,  "b": 2}', '  '],
            ['\uFEFF[1]', undefined],
        ] as const) {
            expect(style(text).comma, text).toBe(comma);
        }
    });

    test('escapes what the document escapes and never writes as it is', () => {
        const quote = (text: string, value: string): string => style(text).quote(value);
        expect(quote('["a"]', 'é/<')).toBe('"é/<"');
        expect(quote('["\\u00e9"]', 'é😀')).toBe('"\\u00e9\\ud83d\\ude00"');
        expect(quote('["\\u00E9"]', 'é')).toBe('"\\u00E9"');
        expect(quote('["\\u00E9\\u00e9"]', 'é')).toBe('"\\u00e9"');
        // A character beyond ASCII written as itself anywhere says it is not escaped.
        expect(quote('["\\u00e9", "é"]', 'à')).toBe('"à"');
        expect(quote('["\\ud83d\\ude00"]', 'é')).toBe('"\\u00e9"');
        expect(quote('["\\/"]', 'a/b')).toBe('"a\\/b"');
        expect(quote('["\\u002f"]', 'a/b')).toBe('"a\\u002fb"');
        expect(quote('["\\/", "/"]', 'a/b')).toBe('"a/b"');
        expect(quote('["\\u003c\\u003e\\u0026"]', '<a&b>')).toBe('"\\u003ca\\u0026b\\u003e"');
        expect(quote('["\\u003c", "<"]', '<')).toBe('"<"');
        // Neither an escaped letter nor an escaped control says anything.
        expect(quote('["\\u0061\\u001b"]', 'aé')).toBe('"aé"');
    });

    test('always escapes what JSON asks to be escaped', () => {
        const plain = style('[]');
        expect(plain.quote('"\\\n\r\t\b\f\u0000\u001f\u007f')).toBe(
            '"\\"\\\\\\n\\r\\t\\b\\f\\u0000\\u001f\u007f"',
        );
        expect(plain.quote(' ')).toBe('" "');
        expect(plain.quote('/')).toBe('"/"');
        expect(style('["\\u00AB"]').quote('\u001b')).toBe('"\\u001B"');
        // Half of a pair of surrogates, which Rust's text cannot hold, is what its UTF-8 holds, so
        // the document reads again; on its own, it is escaped as `JSON.stringify` escapes it.
        expect(plain.quote('\ud83d')).toBe('"\ufffd"');
        expect(style('["\\u00e9"]').quote('a\udc00')).toBe('"a\\ufffd"');
        expect(Style.compact().quote('\ud83d😀')).toBe('"\\ud83d😀"');
        const text = '{"a": 1}';
        expect(read(applied(text, parse(text).set(['a'], NewValue.string('\udc00b'))))).toEqual(
            read('{"a": "\ufffdb"}'),
        );
    });

    test('writes a scalar as JSON writes it', () => {
        const plain = style('[]');
        for (const [value, written] of [
            [NewValue.null(), 'null'],
            [NewValue.bool(true), 'true'],
            [NewValue.bool(false), 'false'],
            [NewValue.number('-1.5e3'), '-1.5e3'],
            [NewValue.string('a"b'), '"a\\"b"'],
            [NewValue.array([]), '[]'],
            [NewValue.object([]), '{}'],
        ] as const) {
            expect(plain.spell(value, '\n  ')).toBe(written);
        }
    });

    test('lays out an array or object as the document lays out its own', () => {
        const value = NewValue.object([
            ['a', NewValue.array([NewValue.number('1'), NewValue.object([])])],
            ['b', NewValue.object([['c', NewValue.null()]])],
        ]);
        expect(style('{\n  "x" : 1\n}').spell(value, '\n  ')).toBe(
            '{\n    "a" : [\n      1,\n      {}\n    ],\n    "b" : {\n      "c" : null\n    }\n  }',
        );
        expect(style('{ "x":1 }').spell(value, ' ')).toBe('{ "a":[ 1, {} ], "b":{ "c":null } }');
        expect(style('{"x": 1}').spell(value, '')).toBe('{"a": [1,{}],"b": {"c": null}}');
    });

    test('writes a value nested very deep without a call for each level', () => {
        let value = NewValue.null();
        for (let level = 0; level < 100_000; level += 1) {
            value = NewValue.array([value]);
        }
        expect(style('[1]').spell(value, '')).toBe(
            `${'['.repeat(100_000)}null${']'.repeat(100_000)}`,
        );
    });

    test('puts each key of a chain within the one before', () => {
        const pretty = style('{\n\t"x": 1\n}');
        expect(pretty.chain(['a', 'b'], NewValue.string('c'), '\n\t')).toBe(
            '{\n\t\t"a": {\n\t\t\t"b": "c"\n\t\t}\n\t}',
        );
        expect(pretty.chain([], NewValue.null(), '\n\t')).toBe('null');
    });

    test('writes what is added only until it passes the bytes', () => {
        const pretty = style('{\n\t"x": 1\n}');
        // A chain stops before a key once what is written is longer than `most`: as long as it, the
        // key is written still.
        const chained = (most: number): string =>
            pretty.chain(['a', 'b'], NewValue.string('c'), '\n\t', most);
        expect(chained(0)).toBe('{\n\t\t"a": ');
        expect(chained(8)).toBe('{\n\t\t"a": ');
        expect(chained(9)).toBe('{\n\t\t"a": {\n\t\t\t"b": "c"\n\t\t}\n\t}');
        // What the value writes counts towards the bytes as the keys do.
        const listed = NewValue.array([NewValue.number('1'), NewValue.number('2')]);
        expect(pretty.chain(['a'], listed, '\n\t', 9)).toBe('{\n\t\t"a": [\n\t}');
        expect(pretty.chain(['a'], listed, '\n\t', 10)).toBe('{\n\t\t"a": [\n\t\t\t1\n\t}');
        // A value stops so before an element or a member.
        const value = NewValue.array([NewValue.number('1'), NewValue.number('2')]);
        expect(pretty.spell(value, '\n\t', 0)).toBe('[');
        expect(pretty.spell(value, '\n\t', 1)).toBe('[\n\t\t1');
        expect(pretty.spell(value, '\n\t', 5)).toBe('[\n\t\t1,\n\t\t2');
    });

    test('follows the lead inside and at the end where it has a line end', () => {
        const pretty = style('{\n  "x": 1\n}');
        expect(pretty.inside('\n  ')).toBe('\n    ');
        expect(pretty.end('\n  ')).toBe('\n  ');
        expect(pretty.inside(' ')).toBe('  ');
        expect(pretty.end(' ')).toBe('  ');
    });

    test('takes a line as what follows the last line end', () => {
        for (const [space, last] of [
            ['', ''],
            ['  ', '  '],
            ['\n', '\n'],
            ['\n\n  ', '\n  '],
            ['\r\n\r\n\t', '\r\n\t'],
            ['\r\n', '\r\n'],
            [' \n ', '\n '],
            ['\r \n', '\n'],
        ] as const) {
            expect(line(space), JSON.stringify(space)).toBe(last);
        }
    });

    test('knows ASCII punctuation but the quote and the backslash', () => {
        for (const byte of [0x21, 0x2f, 0x3a, 0x40, 0x5b, 0x60, 0x7b, 0x7e]) {
            expect(punctuation(byte)).toBe(byte);
        }
        for (const byte of [0x22, 0x5c, 0x61, 0x30, 0x39, 0x41, 0x5a, 0x7a, 0x20, 0x7f, 0xc3]) {
            expect(punctuation(byte)).toBeUndefined();
        }
    });
});

describe('an edit', () => {
    const keys = (...path: string[]): Step[] => path;

    test('of what a wide indentation would nest stops at the bytes', () => {
        // The document indents by half its bytes, so each level written within it is indented as
        // wide as the document, and wider: what is written stops once it passes the bytes, and is
        // refused for them.
        const document = parse(`{\n${' '.repeat(500_000)}"a": 1\n}`);
        const path = keys('b', ...Array.from({ length: 60 }, (_, name) => `k${name}`));
        const kind = (run: () => unknown): string => refused(run)[0];
        expect(kind(() => document.put(path, NewValue.null()))).toBe('too_large');
        let nested = NewValue.null();
        for (let level = 0; level < 60; level += 1) {
            nested = NewValue.array([nested]);
        }
        expect(kind(() => document.set(keys('a'), nested))).toBe('too_large');
        expect(kind(() => document.insert([], 'b', nested))).toBe('too_large');
    });

    test('a value of more items than one call takes as arguments is measured', () => {
        const many = NewValue.array(Array.from({ length: 200_000 }, () => NewValue.number('1')));
        expect(() => parse('{"a": 1}').set(['a'], many)).not.toThrow(RangeError);
    });

    test('that would pass the limits is refused', () => {
        const text = '{"a": [1]}';
        const document = parse(text, new Limits(11, 2));
        expect(refused(() => document.set(keys('a'), NewValue.string('abc')))).toEqual([
            'too_large',
            6,
        ]);
        expect(applied(text, document.set(keys('a'), NewValue.string('a')))).toBe('{"a": "a"}');
        const deep = NewValue.array([NewValue.array([])]);
        expect(refused(() => document.set(keys('a'), deep))).toEqual(['too_deep', 6]);
        expect(refused(() => document.set(['a', 0], NewValue.array([])))).toEqual(['too_deep', 7]);
        expect(refused(() => document.put(keys('b', 'c', 'd'), NewValue.null()))).toEqual([
            'too_deep',
            0,
        ]);
        expect(refused(() => document.insert([], 'bb', NewValue.null()))).toEqual(['too_large', 9]);
        expect(refused(() => document.rename(keys('a'), 'abcd'))).toEqual(['too_large', 2]);
        const empty = parse('{}', new Limits(4, 1));
        expect(refused(() => empty.insert([], 'a', NewValue.null()))).toEqual(['too_large', 1]);
        expect(() => document.set(keys('a'), deep)).toThrow('the text nests deeper than 2');
        expect(() => empty.insert([], 'a', NewValue.null())).toThrow(
            'the text is longer than 4 bytes',
        );
    });

    test('puts a raw value in as it is written', () => {
        const text = '{\n  "a": 1\n}';
        const raw = NewValue.object([['b', NewValue.raw('{"c" : [1,2], "\\u00e9": null}')]]);
        expect(applied(text, parse(text).set(keys('a'), raw))).toBe(
            '{\n  "a": {\n    "b": {"c" : [1,2], "\\u00e9": null}\n  }\n}',
        );
        expect(applied(text, parse(text).set(keys('a'), NewValue.raw('1')))).toBe(text);
    });

    test('takes a raw value that is one JSON value and nothing around it', () => {
        const text = '{"a": 1}';
        for (const raw of [
            '',
            ' 1',
            '1 ',
            '01',
            '[1,]',
            '1 2',
            '{"a"}',
            "'a'",
            '"\u0001"',
            '\uFEFF1',
        ]) {
            expect(
                refused(() => parse(text).set(keys('a'), NewValue.raw(raw))),
                raw,
            ).toEqual(['spelling', 6]);
            // Refused at the place of the value it is in.
            const within = (value: NewValue): NewValue => NewValue.array([value]);
            expect(refused(() => parse(text).insert([], 'b', within(NewValue.raw(raw))))).toEqual(
                refused(() => parse(text).insert([], 'b', within(NewValue.raw('01')))),
            );
        }
        // A number spelled wrong is refused where it is made, before any text is read.
        for (const number of ['1.', '.5', '+1', '1e', '0x1', '1_0', '١', '01', '', '1\n']) {
            expect(
                refused(() => NewValue.number(number)),
                number,
            ).toEqual(['spelling', 0]);
        }
    });

    test('takes a number in each spelling of its exponent JSON has', () => {
        const text = '{"a": 1}';
        for (const number of ['1e5', '1E5', '1e+5', '1E-5', '2.5e10', '-0e-00']) {
            expect(applied(text, parse(text).set(keys('a'), NewValue.number(number))), number).toBe(
                `{"a": ${number}}`,
            );
        }
    });

    test('holds a raw value to the limits of its place', () => {
        const text = '{"a": [1]}';
        const document = parse(text, new Limits(16, 3));
        const two = NewValue.raw('[[]]');
        expect(applied(text, document.set(keys('a'), two))).toBe('{"a": [[]]}');
        expect(refused(() => document.set(keys('a'), NewValue.array([two])))).toEqual([
            'too_deep',
            6,
        ]);
        expect(refused(() => document.set(['a', 0], two))).toEqual(['too_deep', 7]);
        expect(refused(() => document.set(keys('a'), NewValue.raw('"a long string"')))).toEqual([
            'too_large',
            6,
        ]);
        const long = NewValue.raw(`"${'a'.repeat(20)}"`);
        expect(refused(() => document.set(keys('a'), long))).toEqual(['too_large', 6]);
    });

    test('puts objects only so deep', () => {
        const document = parse('{}');
        const path = (depth: number): Step[] => Array.from({ length: depth }, () => 'a');
        expect(refused(() => document.put(path(129), NewValue.string('b')))[0]).toBe('too_deep');
        const written = applied('{}', document.put(path(128), NewValue.string('b')));
        let found: unknown = read(written);
        for (let level = 0; level < 128; level += 1) {
            found = (found as { member(name: string): unknown }).member('a');
        }
        expect(found).toBe('b');
    });

    test('finds what an earlier one made', () => {
        let text = '{}';
        for (const [path, value] of [
            [['a', 'b'], '1'],
            [['a', 'c'], '2'],
        ] as const) {
            text = applied(text, parse(text).put(path, NewValue.string(value)));
        }
        text = applied(text, parse(text).remove(keys('a', 'b')));
        expect(text).toBe('{\n  "a": {\n    "c": "2"\n  }\n}');
    });

    test('puts through an index it finds, and never adds one', () => {
        const path: Step[] = ['a', 0, 'c'];
        let text = '{"a": [{"b": 1}]}';
        // The object has no comma of its own, and the document none to follow.
        expect(applied(text, parse(text).put(path, NewValue.bool(true)))).toBe(
            '{"a": [{"b": 1,"c": true}]}',
        );
        text = '{"a": [{"b": 1}], "d": 2}';
        expect(applied(text, parse(text).put(path, NewValue.bool(true)))).toBe(
            '{"a": [{"b": 1, "c": true}], "d": 2}',
        );
        text = '{"a": [{"b": 1}]}';
        expect(refused(() => parse(text).put(['x', 0], NewValue.null()))).toEqual(['no_path', 0]);
        expect(refused(() => parse(text).put(['a', 1], NewValue.null()))).toEqual(['no_path', 6]);
        expect(refused(() => parse(text).put(['a', 'b'], NewValue.null()))).toEqual([
            'mismatch',
            6,
        ]);
        expect(applied(text, parse(text).put(['a', 0, 'b'], NewValue.number('2')))).toBe(
            '{"a": [{"b": 2}]}',
        );
    });

    test('inserts at a place that is a whole number, and none past the last member', () => {
        const document = parse('{"a": 1}');
        expect(() => document.insertAt([], -1, 'b', NewValue.null())).toThrow(RangeError);
        expect(() => document.insertAt([], 0.5, 'b', NewValue.null())).toThrow(RangeError);
        expect(refused(() => document.insertAt([], 2, 'b', NewValue.null()))).toEqual([
            'no_path',
            0,
        ]);
        expect(document.insertAt([], 1, 'b', NewValue.null()).apply('{"a": 1}')).toBe(
            '{"a": 1,"b": null}',
        );
    });

    test('keeps keys in the order of their UTF-8, as Rust orders them', () => {
        // In UTF-16, the surrogates of 😀 come before ﬀ; in UTF-8 and in code points, after.
        const text = '{"ﬀ": 1, "😀": 2}';
        expect(applied(text, parse(text).insert([], '\uffff', NewValue.null()))).toBe(
            '{"ﬀ": 1, "\uffff": null, "😀": 2}',
        );
    });
});

/** How a document whose strings are `strings` writes `text` it is given, with its quotes. */
function written(strings: string, text: string): string {
    const document = `{"x": 0, "d": [${strings}]}`;
    const edited = parse(document).set(['x'], NewValue.string(text)).apply(document);
    return edited.slice('{"x": '.length, edited.indexOf(', "d": ['));
}

describe('what a document shows of its strings', () => {
    test('escapes a character past ASCII where it escapes one and writes none as it is', () => {
        expect(written('"\\u00e9", "\x7f"', 'é')).toBe('"\\u00e9"');
        expect(written('"\\u0080"', 'é')).toBe('"\\u00e9"');
        expect(written('"\\u00e9"', '\u0080')).toBe('"\\u0080"');
        expect(written('"\\u00e9", "é"', 'é')).toBe('"é"');
    });

    test('writes the digits of an escape in upper case where its letters are all so', () => {
        expect(written('"\\u000A"', '\u001b')).toBe('"\\u001B"');
        expect(written('"\\u000F"', '\u001b')).toBe('"\\u001B"');
        expect(written('"\\u0021"', '\u001b')).toBe('"\\u001b"');
        expect(written('"\\u000a\\u000B"', '\u001b')).toBe('"\\u001b"');
        expect(written('"\\u000f\\u000B"', '\u001b')).toBe('"\\u001b"');
    });

    test('writes a slash short only where it is escaped short and never written', () => {
        expect(written('"\\/"', '/a')).toBe('"\\/a"');
        expect(written('"\\/", "/"', '/')).toBe('"/"');
        expect(written('"\\u002f\\n"', '/')).toBe('"\\u002f"');
        expect(written('"\\u002f\\ud83d\\ude00"', '/')).toBe('"\\u002f"');
        expect(written('"\\/", "\\u003c"', '<')).toBe('"\\u003c"');
    });

    test('writes half of a pair of surrogates as U+FFFD, and no whole character so', () => {
        expect(written('"a"', '\ud800')).toBe('"\ufffd"');
        expect(written('"a"', '\udfff')).toBe('"\ufffd"');
        expect(written('"a"', '\ud7ff')).toBe('"\ud7ff"');
        expect(written('"a"', '\ue000')).toBe('"\ue000"');
    });

    test('is never shown by a value written on its own', () => {
        expect(NewValue.string('\ud800 \udfff \ud7ff \ue000 /').compact()).toBe(
            '"\\ud800 \\udfff \ud7ff \ue000 /"',
        );
        expect(Style.compact().lead).toBe('');
    });
});

describe('an edit, at its edges', () => {
    test('that inserts at a place that is no whole number says so', () => {
        const document = parse('{}');
        expect(() => document.insertAt([], -1, 'a', NewValue.null())).toThrow(
            new RangeError('-1 is no place among the members of an object'),
        );
    });

    test('holds an inserted value to the depth its object leaves', () => {
        const document = parse('{"a": {}}', new Limits(BYTES, 2));
        expect(refused(() => document.insert(['a'], 'b', NewValue.object([])))).toEqual([
            'too_deep',
            6,
        ]);
        expect(document.insert(['a'], 'b', NewValue.null()).apply('{"a": {}}')).toBe(
            '{"a": {"b": null}}',
        );
    });

    test('takes the space around the comma nearest where it inserts', () => {
        const text = '{"a":1,"b":2, "c":3}';
        expect(applied(text, parse(text).insertAt([], 2, 'x', NewValue.number('0')))).toBe(
            '{"a":1,"b":2, "x":0, "c":3}',
        );
    });

    test('may make a text as long as the limits allow', () => {
        expect(parse('[1]', new Limits(4)).set([0], NewValue.number('12')).apply('[1]')).toBe(
            '[12]',
        );
    });

    test('reads keys written twice in a row as in order', () => {
        const text = '{"a":1,"a":2,"c":3}';
        expect(applied(text, parse(text).insert([], 'b', NewValue.number('0')))).toBe(
            '{"a":1,"a":2,"b":0,"c":3}',
        );
    });

    test('changes nothing where the value says what the new one does, and only then', () => {
        const unchanged = (text: string, value: NewValue): boolean =>
            parse(text).set([0], value).isEmpty();
        expect(unchanged('[null]', NewValue.null())).toBe(true);
        expect(unchanged('[true]', NewValue.bool(true))).toBe(true);
        expect(unchanged('[true]', NewValue.bool(false))).toBe(false);
        expect(unchanged('["1"]', NewValue.string('1'))).toBe(true);
        expect(applied('["1"]', parse('["1"]').set([0], NewValue.number('1')))).toBe('[1]');
        expect(applied('[1]', parse('[1]').set([0], NewValue.string('1')))).toBe('["1"]');
    });

    test('keeps a replacement inside another after it, and refuses the two at the inner one', () => {
        const edits = new Edits();
        edits.replace(0, 10, 'a');
        edits.replace(5, 6, 'b');
        expect(edits.replacements().map(({ range }) => range)).toEqual([
            [0, 10],
            [5, 6],
        ]);
        expect(refused(() => edits.apply('0123456789'))).toEqual(['range', 5]);
    });

    test('shows its name and what it holds by their counts', () => {
        const edits = new Edits();
        edits.replace(1, 2, 'é');
        expect(inspect(edits)).toBe(
            'Edits { replacements: [ Replacement { range: [ 1, 2 ], bytes: 2 } ] }',
        );
        expect(inspect(NewValue.string('s'))).toBe("NewValue { kind: 'string' }");
    });
});
