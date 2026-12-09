import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { NewValue } from '../src/index.ts';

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
