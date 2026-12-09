// Every list of words and every limit is the Rust crate's, as the crate's own test writes them into
// its tables, so the two cannot drift.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { HEADERS, TELLING } from '../src/credentials.ts';
import { VERSION } from '../src/index.ts';
import { NAMED, NAMING } from '../src/json.ts';
import { LONGEST } from '../src/marker.ts';
import { KEPT, LONGEST_BODY } from '../src/scrub.ts';

test('every list of words and every limit is the Rust crate’s', () => {
    expect({
        HEADERS: [...HEADERS],
        KEPT,
        LONGEST,
        LONGEST_BODY,
        NAMED,
        NAMING,
        TELLING,
        VERSION,
    }).toEqual(tables('cassette'));
});
