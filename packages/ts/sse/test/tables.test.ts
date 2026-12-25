// The limits a caller is given where it sets none, and the longest wait a stream asks for, are the
// Rust crate's, as the crate's own test writes them into its tables, so the two cannot drift.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { Limits, MOST_RETRY } from '../src/index.ts';

test('the default limits are the Rust crate’s', () => {
    const limits = new Limits();
    expect(tables('sse')['LIMITS']).toEqual({
        line: limits.mostLine(),
        event: limits.mostEvent(),
        held: limits.mostHeld(),
    });
});

test('the longest wait a stream asks for is the Rust crate’s', () => {
    expect(tables('sse')['MOST_RETRY']).toBe(MOST_RETRY);
});
