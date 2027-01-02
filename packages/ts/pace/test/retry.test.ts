import { utf8 } from '@nightworksio/lunarlight-shared';
import { HttpError, type HttpResponse, type Unanswered } from '@nightworksio/lunarlight-http';
import { expect, test } from 'vitest';

import { type Answer, type Heard, Hint, Retry } from '../src/index.ts';
import { NOTES, answer } from './scripted.ts';

const SECOND = 1000;

/** An answer of `status` with `body`, and no headers. */
function withBody(status: number, body: string | Uint8Array | null): HttpResponse {
    return answer(status, [], body);
}

/** What went unanswered `as` says. */
function unanswered(as: Unanswered): HttpError {
    return new HttpError(as, NOTES, 'the test says so');
}

/** The wait `retry` answers for `answer`, which it answers alike whether it is handed the answer or what was heard of it. */
function alike(
    retry: Retry,
    sent: number,
    answered: Answer,
    hints: readonly Hint[] = [],
): number | undefined {
    const heard: Heard = answered instanceof HttpError ? answered.kind : answered;
    const wait = retry.again(sent, answered, hints);
    expect(retry.againHeard(sent, heard, hints)).toBe(wait);
    return wait;
}

test('a wait in seconds is read whole or with a fraction', () => {
    const hint = Hint.seconds(['retry_after']);
    const read = (body: string) => hint.read(withBody(429, body));
    expect(read('{"retry_after": 3}')).toBe(3_000_000_000n);
    expect(read('{"message": "slow down", "retry_after": 1.5, "global": false}')).toBe(
        1_500_000_000n,
    );
    expect(read('{"retry_after": 0}')).toBe(0n);
    expect(read('{"retry_after": 2e1}')).toBe(20_000_000_000n);
    expect(hint.path).toEqual(['retry_after']);
});

test('a wait is never shorter than its body asks', () => {
    expect(Hint.seconds(['retry_after']).read(withBody(429, '{"retry_after": 1e-10}'))).toBe(1n);
    expect(
        Hint.millis(['retry_after_ms']).read(withBody(429, '{"retry_after_ms": 1.0000001}')),
    ).toBe(1_000_001n);
    expect(Hint.seconds(['retry_after']).read(withBody(429, '{"retry_after": 0.1}'))).toBe(
        100_000_000n,
    );
});

test('a wait in milliseconds is read exactly', () => {
    const hint = Hint.millis(['retry_after_ms']);
    const read = (body: string) => hint.read(withBody(429, body));
    expect(read('{"errcode": "M_LIMIT_EXCEEDED", "retry_after_ms": 2500}')).toBe(2_500_000_000n);
    expect(read('{"retry_after_ms": 2.5}')).toBe(2_500_000n);
    expect(read('{"retry_after_ms": 18446744073709551615}')).toBe(
        18446744073709551615n * 1_000_000n,
    );
    expect(read('{"retry_after_ms": 2500.5}')).toBe(2_500_500_000n);
    expect(read('{"retry_after_ms": 1e3}')).toBe(1_000_000_000n);
});

test('a wait is found at its path of keys, the last of two members with one key', () => {
    const hint = Hint.seconds(['parameters', 'retry_after']);
    expect(hint.read(withBody(429, '{"ok": false, "parameters": {"retry_after": 7}}'))).toBe(
        7_000_000_000n,
    );
    expect(hint.read(withBody(429, '{"retry_after": 7}'))).toBeUndefined();
    expect(hint.read(withBody(429, '{"parameters": [{"retry_after": 7}]}'))).toBeUndefined();
    const twice = '{"retry_after": 1, "retry_after": 2}';
    expect(Hint.seconds(['retry_after']).read(withBody(429, twice))).toBe(2_000_000_000n);
    expect(Hint.seconds([]).read(withBody(429, '4'))).toBe(4_000_000_000n);
    // A key is no index: an array on the way of a wait is no member.
    expect(Hint.seconds(['']).read(withBody(429, '[3]'))).toBeUndefined();
    expect(Hint.seconds(['']).read(withBody(429, '{"": 3}'))).toBe(3_000_000_000n);
});

