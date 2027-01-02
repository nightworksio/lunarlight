// The constants are the Rust crate's, as the crate's own test writes them into its tables, so the
// two cannot drift.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { MOST_CONTROL_BYTES, MESSAGE } from '../src/index.ts';

test('the most bytes of a control frame and of a message are the Rust crate’s', () => {
    expect(tables('socket')).toEqual({ MOST_CONTROL_BYTES, MESSAGE });
});
