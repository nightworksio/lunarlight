import { describe, expect, test } from 'vitest';

import { Failure } from '../src/index.ts';
import { httpDate } from '../src/http-date.ts';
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
