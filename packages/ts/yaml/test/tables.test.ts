// The limits a caller is given where it sets none, and the names of the ways a plain `<<` key is
// read and of the readers a text is quoted for, are the Rust crate's, as the crate's own test writes them into its tables, so the two
// cannot drift.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { MOST_KEY_CHARS } from '../src/tree.ts';
import { BYTES, DEPTH, Limits, MERGE_KEYS, QUOTING, VALUES } from '../src/index.ts';

test('the default limits are the Rust crate’s', () => {
    const limits = new Limits();
    expect(tables('yaml')['LIMITS']).toEqual({
        bytes: limits.mostBytes(),
        depth: limits.mostDepth(),
    });
    expect(tables('yaml')['LIMITS']).toEqual({ bytes: BYTES, depth: DEPTH });
    expect(tables('yaml')['VALUES']).toBe(VALUES);
});

test('the ways a plain `<<` key is read are the Rust crate’s, by its names', () => {
    expect(tables('yaml')['MERGE_KEYS']).toEqual(MERGE_KEYS);
});

test('the readers a text is quoted for are the Rust crate’s, by its names', () => {
    expect(tables('yaml')['QUOTING']).toEqual(QUOTING);
});

test('the most characters a key added is written in is the Rust crate’s', () => {
    expect(tables('yaml')['MOST_KEY_CHARS']).toBe(MOST_KEY_CHARS);
});
