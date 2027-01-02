import { HttpError } from '@nightworksio/lunarlight-http';
import { Code } from '@nightworksio/lunarlight-problem';
import { expect, test } from 'vitest';

import { Backoff, Failure, GivenUp, Hint, Retry, Tries } from '../src/index.ts';
import { NOTES, answer } from './scripted.ts';

const SECOND = 1000;
const HOUR = 3600 * SECOND;
const BACKOFF = new Backoff(SECOND, 60 * SECOND);
const TRIES = new Tries(3, BACKOFF, 12 * HOUR);
const CODE = Code.declared({
    code: 'ACME-4',
    status: 500,
    title: 'Not done',
    docs: 'Try again.',
    index: 'https://acme.example/errors',
});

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
    const given = givenUp(() => TRIES.decide(1, Failure.never(failure.reason)));
    expect(given.message).not.toContain('ghp_0123');
});

test('each failure says whether it passes and the wait it names', () => {
    const again = Failure.again('down');
    expect([again.kind, again.passes, again.named]).toEqual(['again', true, undefined]);
    const after = Failure.after('busy', 1500.5);
    expect([after.kind, after.passes, after.named]).toEqual(['after', true, 1500.5]);
    const never = Failure.never('gone');
    expect([never.kind, never.passes, never.named]).toEqual(['never', false, undefined]);
    expect(JSON.stringify(never.said)).toBe(
        '{"id":"pace.work.failed","arguments":{"reason":null}}',
    );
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
    expect([TRIES.decide(1, down), TRIES.decide(2, down)]).toEqual([SECOND, 2 * SECOND]);
    expect(TRIES.decide(0, down)).toBe(SECOND);
    const jittered = new Tries(3, new Backoff(SECOND, 60 * SECOND, true), 12 * HOUR);
    expect(jittered.decide(1, down, 32_768)).toBe(750);
    expect(jittered.decide(1, down)).toBe(SECOND);
    const busy = Failure.after('busy', 12 * HOUR);
    expect(TRIES.decide(1, busy)).toBe(12 * HOUR);
    expect(jittered.decide(1, busy, 0)).toBe(12 * HOUR);
});

test('work is given up where it never passes, its tries are spent or it asks too long', () => {
    const gone = givenUp(() => TRIES.decide(1, Failure.never('gone')));
    expect([gone.kind, gone.message, gone.name]).toEqual(['refused', 'gone', 'GivenUp']);
    expect(gone.said.id).toBe('pace.work.failed');
    expect(givenUp(() => TRIES.decide(3, Failure.never('gone'))).kind).toBe('refused');
    const spent = givenUp(() => TRIES.decide(3, Failure.again('down')));
    expect([spent.kind, spent.message]).toEqual(['spent', 'its last try, 3 of 3, failed: down']);
    expect(JSON.stringify(spent.said)).toBe(
        '{"id":"pace.work.spent","arguments":{"attempt":3,"most":3,"reason":null}}',
    );
    const past = givenUp(() => new Tries(4, BACKOFF, 0).decide(5, Failure.again('down')));
    expect(past.message).toBe('its last try, 5 of 4, failed: down');
    expect(givenUp(() => TRIES.decide(4, Failure.again('down'))).kind).toBe('spent');
    const year = Failure.after('busy', 24 * 365 * HOUR);
    const tooLong = givenUp(() => TRIES.decide(1, year));
    expect([tooLong.kind, tooLong.message]).toEqual([
        'too_long',
        'it asked to wait 31536000s, longer than the 43200s it may wait: busy',
    ]);
    expect(JSON.stringify(tooLong.said)).toBe(
        '{"id":"pace.work.too_long","arguments":{"after":31536000,"longest":43200,"reason":null}}',
    );
    const short = new Tries(3, BACKOFF, 1999.9);
    const fraction = givenUp(() => short.decide(1, Failure.after('busy', 2999.9)));
    expect(fraction.message).toBe('it asked to wait 2s, longer than the 1s it may wait: busy');
    expect(givenUp(() => TRIES.decide(3, Failure.after('busy', 13 * HOUR))).kind).toBe('spent');
});

test.each([
    [900, 500, '900ms', '500ms'],
    [1400, 1200, '1400ms', '1200ms'],
    [1000, 0, '1000ms', '0ms'],
    [0.002, 0.001, '1ms', '0ms'],
    [2000, 1999, '2s', '1s'],
])('a wait of %d ms, longer than %d, is said in %s and %s', (after, longest, asked, most) => {
    const tries = new Tries(3, BACKOFF, longest);
    const given = givenUp(() => tries.decide(1, Failure.after('busy', after)));
    expect(given.message).toBe(
        `it asked to wait ${asked}, longer than the ${most} it may wait: busy`,
    );
});

test('a wait longer than a number counts exactly is given up, and said whole', () => {
    const endless = Failure.after('busy', 1e20);
    const given = givenUp(() => TRIES.decide(1, endless));
    expect([given.kind, given.message]).toEqual([
        'too_long',
        'it asked to wait 100000000000000000s, longer than the 43200s it may wait: busy',
    ]);
    // The longest wait is past 2^53 seconds too.
    const patient = givenUp(() => new Tries(3, BACKOFF, 1e19).decide(1, endless));
    expect([patient.kind, patient.message]).toEqual([
        'too_long',
        'it asked to wait 100000000000000000s, longer than the 10000000000000000s it may wait: busy',
    ]);
    expect(new Tries(3, BACKOFF, 1e20).decide(1, endless)).toBe(1e20);
});

test('no tries is one try, and once is one try of the same', () => {
    const none = new Tries(0, BACKOFF, HOUR);
    expect([none.attempts, none.most, TRIES.most]).toEqual([0, 1, 3]);
    const spent = givenUp(() => none.decide(1, Failure.again('down')));
    expect(spent.message).toBe('its last try, 1 of 1, failed: down');
    const once = TRIES.once();
    expect([once.attempts, once.backoff, once.longestNamed]).toEqual([1, BACKOFF, 12 * HOUR]);
});

test('the tries and the longest wait are counts and a wait', () => {
    const down = Failure.again('down');
    expect(() => TRIES.decide(-1, down)).toThrow(RangeError);
    expect(() => TRIES.decide(1.5, down)).toThrow(RangeError);
    expect(() => new Tries(2 ** 32, BACKOFF, HOUR)).toThrow(RangeError);
    for (const wait of [-1, Number.NaN, Number.POSITIVE_INFINITY]) {
        expect(() => new Tries(3, BACKOFF, wait)).toThrow(
            `the longest wait is a wait of milliseconds, not ${wait}`,
        );
    }
    expect(new Tries(2 ** 32 - 1, BACKOFF, HOUR).decide(1, down)).toBe(SECOND);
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
