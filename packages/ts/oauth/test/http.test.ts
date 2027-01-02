import { describe, expect, test } from 'vitest';

import { Failure } from '../src/index.ts';
import { bytesOf } from '../src/http.ts';

/** What `failure` says, as the JSON that leaves the program. */
const left = (failure: Failure): unknown => JSON.parse(JSON.stringify(failure.said));

describe('a failure', () => {
    test('says its reason and what it names', () => {
        expect(new Failure('refused').message).toBe('the service refused');
        expect(
            new Failure('refused', { status: 400, code: 'invalid_grant', number: 7 }).message,
        ).toBe('the service refused (400): invalid_grant (7)');
        expect(new Failure('refused', { number: 7 }).message).toBe('the service refused: 7');
        expect(
            new Failure('rate_limited', { status: 429, retryAfter: 1_500_000_000n }).message,
        ).toBe("the service's rate limit was reached (429), for 1s");
        const unsigned = new Failure('unsigned', { crypto: 'refused' });
        expect([unsigned.name, unsigned.kind, unsigned.crypto]).toEqual([
            'Failure',
            'unsigned',
            'refused',
        ]);
        expect(unsigned.message).toBe('the assertion could not be signed');
    });

    test('names the limit that held', () => {
        const long = 'the answer is longer than is read';
        expect(new Failure('too_large').message).toBe(long);
        expect(new Failure('too_large', { mostBytes: 1 }).message).toBe(`${long}, which is 1 byte`);
        const cut = new Failure('too_large', { mostBytes: 4096 });
        expect(cut.message).toBe(`${long}, which is 4096 bytes`);
        expect(left(cut)).toEqual({
            id: 'http.answer.limit',
            arguments: { fault: { id: 'oauth.reason.too_large', arguments: {} }, most: 4096 },
        });
    });

    test('says each part as a message that begins with the one before', () => {
        const what = (id: string, given: object = {}): object => ({ id, arguments: given });
        const refused = what('oauth.reason.refused');
        const coded = new Failure('refused', { status: 400, code: 'invalid_grant', number: 7 });
        expect(left(coded)).toEqual(
            what('oauth.part.code_and_number', {
                what: what('http.answer.status', { fault: refused, status: 400 }),
                code: null,
                number: 7,
            }),
        );
        expect(left(new Failure('refused', { code: 'invalid_grant' }))).toEqual(
            what('oauth.part.code', { what: refused, code: null }),
        );
        const waiting = new Failure('busy', { retryAfter: 1_500_000_000n });
        expect(left(waiting)).toEqual(
            what('oauth.part.wait', { what: what('oauth.reason.busy'), seconds: 1 }),
        );
        const url = new Failure('bad_url', { endpoint: 'jwks_uri', fault: 'plain' });
        expect(left(url)).toEqual(
            what('oauth.named.fault', {
                what: what('oauth.part.endpoint', {
                    what: what('oauth.reason.bad_url'),
                    endpoint: 'jwks_uri',
                }),
                fault: 'plain',
            }),
        );
        expect(url.message).toBe('a URL is not one a credential may be sent to, jwks_uri: plain');
    });
});

describe('a response', () => {
    const response = (headers: [string, string][], body: Uint8Array | string | null = null) => ({
        status: 429,
        headers,
        body,
    });

    test('is read as bytes, written as text or as bytes', () => {
        expect(bytesOf(response([], 'é'))).toEqual(new Uint8Array([0xc3, 0xa9]));
        const bytes = new Uint8Array([1]);
        expect(bytesOf(response([], bytes))).toBe(bytes);
        expect(bytesOf(response([]))).toBeNull();
    });
});
