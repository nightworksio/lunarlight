// The standard retry, the one that never sends again, the most times a request is sent, how many
// times a change to a breaker is tried and the units an allowance counts in are the Rust crate's,
// as the crate's own test writes them into its tables, so the two cannot drift.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { MOST_TRIES } from '../src/breaking.ts';
import { Currency, MOST_SENDINGS, Retry } from '../src/index.ts';

/** A retry's settings as the crate's tables write them, each wait in milliseconds. */
function written(retry: Retry): Record<string, unknown> {
    return {
        attempts: retry.attempts,
        longest_ms: retry.longest,
        reset: retry.reset,
        timed_out: retry.timedOut,
        wait_ms: retry.wait,
    };
}

/** A unit as the crate's tables write it: its name for one of it, and for many. */
function named(unit: Currency): [string, string] {
    return [unit.one, unit.many];
}

test('the retries, the tries of a breaker and the units are the Rust crate’s', () => {
    expect({
        MOST_SENDINGS,
        RETRY: { NEVER: written(Retry.NEVER), STANDARD: written(Retry.STANDARD) },
        MOST_TRIES,
        CURRENCIES: {
            BYTES: named(Currency.BYTES),
            CHARACTERS: named(Currency.CHARACTERS),
            REQUESTS: named(Currency.REQUESTS),
            TOKENS: named(Currency.TOKENS),
        },
    }).toEqual(tables('pace'));
});
