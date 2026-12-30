// The kinds a page is refused with are the Rust crate's, each saying what it says there, as the
// crate's own test writes them into its tables, so the two cannot drift.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { KINDS, kindSays } from '../src/index.ts';

test('the kinds are the Rust crate’s', () => {
    expect(tables('xml')).toEqual({ HTML_KINDS: KINDS.map((kind) => [kind, kindSays(kind)]) });
});
