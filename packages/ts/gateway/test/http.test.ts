import { describe, expect, test } from 'vitest';

import { httpDate } from '../src/http-date.ts';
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
        expect(retryAfter(response([['Retry-After', '18446744073709551615']]))).toBeUndefined();
        expect(retryAfter(response([['Retry-After', '18446744073709550000']]))).toBe(
            18_446_744_073_709_550_000_000,
        );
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

describe('an HTTP date', () => {
    const at = (text: string) => httpDate(text);
    const base = 784_111_777;

    test('is read in the form a sender writes, and in what RFC 5322 also allows', () => {
        expect(at('Sun, 06 Nov 1994 08:49:37 GMT')).toBe(base);
        expect(at(' \tSun,06 Nov 1994 08:49:37 GMT\t ')).toBe(base);
        expect(at('Mon, 06 Nov 1994 08:49:37 GMT')).toBe(base);
        expect(at('6 Nov 1994 08:49:37 GMT')).toBe(base);
        expect(at('06 NOV 1994 08 : 49 : 37 gmt')).toBe(base);
        expect(at('06 Nov 1994 08:49 GMT')).toBe(base - 37);
        expect(at('06 Nov 1994 09:49:37 +0100')).toBe(base);
        expect(at('06 Nov 1994 07:49:37 -0100')).toBe(base);
        expect(at('06 Nov 1994 03:49:37 EST')).toBe(base);
        expect(at('06 Nov 1994 08:49:37 Z')).toBe(base);
        expect(at('06 Nov 1994 08:49:37 A')).toBe(base);
        expect(at('06 Nov 1994 08:49:37 CEST')).toBe(base);
        expect(at('06 Nov 94 08:49:37 GMT')).toBe(base);
        expect(at('06 Nov 2049 08:49:37 GMT')).toBe(at('06 Nov 49 08:49:37 GMT'));
        expect(at('06 Nov 2000 08:49:37 GMT')).toBe(at('06 Nov 100 08:49:37 GMT'));
        expect(at('06 Nov 1994 08:49:60 GMT')).toBe(base + 22);
        expect(at('06 Nov 1994 08:49:37 GMT (the comment (nested \\) one))  ')).toBe(base);
        expect(at('01 Jan 1970 00:00:00 GMT')).toBe(0);
        expect(at('30 Dec 9999 21:59:59 GMT')).toBe(253_402_207_199);
        expect(at('30 Dec 9999 22:00:00 GMT')).toBeUndefined();
        expect(at('29 Feb 2000 00:00:00 GMT')).toBe(951_782_400);
        expect(at('01 Jan 0000 00:00:00 GMT')).toBe(-62_167_219_200);
    });

    test('is refused where it is not one', () => {
        for (const text of [
            `Sun, 06 Nov 1994 08:49:37 GMT${' '.repeat(40)}(x)`,
            'Sunday, 06 Nov 1994 08:49:37 GMT',
            'Sun, 06 Nov 1994, 08:49:37 GMT',
            'Sun 06 Nov 1994 08:49:37 GMT',
            '06 Nov 1994 08:49:37 GMT x',
            '06 Nov 1994 08:49:37 GMT (open',
            '06 Nov 1994 08:49:37 GMT (one) (two)',
            '06 Nov 1994 08:49:37 GMT (one) x',
            '06 Nox 1994 08:49:37 GMT',
            '31 Nov 1994 08:49:37 GMT',
            '00 Nov 1994 08:49:37 GMT',
            '29 Feb 1900 08:49:37 GMT',
            '29 Feb 1993 08:49:37 GMT',
            '06 Nov 1994 24:49:37 GMT',
            '06 Nov 1994 08:60:37 GMT',
            '06 Nov 1994 08:49:61 GMT',
            '06 Nov 1994 08:49:37 +2600',
            '06 Nov 1994 08:49:37 +0060',
            '06 Nov 1994 08:49:37 J',
            '06 Nov 1994 08:49:37 GM',
            '06 Nov 1994 08:49:37 +01',
            '30 Dec 9999 21:59:59 -0100',
        ]) {
            expect([text, at(text)]).toEqual([text, undefined]);
        }
        expect(at('06 Nov 1994 08:49:37 +2559')).toBe(base - 25 * 3600 - 59 * 60);
        expect(at('29 Feb 2004 00:00:00 GMT')).toBe(1_078_012_800);
    });
});
