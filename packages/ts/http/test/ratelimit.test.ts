// The cases of the Rust crate's own tests of a rate limit, answered the same.
import { expect, test } from 'vitest';

import { type Headers, rateLimitRemainingOf, rateLimitWait, rateLimited } from '../src/index.ts';

/** When the responses here were sent: 2026-11-08T22:00:00Z. */
const SENT = ['Date', 'Sun, 08 Nov 2026 22:00:00 GMT'] as const;

function limited(status: number, headers: Headers): boolean {
    return rateLimited({ status, headers, body: '' });
}

/** The wait `headers` ask for, in seconds, which the Rust crate's tests write its answers in. */
function wait(headers: Headers): number | undefined {
    const nanos = rateLimitWait({ status: 429, headers, body: '' });
    return nanos === undefined ? undefined : Number(nanos) / 1e9;
}

test('a wait is held to the nanosecond, where a number of seconds would come out short', () => {
    const exactly = (headers: Headers): bigint | undefined =>
        rateLimitWait({ status: 429, headers, body: '' });
    expect(exactly([['RateLimit-Reset', '999999999.005']])).toBe(999_999_999_005_000_000n);
    expect(exactly([['Retry-After', '8389202.894']])).toBe(8_389_202_894_000_000n);
    expect(exactly([['X-RateLimit-Reset-After', '0.000000001']])).toBe(1n);
    expect(exactly([SENT, ['RateLimit-Reset', '1794175500.000000001']])).toBe(300_000_000_001n);
    // The last moment there is is still a moment.
    expect(exactly([SENT, ['RateLimit-Reset', '253402207200.999999999']])).toBe(
        251_608_032_000_999_999_999n,
    );
});

test('a rate limit is told from a refused credential', () => {
    expect(limited(429, [])).toBe(true);
    expect(limited(403, [['Retry-After', '60']])).toBe(true);
    expect(limited(403, [['X-RateLimit-Remaining', '0']])).toBe(true);
    expect(
        limited(403, [
            ['RateLimit-Remaining', '0'],
            ['RateLimit-Reset', '9'],
        ]),
    ).toBe(true);
    expect(limited(403, [])).toBe(false);
    expect(limited(403, [['X-RateLimit-Remaining', '4']])).toBe(false);
    expect(limited(403, [['Retry-After', 'soon']])).toBe(false);
    expect(limited(401, [['Retry-After', '60']])).toBe(false);
    expect(limited(503, [['Retry-After', '60']])).toBe(false);
    expect(limited(200, [['X-RateLimit-Remaining', '0']])).toBe(false);
});

test('the requests left are the first count its fields name', () => {
    const left = (first: string, second: string, then = '0'): boolean =>
        limited(403, [
            [first, second],
            ['X-RateLimit-Remaining', then],
        ]);
    expect(left('X-RateLimit-Remaining', '7')).toBe(false);
    expect(
        limited(403, [
            ['X-RateLimit-Remaining', '7'],
            ['RateLimit-Remaining', '0'],
        ]),
    ).toBe(true);
    expect(
        limited(403, [
            ['X-RateLimit-Remaining', '0'],
            ['RateLimit-Remaining', '6'],
        ]),
    ).toBe(false);
    expect(left('RateLimit-Remaining', 'none')).toBe(true);
    expect(limited(403, [['ratelimit-remaining', ' 000\t']])).toBe(true);
    expect(left('RateLimit-Remaining', '18446744073709551615')).toBe(false);
    expect(left('RateLimit-Remaining', '00018446744073709551615')).toBe(false);
    expect(left('RateLimit-Remaining', '9999999999999999999')).toBe(false);
    expect(left('RateLimit-Remaining', '18446744073709551616')).toBe(true);
    expect(left('RateLimit-Remaining', '99999999999999999999')).toBe(true);
    expect(left('RateLimit-Remaining', '184467440737095516150')).toBe(true);
    for (const unread of ['', ' ', '+0', '-0', '0.0', 'ten']) {
        expect(limited(403, [['X-RateLimit-Remaining', unread]]), unread).toBe(false);
    }
});

