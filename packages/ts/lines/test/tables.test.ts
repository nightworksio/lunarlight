// The measures a limit on a text's length is counted in are the Rust crate's, in its order, as the
// crate's own test writes them into its tables, so the two cannot drift.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { MEASURES } from '../src/index.ts';

test('the measures are the Rust crate’s, in its order', () => {
    expect({ MEASURES }).toEqual(tables('lines'));
});
