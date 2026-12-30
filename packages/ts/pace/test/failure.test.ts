import { HttpError } from '@nightworksio/lunarlight-http';
import { Code } from '@nightworksio/lunarlight-problem';
import { expect, test } from 'vitest';

import { Backoff, Failure, GivenUp, Hint, Retry } from '../src/index.ts';
import { NOTES, answer } from './scripted.ts';

const SECOND = 1000;
const HOUR = 3600 * SECOND;
const BACKOFF = new Backoff(SECOND, 60 * SECOND);
const CODE = Code.declared({
    code: 'ACME-4',
    status: 500,
    title: 'Not done',
    docs: 'Try again.',
    index: 'https://acme.example/errors',
});

/** The wait `failure` decides on for its try numbered `attempt` of three, waiting at most 12 hours. */
function decided(failure: Failure, attempt: number): number {
    return failure.decide(attempt, 3, BACKOFF, 12 * HOUR);
}

/** The `GivenUp` `work` throws. */
function givenUp(work: () => unknown): GivenUp {
    try {
        work();
    } catch (error) {
        if (error instanceof GivenUp) {
            return error;
        }
        throw error;
    }
    throw new Error('the work was not given up');
}

test('a reason is kept with its credentials withheld', () => {
    const failure = Failure.again('token=ghp_0123456789abcdefghijklmnopqrstuvwxyzAB failed');
    expect(failure.reason).not.toContain('ghp_0123');
    expect(String(failure)).toBe(failure.reason);
    const given = givenUp(() => Failure.never(failure.reason).decide(1, 3, BACKOFF, HOUR));
    expect(given.said).not.toContain('ghp_0123');
});

test('each failure says whether it passes and the wait it names', () => {
    const again = Failure.again('down');
    expect([again.kind, again.passes, again.named]).toEqual(['again', true, undefined]);
    const after = Failure.after('busy', 1500.5);
    expect([after.kind, after.passes, after.named]).toEqual(['after', true, 1500.5]);
    const never = Failure.never('gone');
    expect([never.kind, never.passes, never.named]).toEqual(['never', false, undefined]);
    for (const wait of [-1, Number.NaN, Number.POSITIVE_INFINITY]) {
        expect(() => Failure.after('busy', wait)).toThrow(
            `the wait a failure names is a wait of milliseconds, not ${wait}`,
        );
    }
    expect(Failure.after('now', 0).named).toBe(0);
});

test('work that was a request is decided as its retry decides the request', () => {
    const retry = Retry.STANDARD;
    const named = Failure.answered('busy', answer(503, [['Retry-After', '7']]), retry);
    expect([named.kind, named.named]).toEqual(['after', 7 * SECOND]);
    expect(Failure.answered('broken', answer(500), retry).kind).toBe('again');
    expect(Failure.answered('missing', answer(404), retry).kind).toBe('never');
    const slow = new HttpError('timed_out', NOTES, 'slow');
    expect(Failure.answered('slow', slow, retry).kind).toBe('never');
    const sent = new Retry({ attempts: 1, timedOut: true });
    expect(Failure.answered('slow', slow, sent).kind).toBe('again');
    // Neither the retry's attempts nor its longest wait are read.
    const short = new Retry({ attempts: 1, longest: SECOND });
    expect(Failure.answered('busy', answer(429, [['Retry-After', '120']]), short).named).toBe(
        120 * SECOND,
    );
    const hinted = Failure.answered('limited', answer(429, [], '{"retry_after": 3}'), retry, [
        Hint.seconds(['retry_after']),
    ]);
    expect(hinted.named).toBe(3 * SECOND);
    const unread = new Retry({ reset: false });
    const reset = answer(429, [['RateLimit-Reset', '5']]);
    expect(Failure.answered('limited', reset, retry).named).toBe(5 * SECOND);
    expect(Failure.answered('limited', reset, unread).kind).toBe('never');
});

test('a failure that may pass waits its backoff or the wait it names', () => {
    const down = Failure.again('down');
    expect([decided(down, 1), decided(down, 2)]).toEqual([SECOND, 2 * SECOND]);
    expect(down.decide(0, 3, BACKOFF, HOUR)).toBe(SECOND);
    const jittered = new Backoff(SECOND, 60 * SECOND, true);
    expect(down.decide(1, 3, jittered, HOUR, 32_768)).toBe(750);
    expect(down.decide(1, 3, jittered, HOUR)).toBe(SECOND);
    const busy = Failure.after('busy', 12 * HOUR);
    expect(decided(busy, 1)).toBe(12 * HOUR);
    expect(busy.decide(1, 3, jittered, 12 * HOUR, 0)).toBe(12 * HOUR);
});

test('work is given up where it never passes, its tries are spent or it asks too long', () => {
    const gone = givenUp(() => decided(Failure.never('gone'), 1));
    expect([gone.kind, gone.said, gone.message, gone.name]).toEqual([
        'refused',
        'gone',
        'gone',
        'GivenUp',
    ]);
    expect(givenUp(() => decided(Failure.never('gone'), 3)).kind).toBe('refused');
    const spent = givenUp(() => decided(Failure.again('down'), 3));
    expect([spent.kind, spent.said]).toEqual(['spent', 'its last try, 3 of 3, failed: down']);
    expect(givenUp(() => decided(Failure.again('down'), 4)).kind).toBe('spent');
    const past = givenUp(() => Failure.again('down').decide(5, 4, BACKOFF, 0));
    expect(past.said).toBe('its last try, 5 of 4, failed: down');
    const year = Failure.after('busy', 24 * 365 * HOUR);
    const tooLong = givenUp(() => decided(year, 1));
    expect([tooLong.kind, tooLong.said]).toEqual([
        'too_long',
        'it asked to wait 31536000s, longer than the 43200s it may wait: busy',
    ]);
    const fraction = givenUp(() => Failure.after('busy', 2999.9).decide(1, 3, BACKOFF, 1999.9));
    expect(fraction.said).toBe('it asked to wait 2s, longer than the 1s it may wait: busy');
    expect(givenUp(() => decided(Failure.after('busy', 13 * HOUR), 3)).kind).toBe('spent');
});

test('the tries and the longest wait are counts and a wait', () => {
    const down = Failure.again('down');
    expect(() => down.decide(-1, 3, BACKOFF, HOUR)).toThrow(RangeError);
    expect(() => down.decide(1, 2 ** 32, BACKOFF, HOUR)).toThrow(RangeError);
    expect(() => down.decide(1.5, 3, BACKOFF, HOUR)).toThrow(RangeError);
    expect(() => down.decide(1, 3, BACKOFF, -1)).toThrow(
        'the longest wait is a wait of milliseconds, not -1',
    );
    expect(down.decide(1, 2 ** 32 - 1, BACKOFF, HOUR)).toBe(SECOND);
});

test('a failure explains itself by whether trying again may do it', () => {
    const again = Failure.again('the service is down').explain(CODE);
    expect([again.what, again.means, again.todo, again.detail]).toEqual([
        'A piece of work was not done.',
        'It is tried again after its wait, and given up after its last try.',
        'Read why in the detail, and mend what the work needs.',
        'the service is down',
    ]);
    const never = Failure.never('the account is gone').explain(CODE);
    expect(never.means).toBe('It is given up at once, as trying again would only fail again.');
});
