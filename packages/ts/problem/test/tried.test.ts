import { expect, test } from 'vitest';

import { Backoff, MOST_FAILURES, MOST_WAIT } from '@nightworksio/lunarlight-backoff';

import { FIRST_RETRY, Retry, s, stillFailing } from '../src/index.ts';

test('only something tried again is called persistent', () => {
    expect(stillFailing(0), 'nobody tried at all').toBeUndefined();
    expect(stillFailing(1), 'nobody tried twice').toBeUndefined();
    expect(stillFailing(2)).toBe('still failing after 2 attempts');
    expect(stillFailing(4_294_967_295)).toBe('still failing after 4294967295 attempts');
});

test('one is singular and everything else is not', () => {
    expect([s(1), s(0), s(2), s(Number.MAX_SAFE_INTEGER)]).toEqual(['', 's', 's', 's']);
});

test('a retry waits twice as long each time until its attempts are spent', () => {
    const retry = new Retry();
    expect([
        retry.attempts,
        retry.backoff.first,
        retry.backoff.longest,
        retry.backoff.jitter,
    ]).toEqual([3, FIRST_RETRY, MOST_WAIT, false]);
    expect([0, 1, 2, 3, -1].map((attempt) => retry.again(attempt))).toEqual([
        undefined,
        200,
        400,
        undefined,
        undefined,
    ]);
    const five = new Retry(5);
    expect([1, 2, 3, 4, 5].map((attempt) => five.again(attempt))).toEqual([
        200,
        400,
        800,
        1600,
        undefined,
    ]);
    const spread = new Retry(4, new Backoff(1000, 60_000, true));
    expect([spread.again(1), spread.again(2, 32_768), spread.again(3, 32_768)]).toEqual([
        1000, 1500, 3000,
    ]);
    const longest = new Retry(Number.MAX_SAFE_INTEGER);
    expect(
        longest.again(Number.MAX_SAFE_INTEGER - 1),
        'a wait too long to count is the longest',
    ).toBe(MOST_WAIT);
    expect(longest.again(MOST_FAILURES + 2)).toBe(MOST_WAIT);
    expect(longest.again(31)).toBe(200 * 2 ** 30);
    expect(() => spread.again(2, 65_536)).toThrow(RangeError);
});

test('only a failure that survived its retries is said to persist', () => {
    const retry = new Retry();
    expect([1, 2, 3, 4].map((attempts) => retry.said(attempts))).toEqual([
        undefined,
        undefined,
        'still failing after 3 attempts',
        'still failing after 4 attempts',
    ]);
    expect(
        [1, 2].map((attempts) => new Retry(1).said(attempts)),
        'one attempt is never persistence',
    ).toEqual([undefined, 'still failing after 2 attempts']);
    expect(new Retry(5).said(4)).toBeUndefined();
});
