import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { JsonError, JsonNumber, MOST_INDENT, NewValue, parse } from '../src/index.ts';

test('a value is written compact, and shows its kind alone', () => {
    const value = NewValue.object([
        ['b', NewValue.array([NewValue.string('x\n'), NewValue.number('1')])],
        ['a', NewValue.raw('{"c": null}')],
        ['t', NewValue.bool(true)],
        ['n', NewValue.null()],
    ]);
    expect(value.compact()).toBe('{"b":["x\\n",1],"a":{"c": null},"t":true,"n":null}');
    expect(JSON.stringify(NewValue.string('s3cr3t'))).toBe('{"kind":"string"}');
    expect(inspect(NewValue.string('s3cr3t'))).not.toContain('s3cr3t');
});

test('arrays and objects are written within each other, empty or not, a key given twice twice', () => {
    const value = NewValue.array([
        NewValue.array([]),
        NewValue.object([]),
        NewValue.array([NewValue.object([['', NewValue.array([])]])]),
        NewValue.object([
            ['a', NewValue.number('1')],
            ['a', NewValue.array([NewValue.number('2'), NewValue.number('3')])],
        ]),
    ]);
    expect(value.compact()).toBe('[[],{},[{"":[]}],{"a":1,"a":[2,3]}]');
    expect(NewValue.bool(false).compact()).toBe('false');
});

test('an array nested deeper than the stack goes is written', () => {
    let value = NewValue.null();
    for (let depth = 0; depth < 10_000; depth++) {
        value = depth % 2 === 0 ? NewValue.array([value]) : NewValue.object([['a', value]]);
    }
    expect(value.compact()).toBe(`${'{"a":['.repeat(5_000)}null${']}'.repeat(5_000)}`);
    const long = NewValue.array(Array.from({ length: 200_000 }, () => NewValue.null()));
    expect(long.compact()).toBe(`[${Array.from({ length: 200_000 }, () => 'null').join(',')}]`);
});

test('strings are an array of each in its order', () => {
    expect(NewValue.strings(['b', 'a"']).compact()).toBe('["b","a\\""]');
    expect(NewValue.strings([]).compact()).toBe('[]');
});

test('a value is indented with each member and element on a line of its own', () => {
    const value = NewValue.object([
        ['m', NewValue.array([NewValue.string('x\n'), NewValue.number('1.50')])],
        ['b', NewValue.array([])],
        ['c', NewValue.object([])],
        [
            'o',
            NewValue.object([
                ['t', NewValue.bool(true)],
                ['n', NewValue.null()],
            ]),
        ],
        ['r', NewValue.raw('{"k" : [ 1 ]}')],
        ['m', NewValue.number('-0')],
    ]);
    expect(value.indented()).toBe(
        '{\n  "m": [\n    "x\\n",\n    1.50\n  ],\n  "b": [],\n  "c": {},\n  "o": {\n    "t": true,\n' +
            '    "n": null\n  },\n  "r": {"k" : [ 1 ]},\n  "m": -0\n}',
    );
    const list = NewValue.array([NewValue.array([NewValue.null()]), NewValue.bool(false)]);
    expect(list.indented('tab', 'crlf')).toBe('[\r\n\t[\r\n\t\tnull\r\n\t],\r\n\tfalse\r\n]');
    expect(list.indented(0)).toBe('[\n[\nnull\n],\nfalse\n]');
    expect(NewValue.null().indented(4, 'crlf')).toBe('null');
    expect(NewValue.raw(' 1 ').indented('tab')).toBe(' 1 ');
});

test('a value is indented as JSON.stringify lays it out', () => {
    const text = String.fromCodePoint(
        ...Array.from({ length: 0x81 }, (_, at) => at),
        0x2028,
        0x1f600,
    );
    const value = NewValue.object([
        [text, NewValue.string(text)],
        ['list', NewValue.strings(['a: b', 'c\r\n'])],
        ['empty', NewValue.array([])],
        ['nested', NewValue.object([['deeper', NewValue.object([])]])],
        ['version', NewValue.number('1')],
    ]);
    expect(value.indented()).toBe(JSON.stringify(JSON.parse(value.compact()), null, 2));
    expect(value.indented('tab')).toBe(JSON.stringify(JSON.parse(value.compact()), null, '\t'));
});

test('a value nested deeper than the stack goes is indented', () => {
    let value = NewValue.null();
    for (let depth = 0; depth < 10_000; depth++) {
        value = depth % 2 === 0 ? NewValue.array([value]) : NewValue.object([['a', value]]);
    }
    expect(value.indented(0)).toBe(`${'{\n"a": [\n'.repeat(5_000)}null${'\n]\n}'.repeat(5_000)}`);
});

/** What `make` throws, as its reason, its byte, its line and what it says. */
function refused(make: () => unknown): [string, number, number, string] {
    try {
        make();
    } catch (wrong) {
        if (wrong instanceof JsonError) {
            return [wrong.kind, wrong.at, wrong.line, wrong.message];
        }
        throw wrong;
    }
    throw new Error('it was made');
}

test('a number is made only where JSON spells one, and one handed over adds no member', () => {
    for (const written of ['0', '-0', '12', '1.50', '6.02e23', '1E-5', '-0e-00']) {
        expect(NewValue.number(written).compact()).toBe(written);
        expect(new JsonNumber(written).written).toBe(written);
    }
    const bad = 'line 1: the new value is not spelled as JSON spells one';
    for (const written of [
        '01',
        '+1',
        '1.',
        '.5',
        '',
        ' 1',
        '1 ',
        '1\n',
        'NaN',
        '1,"admin":true',
    ]) {
        expect(
            refused(() => NewValue.number(written)),
            written,
        ).toEqual(['spelling', 0, 1, bad]);
        expect(
            refused(() => new JsonNumber(written)),
            written,
        ).toEqual(['spelling', 0, 1, bad]);
    }
});

test('an indent is a whole number of spaces up to sixteen, or a tab', () => {
    expect(MOST_INDENT).toBe(16);
    const list = NewValue.array([NewValue.null()]);
    expect(list.indented(MOST_INDENT)).toBe(`[\n${' '.repeat(16)}null\n]`);
    const wide = 'line 1: an indent is wider than 16 spaces';
    expect(refused(() => list.indented(MOST_INDENT + 1))).toEqual(['too_wide', 0, 1, wide]);
    expect(refused(() => list.indented(Number.MAX_SAFE_INTEGER))).toEqual(['too_wide', 0, 1, wide]);
    for (const indent of [-1, 1.5, Number.NaN, Number.POSITIVE_INFINITY]) {
        expect(() => list.indented(indent), String(indent)).toThrow(/whole number of spaces/);
    }
    // A layout is refused before its text is read, too long or not.
    expect(refused(() => parse('[]', undefined, { indent: 17 }))).toEqual(['too_wide', 0, 1, wide]);
    expect(() => parse('[]', undefined, { indent: -2 })).toThrow(/whole number of spaces/);
    expect(parse('{}', undefined, { indent: 16 }).put(['a'], NewValue.null()).apply('{}')).toBe(
        `{\n${' '.repeat(16)}"a": null\n}`,
    );
});
