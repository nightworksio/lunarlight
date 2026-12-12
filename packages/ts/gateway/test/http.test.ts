import { describe, expect, test } from 'vitest';

import { type HttpResponse, bodyText, retryAfter } from '../src/http.ts';

const response = (
    headers: readonly (readonly [string, string])[],
    body: HttpResponse['body'] = null,
): HttpResponse => ({ status: 429, headers, body });

describe('an answer', () => {
    test('is read as text where it is UTF-8', () => {
        expect(bodyText(response([], 'é'))).toBe('é');
        expect(bodyText(response([], new Uint8Array([0xc3, 0xa9])))).toBe('é');
        expect(bodyText(response([], new Uint8Array([0xff])))).toBeUndefined();
        expect(bodyText(response([]))).toBeUndefined();
    });

    test('asks to wait the seconds it names, in milliseconds', () => {
        expect(retryAfter(response([]))).toBeUndefined();
        expect(retryAfter(response([['RETRY-after', ' 120 ']]))).toBe(120_000);
        expect(retryAfter(response([['Retry-After', '1.5']]))).toBe(1500);
        expect(retryAfter(response([['Retry-After', ' 30 ']]))).toBe(30_000);
        expect(retryAfter(response([['Retry-After', '1.005']]))).toBe(1005);
        expect(retryAfter(response([['Retry-After', '1.0009999']]))).toBe(1000);
        expect(retryAfter(response([['Retry-After', '18446744073709551615']]))).toBe(
            18_446_744_073_709_551_615_000,
        );
        expect(retryAfter(response([['Retry-After', '18446744073709551616']]))).toBeUndefined();
        expect(retryAfter(response([['Retry-After', '1'.repeat(65)]]))).toBeUndefined();
        expect(retryAfter(response([['Retry-After', '-1']]))).toBeUndefined();
        expect(retryAfter(response([['Retry-After', '1e3']]))).toBeUndefined();
    });

    test('asks to wait until the date it names, from its own', () => {
        const date: [string, string] = ['Date', 'Sun, 06 Nov 1994 08:49:37 GMT'];
        const until = (when: string, ...more: [string, string][]) =>
            retryAfter(response([['Retry-After', when], ...more]));
        expect(until('Sun, 06 Nov 1994 08:51:37 GMT', date)).toBe(120_000);
        expect(until('Sun, 06 Nov 1994 08:49:37 GMT', date)).toBe(0);
        expect(until('Sun, 06 Nov 1994 08:48:37 GMT', date)).toBeUndefined();
        expect(until('Sun, 06 Nov 1994 08:51:37 GMT')).toBeUndefined();
        expect(until('soon', date)).toBeUndefined();
    });
});