test('the requests left are counted on any answer, the first field that is a count', () => {
    const left = (headers: Headers): bigint | undefined =>
        rateLimitRemainingOf({ status: 200, headers, body: '' });
    expect(left([['X-RateLimit-Remaining', '4999']])).toBe(4999n);
    expect(left([['RateLimit-Remaining', ' 0\t']])).toBe(0n);
    expect(
        left([
            ['X-RateLimit-Remaining', '7'],
            ['RateLimit-Remaining', '3'],
        ]),
    ).toBe(3n);
    expect(
        left([
            ['RateLimit-Remaining', 'none'],
            ['X-RateLimit-Remaining', '2'],
        ]),
    ).toBe(2n);
    expect(left([['RateLimit-Remaining', '18446744073709551615']])).toBe(
        18_446_744_073_709_551_615n,
    );
    expect(left([['RateLimit-Remaining', '18446744073709551616']])).toBeUndefined();
    expect(left([['X-RateLimit-Remaining', '-1']])).toBeUndefined();
    expect(left([])).toBeUndefined();
});

test('a rate limit is waited for as Retry-After or else the reset says', () => {
    expect(
        wait([
            ['Retry-After', '60'],
            ['X-RateLimit-Reset-After', '900'],
        ]),
    ).toBe(60);
    expect(
        wait([
            ['Retry-After', 'soon'],
            ['X-RateLimit-Reset-After', '900'],
        ]),
    ).toBe(900);
    expect(wait([SENT, ['x-ratelimit-reset', '1794178800']])).toBe(3600);
    expect(wait([['X-RateLimit-Remaining', '0']])).toBeUndefined();
    expect(wait([])).toBeUndefined();
});

test('a rate limit resets after the seconds its fields name', () => {
    expect(wait([['RateLimit-Reset', '30']])).toBe(30);
    expect(wait([['X-RateLimit-Reset-After', ' 1.5']])).toBe(1.5);
    expect(wait([['x-ratelimit-reset', '432']])).toBe(432);
    expect(wait([['x-ratelimit-reset', '0.000']])).toBe(0);
    expect(wait([['x-ratelimit-reset', '999999999.5']])).toBe(999_999_999.5);
    const longest = `${'0'.repeat(63)}1`;
    expect(wait([['RateLimit-Reset', ` ${longest}\t`]])).toBe(1);
    expect(wait([['X-RateLimit-Reset-After', longest]])).toBe(1);
    expect(wait([['RateLimit-Reset', `0${longest}`]])).toBeUndefined();
    expect(wait([['X-RateLimit-Reset-After', `0${longest}`]])).toBeUndefined();
    expect(wait([['X-RateLimit-Reset-After', `1${'0'.repeat(40)}`]])).toBeUndefined();
    for (const unread of [
        '',
        ' ',
        '-1',
        '+1',
        '1e3',
        'inf',
        'NaN',
        '.5',
        '5.',
        '1.2.3',
        '1 2',
        '1,5',
        'soon',
        '١٢',
    ]) {
        expect(wait([['X-RateLimit-Reset-After', unread]]), unread).toBeUndefined();
    }
});

test("a rate limit resets at the moment its field names by the response's date", () => {
    const reset = (value: string): number | undefined => wait([SENT, ['X-RateLimit-Reset', value]]);
    expect(reset('1794175500')).toBe(300);
    expect(reset('1794175500.5')).toBe(300.5);
    expect(wait([SENT, ['RateLimit-Reset', '1794175500']])).toBe(300);
    expect(reset('Sun, 08 Nov 2026 22:05:00 GMT')).toBe(300);
    expect(reset('1794175200')).toBe(0);
    expect(reset('1794175199')).toBeUndefined();
    expect(reset('1000000000')).toBeUndefined();
    expect(wait([['X-RateLimit-Reset', '1794175500']])).toBeUndefined();
    expect(reset('soon')).toBeUndefined();
    // Past the year 9999, and past what a signed duration holds.
    expect(reset('300000000000')).toBeUndefined();
    expect(reset('99999999999999999999')).toBeUndefined();
    expect(reset('253402207200.9999999999')).toBeUndefined();
    expect(reset('253402207200')).toBe(253_402_207_200 - 1_794_175_200);
});