test('what is not a wait reads as none', () => {
    const hint = Hint.seconds(['retry_after']);
    for (const body of [
        '',
        'not json',
        '[1]',
        '{}',
        '{"retry_after": "3"}',
        '{"retry_after": null}',
        '{"retry_after": -1}',
        '{"retry_after": 1e400}',
        '{"retry_after": 1e300}',
        '{"other": 3}',
    ]) {
        expect(hint.read(withBody(429, body)), body).toBeUndefined();
    }
    expect(
        Hint.millis(['retry_after_ms']).read(withBody(429, '{"retry_after_ms": -5}')),
    ).toBeUndefined();
    expect(hint.read(withBody(429, Uint8Array.of(0x7b, 0xff, 0x7d)))).toBeUndefined();
    expect(hint.read(withBody(429, utf8('{"retry_after": 3}')))).toBe(3_000_000_000n);
    expect(hint.read(withBody(429, null))).toBeUndefined();
});

test('a body larger than is read names no wait', () => {
    const body = `{"retry_after": 3, "padding": "${'a'.repeat(1 << 20)}"}`;
    expect(Hint.seconds(['retry_after']).read(withBody(429, body))).toBeUndefined();
});

test('a refusal for the rate limit is read through a list of errors', () => {
    const hint = Hint.rateLimited(['errors', 'type'], 'RATE_LIMITED');
    const limits = (body: string | Uint8Array | null) => hint.limits(withBody(200, body));
    for (const body of [
        '{"errors": [{"type": "RATE_LIMITED", "message": "API rate limit exceeded"}]}',
        '{"data": null, "errors": [{"type": "NOT_FOUND"}, {"type": "RATE_LIMITED"}]}',
        '{"errors": {"type": "RATE_LIMITED"}}',
        '{"errors": [[{"type": "RATE_LIMITED"}]]}',
        '{"errors": [{"type": ["RATE_LIMITED"]}]}',
    ]) {
        expect(limits(body), body).toBe(true);
    }
    for (const body of [
        '{"errors": [{"type": "NOT_FOUND"}]}',
        '{"errors": [{"type": "rate_limited"}]}',
        '{"errors": [{"kind": "RATE_LIMITED"}]}',
        '{"errors": [{"type": {"name": "RATE_LIMITED"}}]}',
        '{"errors": "RATE_LIMITED"}',
        '{"data": {"viewer": {"login": "RATE_LIMITED"}}}',
        'RATE_LIMITED',
        '',
        null,
        Uint8Array.of(0xff, 0xfe),
    ]) {
        expect(limits(body), String(body)).toBe(false);
    }
});

test('a hint reads a wait or a refusal and never both', () => {
    const limited = Hint.rateLimited(['retry_after'], '3');
    const waiting = Hint.seconds(['retry_after']);
    expect(limited.read(withBody(429, '{"retry_after": 3}'))).toBeUndefined();
    expect(limited.limits(withBody(429, '{"retry_after": "3"}'))).toBe(true);
    expect(waiting.limits(withBody(429, '{"retry_after": "3"}'))).toBe(false);
    expect(waiting.read(withBody(429, '{"retry_after": 3}'))).toBe(3_000_000_000n);
    // A refusal is a string, and a number written as it is is none.
    expect(limited.limits(withBody(429, '{"retry_after": 3}'))).toBe(false);
});

test('a refusal at no path is the whole body', () => {
    const hint = Hint.rateLimited([], 'slow down');
    expect(hint.limits(withBody(200, '"slow down"'))).toBe(true);
    expect(hint.limits(withBody(200, '["fine", "slow down"]'))).toBe(true);
    expect(hint.limits(withBody(200, '{"slow down": true}'))).toBe(false);
    expect(hint.limits(withBody(200, '3'))).toBe(false);
});

