// The limits a caller is given where it sets none, and how deep a file's arrays and inline tables
// nest, are the Rust crate's, as the crate's own test writes them into its tables, so the two
// cannot drift.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { BYTES, LINES, Limits, MOST_DEPTH } from '../src/index.ts';

test('the default limits are the Rust crate’s', () => {
    const limits = new Limits();
    expect(tables('toml')['LIMITS']).toEqual({
        bytes: limits.mostBytes(),
        lines: limits.mostLines(),
    });
    expect(tables('toml')['LIMITS']).toEqual({ bytes: BYTES, lines: LINES });
});

test('the depth a file is read to is the Rust crate’s', () => {
    expect(tables('toml')['DEPTH']).toBe(MOST_DEPTH);
});
