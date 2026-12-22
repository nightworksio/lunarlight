// The longest tag that is read and how many entries of a header are read are the Rust crate's, as
// the crate's own test writes them into its tables, so the two cannot drift.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { MOST_BYTES } from '../src/error.ts';
import { AcceptLanguage, Tag } from '../src/index.ts';

test('the bounds are the Rust crate’s', () => {
    expect(tables('locale')).toEqual({
        MOST_BYTES: Tag.MOST_BYTES,
        MOST_ENTRIES: AcceptLanguage.MOST_ENTRIES,
    });
    expect(MOST_BYTES).toBe(Tag.MOST_BYTES);
});
