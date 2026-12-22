// The cases of the Rust crate's own tests of a refusal, answered the same.
import { expect, test } from 'vitest';

import { type Headers, passes, type Refusal, refusalOf } from '../src/index.ts';

function refusal(status: number, headers: Headers = []): Refusal | undefined {
    return refusalOf({ status, headers, body: '' });
}

test('a success is no refusal', () => {
    for (const status of [200, 201, 204, 299]) {
        expect(refusal(status), String(status)).toBeUndefined();
    }
});

test('each status is the refusal it names', () => {
    const cases: [number, Refusal][] = [
        [401, 'unauthorized'],
        [403, 'unauthorized'],
        [402, 'quota'],
        [429, 'rate_limited'],
        [503, 'overloaded'],
        [413, 'too_large'],
        [404, 'gone'],
        [410, 'gone'],
        [408, 'server_error'],
        [500, 'server_error'],
        [502, 'server_error'],
        [504, 'server_error'],
        [599, 'server_error'],
        [501, 'rejected'],
        [400, 'rejected'],
        [409, 'rejected'],
        [422, 'rejected'],
        [499, 'rejected'],
        [100, 'rejected'],
        [302, 'rejected'],
        [304, 'rejected'],
    ];
    for (const [status, kind] of cases) {
        expect(refusal(status), String(status)).toBe(kind);
    }
});

test('a 403 that asks for a wait or has none left is a rate limit', () => {
    const waits: Headers = [['Retry-After', '30']];
    expect(refusal(403, waits)).toBe('rate_limited');
    expect(refusal(403, [['X-RateLimit-Remaining', '0']])).toBe('rate_limited');
    expect(refusal(403, [['X-RateLimit-Remaining', '1']])).toBe('unauthorized');
    // A wait on another status leaves it what its status says.
    expect(refusal(401, waits)).toBe('unauthorized');
    expect(refusal(503, waits)).toBe('overloaded');
});

test('a wait may cure a limit, an overload and a failure alone', () => {
    const passing: Refusal[] = ['rate_limited', 'overloaded', 'server_error'];
    const staying: Refusal[] = ['unauthorized', 'quota', 'too_large', 'gone', 'rejected'];
    expect(passing.every((kind) => passes(kind))).toBe(true);
    expect(staying.some((kind) => passes(kind))).toBe(false);
});
