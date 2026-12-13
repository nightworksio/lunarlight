// Every list of words and every limit is the Rust crate's, as the crate's own test writes them into
// its tables, so the two cannot drift.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { FAILURES } from '../src/cassette.ts';
import { HEADERS, TELLING } from '../src/credentials.ts';
import { Limits, VERSION } from '../src/index.ts';
import { NAMED, NAMING } from '../src/json.ts';
import { MOST_MARKER_CHARS } from '../src/marker.ts';
import { KEPT, MOST_BODY_BYTES, SHORTEST_FROM_URL } from '../src/scrub.ts';

test('every list of words and every limit is the Rust crate’s', () => {
    expect({
        FAILURES,
        HEADERS: [...HEADERS],
        KEPT,
        LIMITS: { bytes: new Limits().mostBytes() },
        MOST_MARKER_CHARS,
        MOST_BODY_BYTES,
        NAMED,
        NAMING,
        SHORTEST_FROM_URL,
        TELLING,
        VERSION,
    }).toEqual(tables('cassette'));
});
