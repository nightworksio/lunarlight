import { describe, expect, test } from 'vitest';

import { Failure } from '../src/index.ts';
import { bytesOf, header, retryAfter } from '../src/http.ts';

describe('a failure', () => {
    test('says its reason and what it names', () => {
        expect(new Failure('refused').message).toBe('the service refused');
        expect(
            new Failure('refused', { status: 400, code: 'invalid_grant', number: 7 }).message,
        ).toBe('the service refused: invalid_grant (7), status 400');
        expect(new Failure('refused', { number: 7 }).message).toBe('the service refused: 7');
        expect(new Failure('busy', { status: 429, retryAfter: 1.5 }).message).toBe(
            'the service asked to be asked again later, status 429, for 1s',
        );
        const unsigned = new Failure('unsigned', { crypto: 'refused' });
        expect([unsigned.name, unsigned.kind, unsigned.crypto]).toEqual([
            'Failure',
            'unsigned',
            'refused',
        ]);
    });
});

describe('a response', () => {
    const response = (headers: [string, string][], body: Uint8Array | string | null = null) => ({
        status: 429,
        headers,
        body,
    });

    test('names a header in any case, the first that is sent', () => {
        expect(
            header(
                response([
                    ['Retry-After', '1'],
                    ['retry-after', '2'],
                ]),
                'RETRY-after',
            ),
        ).toBe('1');
        expect(header(response([]), 'date')).toBeUndefined();
    });

    test('is read as bytes, written as text or as bytes', () => {
        expect(bytesOf(response([], 'é'))).toEqual(new Uint8Array([0xc3, 0xa9]));
        const bytes = new Uint8Array([1]);
        expect(bytesOf(response([], bytes))).toBe(bytes);
        expect(bytesOf(response([]))).toBeNull();
    });

    test('asks to wait the seconds it names', () => {
        expect(retryAfter(response([]))).toBeUndefined();
        expect(retryAfter(response([['Retry-After', ' 120 ']]))).toBe(120);
        expect(retryAfter(response([['Retry-After', '1.5']]))).toBe(1.5);
        expect(retryAfter(response([['Retry-After', '18446744073709551615']]))).toBeUndefined();
        expect(retryAfter(response([['Retry-After', '18446744073709550000']]))).toBe(
            18_446_744_073_709_550_000,
        );
        expect(retryAfter(response([['Retry-After', '1'.repeat(65)]]))).toBeUndefined();
        expect(retryAfter(response([['Retry-After', '-1']]))).toBeUndefined();
        expect(retryAfter(response([['Retry-After', '1e3']]))).toBeUndefined();
    });

    test('asks to wait until the date it names, from its own', () => {
        const date: [string, string] = ['Date', 'Sun, 06 Nov 1994 08:49:37 GMT'];
        expect(retryAfter(response([['Retry-After', 'Sun, 06 Nov 1994 08:51:37 GMT'], date]))).toBe(
            120,
        );
        expect(retryAfter(response([['Retry-After', 'Sun, 06 Nov 1994 08:49:37 GMT'], date]))).toBe(
            0,
        );
        expect(
            retryAfter(response([['Retry-After', 'Sun, 06 Nov 1994 08:48:37 GMT'], date])),
        ).toBeUndefined();
        expect(
            retryAfter(response([['Retry-After', 'Sun, 06 Nov 1994 08:51:37 GMT']])),
        ).toBeUndefined();
        expect(retryAfter(response([['Retry-After', 'soon'], date]))).toBeUndefined();
    });
});
