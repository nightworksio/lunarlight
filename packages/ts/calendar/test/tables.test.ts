// The days of the 400 years the calendar repeats after are the Rust crate's, as the crate's own
// test writes them into its tables, so the two cannot drift.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { ERA } from '../src/index.ts';

test('the days of an era are the Rust crate’s', () => {
    expect({ ERA }).toEqual(tables('calendar'));
});