test('the standard is two more tries a second apart and doubling, and never is none', () => {
    const { attempts, wait, longest, timedOut, reset } = Retry.STANDARD;
    expect([attempts, wait, longest, timedOut, reset]).toEqual([
        3,
        SECOND,
        60 * SECOND,
        false,
        true,
    ]);
    expect(Retry.NEVER.attempts).toBe(1);
    expect(Retry.NEVER.longest).toBe(60 * SECOND);
    const own = new Retry({ attempts: 4, wait: 5, longest: 9, timedOut: true, reset: false });
    expect([own.attempts, own.wait, own.longest, own.timedOut, own.reset]).toEqual([
        4,
        5,
        9,
        true,
        false,
    ]);
});

test('a retry is made of counts and whole waits', () => {
    expect(() => new Retry({ attempts: -1 })).toThrow('the attempts is a count, not -1');
    expect(() => new Retry({ attempts: 2 ** 32 })).toThrow(
        'the attempts are a count of no more than 4294967295, not 4294967296',
    );
    expect(new Retry({ attempts: 2 ** 32 - 1 }).attempts).toBe(2 ** 32 - 1);
    for (const wait of [-1, 0.5, 2 ** 53, Number.NaN]) {
        expect(() => new Retry({ wait })).toThrow(
            `the first wait is a whole number of milliseconds of a wait, not ${wait}`,
        );
        expect(() => new Retry({ longest: wait })).toThrow(
            `the longest wait is a whole number of milliseconds of a wait, not ${wait}`,
        );
    }
    expect(new Retry({ wait: 2 ** 53 - 1 }).wait).toBe(2 ** 53 - 1);
    expect([new Retry({ wait: 0, longest: 0 }).wait, new Retry({ longest: 0 }).longest]).toEqual([
        0, 0,
    ]);
    expect(() => Retry.STANDARD.again(-1, answer(503))).toThrow('the sendings is a count, not -1');
});

test('a failure that may pass is waited on doubling each time', () => {
    const retry = new Retry({ attempts: 4 });
    for (const answered of [
        answer(500),
        answer(502),
        answer(599),
        unanswered('unconnected'),
        unanswered('broken'),
    ]) {
        expect([0, 1, 2, 3].map((sent) => alike(retry, sent, answered))).toEqual([
            SECOND,
            2 * SECOND,
            4 * SECOND,
            undefined,
        ]);
    }
});

test('a request that timed out is backed off where the caller asks and not sent again where not', () => {
    const timedOut = unanswered('timed_out');
    const asked = new Retry({ attempts: 4, timedOut: true });
    expect([0, 1, 2, 3].map((sent) => alike(asked, sent, timedOut))).toEqual([
        SECOND,
        2 * SECOND,
        4 * SECOND,
        undefined,
    ]);
    // The wait is the sender's own, and so moved where it is jittered.
    expect(asked.decide(0, timedOut, [])).toEqual({
        kind: 'chosen',
        after: SECOND,
        longest: 60 * SECOND,
    });
    expect(alike(Retry.STANDARD, 0, timedOut)).toBeUndefined();
    // It says nothing of any other way to go unanswered.
    expect(alike(asked, 0, unanswered('refused'))).toBeUndefined();
    expect(alike(asked, 0, unanswered('unsendable'))).toBeUndefined();
    expect(alike(Retry.STANDARD, 0, unanswered('broken'))).toBe(
        alike(asked, 0, unanswered('broken')),
    );
});

test("a request timeout is sent again as a failure of the server's own is", () => {
    expect(alike(Retry.STANDARD, 0, answer(408))).toBe(SECOND);
    expect(alike(Retry.STANDARD, 1, answer(408))).toBe(2 * SECOND);
    expect(alike(Retry.STANDARD, 0, answer(408, [['Retry-After', '5']]))).toBe(5 * SECOND);
});