test('the first reset that can be read is the one taken', () => {
    const all: Headers = [
        ['X-RateLimit-Reset', '3'],
        ['X-RateLimit-Reset-After', '2'],
        ['RateLimit-Reset', '1'],
    ];
    expect(wait(all)).toBe(1);
    expect(wait(all.slice(0, 2))).toBe(2);
    const unread: Headers = [
        ['RateLimit-Reset', 'soon'],
        ['X-RateLimit-Reset-After', 'later'],
        ['X-RateLimit-Reset', '3'],
    ];
    expect(wait(unread)).toBe(3);
    expect(wait(unread.slice(0, 2))).toBeUndefined();
});

test('a reset is a timestamp as RFC 3339 and ISO 8601 write it', () => {
    const reset = (value: string): number | undefined => wait([SENT, ['RateLimit-Reset', value]]);
    for (const text of [
        '2026-11-08T22:05:00.000Z',
        ' 2026-11-08T23:05:00+01:00 ',
        '2026-11-08t22:05:00z',
        '2026-11-08 22:05Z',
        '20261108T2205Z',
        '20261108T220500Z',
        '2026-11-08T17:05:00-05',
        '2026-11-08T17:05:00-0500',
        '2026-11-08T23:05:00+01:00:00',
        '2026-11-08T23:05:00+010000',
        '+002026-11-08T22:05:00Z',
        '2026-11-09T00:05:00+02:00',
        '2026-11-09T23:05:00+25:00',
        '2026-11-08T23:04:00+00:59',
        '2026-11-08T22:05:59+00:00:59',
        '2026-11-10T00:04:59+25:59:59',
        '2026-11-08T22:05:00+00:00:00.4',
    ]) {
        expect(reset(text), text).toBe(300);
    }
    expect(reset('2026-11-08T22Z')).toBe(0);
    expect(reset('2026-11-08T22:04:60Z')).toBe(299);
    expect(reset('20261108T220500,5Z')).toBe(300.5);
    expect(reset('2026-11-08T22:05:00.123456789Z')).toBeCloseTo(300.123_456_789, 9);
    expect(reset('2026-11-08T22:05:00+00:00:00.5')).toBe(299);
    expect(reset('2026-11-08T22:59:00Z')).toBe(3540);
    expect(reset('2026-12-01T00:00:00Z')).toBe(1_908_000);
    expect(reset('2026-12-31T00:00:00Z')).toBe(4_500_000);
    expect(reset('2027-01-01T00:00:00Z')).toBe(4_586_400);
    expect(reset('2028-02-29T00:00:00Z')).toBeDefined();
    expect(
        wait([
            ['Date', 'Sat, 08 Nov 2025 22:00:00 GMT'],
            ['RateLimit-Reset', '2026-11-08T22:05:00Z'],
        ]),
    ).toBe(86_400 * 365 + 300);
    for (const text of [
        '2026-11-08T22:05:00',
        '2026-11-08',
        '2026-11-08T',
        '2026-11-08T24:00:00Z',
        '2026-02-29T22:05:00Z',
        '2026-13-01T22:05:00Z',
        '2026-00-01T22:05:00Z',
        '2026-11-00T22:05:00Z',
        '2026-11-31T22:05:00Z',
        '2026-11-08T22:60Z',
        '2026-11-08T22:05:61Z',
        '2026-1108T22:05Z',
        '202611-08T22:05Z',
        '2026-11-08T22:0500Z',
        '2026-11-08T2205:00Z',
        '2026-11-08T22:05:00.Z',
        '2026-11-08T22:05:00.1234567890Z',
        '2026-11-08T22:05:00+26:00',
        '2026-11-08T22:05:00+25:60',
        '2026-11-08T22:05:00+25:59:60',
        '2026-11-08T22:05:00+25:59:59.5',
        '2026-11-08T22:05:00+01:0000',
        '2026-11-08T22:05:00+01.5',
        '-000000-11-08T22:05:00Z',
        '+010000-11-08T22:05:00Z',
        '9999-12-31T23:59:59Z',
        '2026-11-08T22:05:00Q',
    ]) {
        expect(reset(text), text).toBeUndefined();
    }
});

