// The years a reader reads in and the limits a file is held to by default are the Rust crate's, as
// the crate's own test writes them into its tables, so the two cannot drift.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { DEFAULTS, EARLIEST_YEAR, LATEST_YEAR } from '../src/own/limit.ts';

test('the years and the default limits are the Rust crate’s', () => {
    const crate = tables('statement');
    expect(EARLIEST_YEAR).toBe(crate['EARLIEST_YEAR']);
    expect(LATEST_YEAR).toBe(crate['LATEST_YEAR']);
    expect(DEFAULTS).toEqual(crate['LIMITS']);
});