test('a success or a lasting failure is not sent again', () => {
    for (const answered of [
        answer(200),
        answer(304),
        answer(403),
        answer(403, [['X-RateLimit-Remaining', '1']]),
        answer(429),
        answer(429, [['x-ratelimit-remaining', '0']]),
        answer(404, [['Retry-After', '1']]),
        answer(499),
        answer(501),
        answer(501, [['Retry-After', '1']]),
        answer(600),
        unanswered('refused'),
        unanswered('timed_out'),
    ]) {
        expect(alike(Retry.STANDARD, 0, answered)).toBeUndefined();
    }
    expect(alike(Retry.NEVER, 0, answer(503))).toBeUndefined();
    expect(alike(new Retry({ attempts: 0 }), 0, answer(503))).toBeUndefined();
});

test('a wait an answer asks for is waited out up to the longest', () => {
    for (const limited of [403, 429]) {
        expect(alike(Retry.STANDARD, 0, answer(limited, [['Retry-After', '30']]))).toBe(
            30 * SECOND,
        );
    }
    const asked = (after: string) => answer(503, [['Retry-After', after]]);
    expect(alike(Retry.STANDARD, 0, asked('7'))).toBe(7 * SECOND);
    expect(alike(Retry.STANDARD, 1, asked('60'))).toBe(60 * SECOND);
    expect(alike(Retry.STANDARD, 0, asked('60.000000001'))).toBeUndefined();
    expect(alike(Retry.STANDARD, 0, asked('61'))).toBeUndefined();
    expect(alike(Retry.STANDARD, 0, asked('0'))).toBe(0);
    expect(alike(Retry.STANDARD, 0, asked('1.5'))).toBe(1500);
    // A wait it names is taken as it is named, and not doubled.
    expect(alike(new Retry({ attempts: 4 }), 2, asked('3'))).toBe(3 * SECOND);
});

test('a rate limit that resets is waited for where the answer refuses for it', () => {
    const reset = ['X-RateLimit-Reset-After', '12'] as const;
    expect(alike(Retry.STANDARD, 0, answer(429, [reset]))).toBe(12 * SECOND);
    expect(alike(Retry.STANDARD, 0, answer(403, [['X-RateLimit-Remaining', '0'], reset]))).toBe(
        12 * SECOND,
    );
    // A 403 with requests left refuses the credential.
    expect(
        alike(Retry.STANDARD, 0, answer(403, [['X-RateLimit-Remaining', '3'], reset])),
    ).toBeUndefined();
    expect(alike(Retry.STANDARD, 0, answer(403, [reset]))).toBeUndefined();
    // A reset is no request to wait on a server's own failure.
    expect(alike(Retry.STANDARD, 0, answer(503, [reset]))).toBe(SECOND);
    // A Retry-After goes before the reset.
    expect(alike(Retry.STANDARD, 0, answer(429, [reset, ['Retry-After', '5']]))).toBe(5 * SECOND);
    expect(
        alike(Retry.STANDARD, 0, answer(429, [['X-RateLimit-Reset-After', '61']])),
    ).toBeUndefined();
});