test("a reset's annotations are read as RFC 9557 writes them", () => {
    const reset = (value: string): number | undefined => wait([SENT, ['RateLimit-Reset', value]]);
    for (const text of [
        '2026-11-08T22:05:00Z[UTC]',
        '2026-11-08T23:05:00+01:00[Europe/Amsterdam]',
        '2026-11-08T22:05:00Z[u-ca=iso8601]',
        '2026-11-08T22:05:00Z[!UTC][u-ca=iso8601][_x-1=a-B-3]',
        '2026-11-08T22:05:00Z[America/Argentina/ComodRivadavia]',
        '2026-11-08T22:05:00Z[_.+-9]',
        '2026-11-08T22:05:00Z[Z]',
        '2026-11-08T22:05:00Z[foo]',
        '2026-11-08T22:05:00Z[+01:00]',
        '2026-11-08T22:05:00Z[!-0530]',
        '2026-11-08T22:05:00Z[+25:59]',
        '2026-11-08T22:05:00Z[+05]',
        '2026-11-08T22:05:00Z[u-ca=iso8601][foo=bar]',
        `2026-11-08T22:05:00Z[Etc/${'A'.repeat(38)}]`,
    ]) {
        expect(reset(text), text).toBe(300);
    }
    for (const text of [
        `2026-11-08T22:05:00Z[Etc/${'A'.repeat(39)}]`,
        '2026-11-08T22:05:00Z[!u-ca=iso8601]',
        '2026-11-08T22:05:00Z[UTC][!u-ca=iso8601]',
        '2026-11-08T22:05:00Z[UTC][Europe/Amsterdam]',
        '2026-11-08T22:05:00Z[U-CA=iso8601]',
        '2026-11-08T22:05:00Z[u-ca=]',
        '2026-11-08T22:05:00Z[u-ca=iso-]',
        '2026-11-08T22:05:00Z[u-ca=iso_8601]',
        '2026-11-08T22:05:00Z[UTC][foo]',
        '2026-11-08T22:05:00Z[a/b=c]',
        '2026-11-08T22:05:00Z[UTC',
        '2026-11-08T22:05:00Z[]',
        '2026-11-08T22:05:00Z[!]',
        '2026-11-08T22:05:00Z[1UTC]',
        '2026-11-08T22:05:00Z[Europe/]',
        '2026-11-08T22:05:00Z[Europe//Amsterdam]',
        '2026-11-08T22:05:00Z[+01:00:00]',
        '2026-11-08T22:05:00Z[+0100:00]',
        '2026-11-08T22:05:00Z[+010000]',
        '2026-11-08T22:05:00Z[+26:00]',
        '2026-11-08T22:05:00Z[+01:60]',
        '2026-11-08T22:05:00Z[+01:]',
        '2026-11-08T22:05:00Z[+1]',
        '2026-11-08T22:05:00Z[Z]x',
        '2026-11-08T22:05:00Z[UTC]\n',
        '2026-11-08T22:05:00Z[UTC]\r',
        '2026-11-08T22:05:00[UTC]',
        '2026-11-08T22:05:00Z[é]',
    ]) {
        expect(reset(text), text).toBeUndefined();
    }
});

test('a moment is held to the years Rust holds', () => {
    const at = (date: string, value: string): number | undefined =>
        wait([
            ['Date', date],
            ['RateLimit-Reset', value],
        ]);
    expect(at('Sat, 01 Jan 0000 00:00:00 GMT', '+000000-01-01T00:00:01Z')).toBe(1);
    expect(at('Sat, 01 Jan 0000 00:00:00 GMT', '-000000-01-01T00:00:01Z')).toBeUndefined();
    expect(at('Thu, 30 Dec 9999 22:00:00 GMT', '9999-12-30T22:00:00Z')).toBe(0);
    expect(at('Thu, 30 Dec 9999 22:00:00 GMT', '9999-12-30T22:00:01Z')).toBeUndefined();
    expect(at('Thu, 30 Dec 9999 22:00:00 GMT', '9999-12-31T00:00:01+02:00:00.5')).toBe(0);
});
