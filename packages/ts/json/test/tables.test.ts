// The limits a caller is given where it sets none, the most spaces an indent is, and how much more
// than its text a session holds before it compacts are the Rust crate's, as the crate's own test
// writes them into its tables, so the two cannot drift.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { BYTES, COMPACTS_PAST, DEPTH, Limits, MOST_INDENT } from '../src/index.ts';

test('the default limits are the Rust crate’s', () => {
    const limits = new Limits();
    expect(tables('json')['LIMITS']).toEqual({
        bytes: limits.mostBytes(),
        depth: limits.mostDepth(),
    });
    expect(tables('json')['LIMITS']).toEqual({ bytes: BYTES, depth: DEPTH });
});

test('the widest indent and when a session compacts are the Rust crate’s', () => {
    expect(tables('json')['MOST_INDENT']).toBe(MOST_INDENT);
    expect(tables('json')['COMPACTS_PAST']).toBe(COMPACTS_PAST);
});
