// Every bound is the Rust crate's, as the crate's own test writes them into its tables, so the two
// cannot drift.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    MOST_ANSWER_BYTES,
    MOST_ENDPOINT_BYTES,
    MOST_SUBSCRIPTION_BYTES,
    MOST_TOPIC_CHARS,
    MOST_TTL,
} from '../src/index.ts';

test('every bound is the Rust crate’s', () => {
    expect({
        MOST_ANSWER_BYTES,
        MOST_ENDPOINT_BYTES,
        MOST_SUBSCRIPTION_BYTES,
        MOST_TOPIC_CHARS,
        MOST_TTL,
    }).toEqual(tables('webpush'));
});
