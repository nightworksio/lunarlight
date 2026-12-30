import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { Alike, Difference } from '../src/index.ts';

const alike = new Alike();

function pointers(held: unknown, taken: unknown, by: Alike = alike): readonly string[] | null {
    return by.difference(held, taken)?.pointers ?? null;
}

test('a difference says where in words, and never what', () => {
    const difference = alike.difference({ a: '{"b":"secret"}' }, { a: '{"b":"other"}' });
    expect(difference?.pointer).toBe('/a');
    expect(String(difference)).toBe('the values differ at "/a", in the JSON it holds at "/b"');
    expect(new Difference([]).pointer).toBe('');
    expect(String(new Difference([]))).toBe('');
});

test('a difference withholds each key the rules that ship change, and only those', () => {
    // Built from pieces, so that no scanner takes it for a leak.
    const token = ['ghp', '_0123456789abcdefghij', 'ABCDEFGHIJ012345'].join('');
    const difference = Alike.exact().difference(
        { [token]: { 'a/b': 1 } },
        { [token]: { 'a/b': 2 } },
    );
    expect(difference?.pointers).toEqual(['/[REDACTED]/a~1b']);
    expect(String(difference)).toBe('the values differ at "/[REDACTED]/a~1b"');
    expect(inspect(difference)).not.toContain(token);
    const url = ['https://u:', 'hunter2', '@h.example/'].join('');
    expect(
        pointers(
            { doc: JSON.stringify({ '~x': { [url]: [1] } }) },
            { doc: JSON.stringify({ '~x': { [url]: [2] } }) },
        ),
    ).toEqual(['/doc', '/~0x/[REDACTED]/0']);
    expect(pointers({ [token]: 1 }, {})).toEqual(['/[REDACTED]']);
    expect(pointers({ password: [1] }, { password: [2] })).toEqual(['/password/0']);
});

test('each shape is held to its shape, and only where asked for', () => {
    const uuid = '3f2b8c1e-9a4d-4f6b-8e2a-1c5d7e9f0a3b';
    const other = 'a1b2c3d4-e5f6-4a7b-8c9d-0e1f2a3b4c5d';
    expect(pointers(uuid, other)).toBeNull();
    expect(pointers(uuid, other, Alike.exact())).toEqual(['']);
    expect(pointers(uuid, other, Alike.exact().uuids())).toBeNull();
    expect(pointers('', '', Alike.exact().hex(0))).toBeNull();
    expect(pointers('ab', 'cd', Alike.exact().hex(2))).toBeNull();
    const moment = '2026-10-24T05:12:33Z';
    expect(pointers(moment, '2026-10-24T05:12:34Z', Alike.exact().moments())).toBeNull();
    expect(pointers(moment, '2026-10-24T05:12:34Z', Alike.exact())).toEqual(['']);
});

test('a moment is one on the calendar and the clock', () => {
    const exact = Alike.exact().moments();
    const held = '2024-02-29T23:59:60.5+23:59';
    for (const taken of [
        '2000-02-29T00:00:00Z',
        '2024-04-30T00:00:00z',
        '2024-12-31t00:00:00-01:00',
    ]) {
        expect(pointers(held, taken, exact), taken).toBeNull();
    }
    for (const taken of [
        '1900-02-29T00:00:00Z',
        '2023-02-29T00:00:00Z',
        '2024-04-31T00:00:00Z',
        '2024-13-01T00:00:00Z',
        '2024-00-01T00:00:00Z',
        '2024-01-00T00:00:00Z',
        '2024-01-01T24:00:00Z',
        '2024-01-01T00:60:00Z',
        '2024-01-01T00:00:61Z',
        '2024-01-01T00:00:00+24:00',
        '2024-01-01T00:00:00+00:60',
        '2024-01-01T00:00:00.Z',
        '2024-01-01 00:00:00Z',
    ]) {
        expect(pointers(held, taken, exact), taken).toEqual(['']);
    }
});

test('a text holds a document only where it is a list or an object the Rust crate reads too', () => {
    const deep = (depth: number) => `${'['.repeat(depth)}${']'.repeat(depth)}`;
    expect(pointers(deep(127), `${deep(127)} `)).toBeNull();
    expect(pointers(deep(128), `${deep(128)} `)).toEqual(['']);
    expect(pointers('["\\"[[["]', '["\\"[[[" ]')).toBeNull();
    expect(pointers('[1e999]', '[1e999 ]')).toEqual(['']);
    expect(pointers('["\\ud800"]', '["\\ud800" ]')).toEqual(['']);
    expect(pointers('{"\\ud800":1}', '{"\\ud800":1 }')).toEqual(['']);
    expect(pointers('[1', '[1 ')).toEqual(['']);
    expect(pointers('"a"', '"b"')).toEqual(['']);
});

test('a text whose JSON names a key twice holds no document', () => {
    // Read as a document, the two would be alike, the second `a` winning.
    expect(pointers({ doc: '{"a":1,"a":2}' }, { doc: '{"a":2}' })).toEqual(['/doc']);
    expect(pointers({ doc: '[{"a":1}]' }, { doc: '[{"a":1,"\\u0061":1}]' })).toEqual(['/doc']);
    // As texts, the same one is alike all the same.
    expect(pointers({ doc: '{"a":1,"a":2}' }, { doc: '{"a":1,"a":2}' })).toBeNull();
});

test('values of other kinds differ, and equal ones do not', () => {
    expect(pointers([1], { 0: 1 })).toEqual(['']);
    expect(pointers({ a: [] }, { a: [] })).toBeNull();
    expect(pointers(true, true)).toBeNull();
    expect(pointers(0, -0)).toBeNull();
});

test('a text of a shape is that shape whole, and nothing else of its length is', () => {
    const uuid = '3f2b8c1e-9a4d-4f6b-8e2a-1c5d7e9f0a3b';
    const moment = '2026-10-24T05:12:33Z';
    for (const [held, taken] of [
        ['x'.repeat(32), 'y'.repeat(32)],
        [`x${uuid}`, `y${uuid}`],
        [`${uuid}x`, `${uuid}y`],
        [`x${moment}`, `y${moment}`],
        [`${moment}x`, `${moment}y`],
    ]) {
        expect(pointers(held, taken), held).toEqual(['']);
    }
});

test('an item or a member only one of two values has is a difference, whatever it holds', () => {
    expect(pointers([undefined], [])).toEqual(['/0']);
    expect(pointers([], [undefined])).toEqual(['/0']);
    expect(pointers([1, 2, 3], [1])).toEqual(['/1']);
    expect(pointers([1, 2], [1, 2])).toBeNull();
    expect(pointers({ a: undefined }, {})).toEqual(['/a']);
    expect(pointers({}, { a: undefined })).toEqual(['/a']);
});

test('a text with half a character written as itself holds no document', () => {
    expect(pointers('["\ud800"]', '["\ufffd"]')).toEqual(['']);
});
