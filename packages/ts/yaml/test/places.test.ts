// Where an edit is made, and what it is refused for, each side of each bound: the place a key goes
// at, how deep and how long what is written may be, and what counts as the text it was to write.
import { expect, test } from 'vitest';

import { Limits, Options, Yaml } from '../src/index.ts';
import { but, readsOf, writes } from '../src/edit.ts';
import { push, put, refused, set } from './edits.ts';

const putAt = (text: string, path: readonly string[], index: number): string => {
    const file = Yaml.read(text, new Options());
    file.putAt(path, index, 'x');
    return file.text;
};

test('the place after the last member is where put writes', () => {
    // A comment deeper than the keys stays below the key that is added, as it does for put.
    for (const text of ['a: 1 # c\n  # deeper\n\n', 'a: 1\n# end\n', 'a: 1']) {
        expect(putAt(text, ['z'], 1)).toBe(put(text, ['z'], 'x'));
    }
    expect(putAt('a: 1 # c\n  # deeper\n', ['z'], 1)).toBe('a: 1 # c\nz: x\n  # deeper\n');
});

test('a key is added above a line of spaces, which is no comment of the member before it', () => {
    expect(putAt('a: 1\n   \nb: 2\n', ['z'], 1)).toBe('a: 1\nz: x\n   \nb: 2\n');
    expect(putAt('a: 1\n  # of a\nb: 2\n', ['z'], 1)).toBe('a: 1\n  # of a\nz: x\nb: 2\n');
});

test('a place is asked of the keys that are added, and of no value that is there', () => {
    expect(putAt('a: 1\n', ['a'], 9)).toBe('a: x\n');
    expect(putAt('a:\n', ['a', 'b'], 0)).toBe('a:\n  b: x\n');
    expect(refused(() => putAt('a:\n', ['a', 'b'], 1))[0]).toBe('no_path');
});

test('a null is no mapping to an edit that adds no keys', () => {
    expect(refused(() => set('a:\n', ['a', 'b'], 'x'))).toEqual(['mismatch', 1]);
    expect(put('a:\n', ['a', 'b'], 'x')).toBe('a:\n  b: x\n');
});

test('keys under a null are refused for their depth where they would be added', () => {
    const within = (depth: number) => new Options({ limits: new Limits().depth(depth) });
    expect(put('a:\n', ['a', 'b', 'c'], 'x', within(3))).toBe('a:\n  b:\n    c: x\n');
    expect(refused(() => put('a:\n', ['a', 'b', 'c'], 'x', within(2)))).toEqual(['too_deep', 1]);
});

test('a key is as long as it may be as it is spelled where it stands', () => {
    // Only brackets have it in quotes, for its comma.
    const key = `a,${'k'.repeat(1022)}`;
    expect(put('a: 1\n', [key], 'x')).toBe(`a: 1\n${key}: x\n`);
    expect(put('', [key], 'x')).toBe(`${key}: x\n`);
    const item = new Map([[key, 'x']]);
    expect(push('- 1\n', [], item)).toBe(`- 1\n- ${key}: x\n`);
    expect(refused(() => push('[1]\n', [], item))[0]).toBe('long_key');
});

test('a text of fewer events than it keeps is not the one an edit was to write', () => {
    const reads = readsOf(Array.from('- a\n- a\n'));
    const items = reads.filter(({ event }) => event.kind === 'Scalar');
    expect(items).toHaveLength(2);
    expect(but(items, items, 1, 1, (fresh) => fresh.length === 0)).toBe(true);
    // The one item is the first of the two and the last of them, and not both.
    expect(but(items, items.slice(0, 1), 1, 1, (fresh) => fresh.length === 0)).toBe(false);
});

test('a scalar is no collection that was to be written', () => {
    const chars = Array.from('a');
    const [scalar] = readsOf(chars).filter(({ event }) => event.kind === 'Scalar');
    const events = scalar === undefined ? [] : [scalar];
    for (const mapping of [true, false]) {
        const open = { kind: 'open', mapping, empty: false } as const;
        expect(writes(events, chars, [open], 'core')).toBe(false);
    }
    expect(writes(events, chars, [{ kind: 'scalar', value: 'a' }], 'core')).toBe(true);
    // The alias of an anchor is none of what is written.
    const aliased = Array.from('[&x a, *x]');
    const alias = readsOf(aliased).filter(({ event }) => event.kind === 'Alias');
    expect(writes(alias, aliased, [{ kind: 'scalar', value: 'a' }], 'core')).toBe(false);
});