test('where the reset is not read only Retry-After and the hints name a wait', () => {
    const alone = new Retry({ reset: false });
    const reset = ['X-RateLimit-Reset-After', '12'] as const;
    for (const field of [reset, ['RateLimit-Reset', '12'], ['X-RateLimit-Reset', '12']] as const) {
        const limited = answer(429, [field, ['Date', 'Thu, 01 Jan 1970 00:00:00 GMT']]);
        expect(alike(Retry.STANDARD, 0, limited)).toBe(12 * SECOND);
        expect(alike(alone, 0, limited)).toBeUndefined();
    }
    expect(alike(alone, 0, answer(403, [['X-RateLimit-Remaining', '0'], reset]))).toBeUndefined();
    expect(alike(alone, 0, answer(429, [reset, ['Retry-After', '5']]))).toBe(5 * SECOND);
    expect(alike(alone, 0, answer(403, [['Retry-After', '5']]))).toBe(5 * SECOND);
    const hinted = answer(429, [reset], '{"retry_after": 2}');
    expect(alike(alone, 0, hinted, [Hint.seconds(['retry_after'])])).toBe(2 * SECOND);
    // A refusal in the body that names no other wait is backed off, its reset passed over.
    const limited = [Hint.rateLimited(['errors', 'type'], 'RATE_LIMITED')];
    const refused = answer(200, [reset], '{"errors": [{"type": "RATE_LIMITED"}]}');
    expect(alike(Retry.STANDARD, 0, refused, limited)).toBe(12 * SECOND);
    expect(alike(alone, 0, refused, limited)).toBe(SECOND);
    expect(alike(alone, 1, refused, limited)).toBe(2 * SECOND);
    expect(alike(alone, 0, answer(503, [reset]))).toBe(SECOND);
});

test('a wait its body names goes before the fields, and the first hint that reads one is taken', () => {
    const hints = [Hint.millis(['retry_after_ms']), Hint.seconds(['retry_after'])];
    const again = (answered: Answer) => alike(Retry.STANDARD, 0, answered, hints);
    expect(again(withBody(429, '{"retry_after": 2}'))).toBe(2 * SECOND);
    expect(again(withBody(429, '{"retry_after": 2, "retry_after_ms": 500}'))).toBe(500);
    expect(again(answer(429, [['Retry-After', '9']], '{"retry_after": 2}'))).toBe(2 * SECOND);
    // A 403 that names a wait in its body refuses for the rate limit.
    expect(again(withBody(403, '{"retry_after": 3}'))).toBe(3 * SECOND);
    expect(again(withBody(503, '{"retry_after": 4}'))).toBe(4 * SECOND);
    expect(again(withBody(429, '{"retry_after": 61}'))).toBeUndefined();
    expect(again(withBody(403, '{"message": "no"}'))).toBeUndefined();
    // Without the hints, the body is not read.
    expect(alike(Retry.STANDARD, 0, withBody(429, '{"retry_after": 2}'))).toBeUndefined();
});

test('a doubled wait is never longer than the longest', () => {
    const retry = new Retry({ attempts: 9, wait: 4 * SECOND, longest: 10 * SECOND });
    const failed = answer(500);
    expect([0, 1, 2, 7].map((sent) => alike(retry, sent, failed))).toEqual([
        4 * SECOND,
        8 * SECOND,
        10 * SECOND,
        10 * SECOND,
    ]);
    // A first wait longer than the longest is held to it.
    expect(alike(new Retry({ wait: 9 * SECOND, longest: 2 * SECOND }), 0, failed)).toBe(2 * SECOND);
    const huge = new Retry({ attempts: 2 ** 32 - 1, wait: 2 ** 53 - 1, longest: 2 ** 53 - 1 });
    expect(alike(huge, 0, failed)).toBe(2 ** 53 - 1);
    expect(alike(huge, 2 ** 32 - 3, failed)).toBe(2 ** 53 - 1);
});

