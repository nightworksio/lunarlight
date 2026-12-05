import { expect, test } from 'vitest';

import { type Retry, STANDARD, again, s, said } from '../src/index.ts';

test('each failure but the last is worth another go after a longer wait', () => {
    expect([1, 2, 3, 4].map((attempt) => again(STANDARD, attempt))).toEqual([
        200,
        400,
        undefined,
        undefined,
    ]);
});

test('nothing has been tried at zero attempts, so there is nothing to retry', () => {
    expect(again(STANDARD, 0)).toBeUndefined();
    expect(again(STANDARD, -1)).toBeUndefined();
});

test('the standard flurry fits inside somebody watching a check run', () => {
    expect(STANDARD).toEqual({ attempts: 3, wait: 200 });
    expect(Object.isFrozen(STANDARD)).toBe(true);
});

test('a policy of its own tries as often and waits as long as it says', () => {
    const patient: Retry = { attempts: 5, wait: 1000 };
    expect(again(patient, 4)).toBe(4000);
    expect(again(patient, 5)).toBeUndefined();
    expect(said(patient, 4)).toBeUndefined();
    expect(said(patient, 5)).toBe('still failing after 5 attempts');
});

test('only something tried to exhaustion is called persistent', () => {
    expect(said(STANDARD, 1)).toBeUndefined();
    expect(said(STANDARD, 2)).toBeUndefined();
    expect(said(STANDARD, 3)).toBe('still failing after 3 attempts');
    const once: Retry = { attempts: 1, wait: 0 };
    expect(said(once, 1)).toBeUndefined();
    expect(said(once, 2)).toBe('still failing after 2 attempts');
});

test('one is singular and everything else is not', () => {
    expect([s(1), s(0), s(2), s(Number.MAX_SAFE_INTEGER)]).toEqual(['', 's', 's', 's']);
});
