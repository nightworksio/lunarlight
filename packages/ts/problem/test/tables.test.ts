// What a process that ends on a problem exits with, and the retry a caller is given where it names
// none, are the Rust crate's, as the crate's own test writes them into its tables, so the two
// cannot drift. The tables hold the version of the index file too, which the crate alone reads.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { FAILURE, FIRST_RETRY, Retry } from '../src/index.ts';

test('the exit code and the default retry are the Rust crate’s', () => {
    const crate = tables('problem');
    const retry = new Retry();
    expect(retry.backoff.first).toBe(FIRST_RETRY);
    expect({
        FAILURE,
        RETRY: {
            attempts: retry.attempts,
            first_ms: retry.backoff.first,
            jitter: retry.backoff.jitter,
            longest_ms: retry.backoff.longest,
        },
    }).toEqual({ FAILURE: crate['FAILURE'], RETRY: crate['RETRY'] });
});