test('an answer a hint reads as refused for the rate limit waits for its reset whatever its status', () => {
    const limited = Hint.rateLimited(['errors', 'type'], 'RATE_LIMITED');
    const body = '{"errors": [{"type": "RATE_LIMITED", "message": "API rate limit exceeded"}]}';
    const refused = (headers: readonly (readonly [string, string])[]) => answer(200, headers, body);
    const reset = ['X-RateLimit-Reset-After', '12'] as const;
    const hints = [limited];
    const noneLeft = refused([['X-RateLimit-Remaining', '0'], reset]);
    expect(alike(Retry.STANDARD, 0, noneLeft, hints)).toBe(12 * SECOND);
    // Without the hint, a 200 is a success.
    expect(alike(Retry.STANDARD, 0, noneLeft)).toBeUndefined();
    // Naming no wait, it is backed off as a server's own failure is, held to the longest wait.
    expect(alike(Retry.STANDARD, 0, refused([]), hints)).toBe(SECOND);
    expect(Retry.STANDARD.decide(1, refused([]), hints)).toEqual({
        kind: 'chosen',
        after: 2 * SECOND,
        longest: 60 * SECOND,
    });
    expect(alike(new Retry({ attempts: 10, longest: 3 * SECOND }), 4, refused([]), hints)).toBe(
        3 * SECOND,
    );
    // A 429 naming no wait is still not asked again.
    expect(alike(Retry.STANDARD, 0, withBody(429, '{"data": {}}'), hints)).toBeUndefined();
    expect(alike(Retry.STANDARD, 0, refused([reset, ['Retry-After', '5']]), hints)).toBe(
        5 * SECOND,
    );
    const withWait = '{"errors": [{"type": "RATE_LIMITED"}], "retry_after": 2}';
    expect(
        alike(Retry.STANDARD, 0, answer(200, [reset], withWait), [
            Hint.seconds(['retry_after']),
            limited,
        ]),
    ).toBe(2 * SECOND);
    expect(
        alike(Retry.STANDARD, 0, refused([['X-RateLimit-Reset-After', '61']]), hints),
    ).toBeUndefined();
    expect(alike(Retry.STANDARD, 2, refused([reset]), hints)).toBeUndefined();
    expect(alike(Retry.STANDARD, 0, withBody(503, body), hints)).toBe(SECOND);
    expect(alike(Retry.STANDARD, 0, answer(200, [reset], '{"data": {}}'), hints)).toBeUndefined();
    expect(alike(Retry.STANDARD, 0, withBody(503, '{"data": {}}'), hints)).toBe(SECOND);
});

test('what was heard is decided over as the answer is', () => {
    const limited = (body: string | null): Heard =>
        answer(
            429,
            [
                ['Retry-After', '3'],
                ['Set-Cookie', 'session=hunter2'],
            ],
            body,
        );
    expect(Retry.STANDARD.againHeard(0, limited(null))).toBe(3 * SECOND);
    const hints = [Hint.seconds(['wait'])];
    expect(Retry.STANDARD.againHeard(0, limited('{"wait": 5}'), hints)).toBe(5 * SECOND);
    expect(Retry.STANDARD.againHeard(0, limited(null), hints)).toBe(3 * SECOND);
    expect(Retry.STANDARD.againHeard(0, 'broken')).toBe(SECOND);
    expect(Retry.STANDARD.againHeard(2, 'broken')).toBeUndefined();
    expect(Retry.STANDARD.againHeard(0, 'timed_out')).toBeUndefined();
    // Without hints, as without a body, the status and the headers decide.
    expect(Retry.STANDARD.again(0, answer(503))).toBe(SECOND);
    expect(Retry.STANDARD.again(0, answer(429, [['Retry-After', '2']], '{"retry_after": 9}'))).toBe(
        2 * SECOND,
    );
});

test('a wait the answer named is told from one the sender chose', () => {
    expect(Retry.STANDARD.decide(0, answer(503, [['Retry-After', '5']]), [])).toEqual({
        kind: 'named',
        after: 5 * SECOND,
    });
    expect(Retry.STANDARD.decide(0, answer(503), [])).toEqual({
        kind: 'chosen',
        after: SECOND,
        longest: 60 * SECOND,
    });
});

test('an answer too long to read is sent again as any other of its status', () => {
    expect(alike(Retry.STANDARD, 0, withBody(503, null))).toBe(SECOND);
    expect(alike(Retry.STANDARD, 0, withBody(200, null))).toBeUndefined();
});
