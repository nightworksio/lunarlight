import { describe, expect, test } from 'vitest';

import {
    StructuredError,
    announcedLengthOf,
    cookiesSetBy,
    dictionary,
    header,
    headerOf,
    httpDate,
    nextPageOf,
    resolve,
    retryAfter,
    retryAfterOf,
    split,
    succeeded,
} from '../src/index.ts';

describe('a header', () => {
    test('is named in any case, and the first sent is read', () => {
        const headers = [
            ['Retry-After', '1'],
            ['retry-after', '2'],
        ] as const;
        expect(header(headers, 'RETRY-after')).toBe('1');
        expect(header(headers, 'date')).toBeUndefined();
        expect(header([['K', 'x']], 'k')).toBeUndefined();
    });
});

describe('a response', () => {
    test('answers from its headers, and succeeded where its status is 2xx', () => {
        const response = { status: 429, headers: [['Retry-After', '7']] as const, body: null };
        expect([headerOf(response, 'retry-after'), retryAfterOf(response)]).toEqual([
            '7',
            7_000_000_000n,
        ]);
        expect([199, 200, 299, 300].map((status) => succeeded({ ...response, status }))).toEqual([
            false,
            true,
            true,
            false,
        ]);
    });
});

describe('an announced length', () => {
    const announced = (status: number, headers: readonly (readonly [string, string])[]) =>
        announcedLengthOf({ status, headers, body: null });
    const length = (value: string) => announced(200, [['Content-Length', value]]);

    test('is the Content-Length in decimal digits, up to the most Rust holds', () => {
        expect(length('1048576')).toBe(1_048_576n);
        expect(length(' \t12\t ')).toBe(12n);
        expect(length('18446744073709551615')).toBe(18_446_744_073_709_551_615n);
        for (const unread of [
            '',
            ' ',
            '+1',
            '-1',
            '1e3',
            '0x10',
            '1.0',
            '\uff11\uff12',
            '18446744073709551616',
        ]) {
            expect(length(unread)).toBeUndefined();
        }
        expect(announced(200, [])).toBeUndefined();
    });

    test('may repeat the one length, and two lengths announce none', () => {
        expect(announced(200, [['Content-Length', '6, 6']])).toBe(6n);
        expect(
            announced(200, [
                ['content-length', '6'],
                ['CONTENT-LENGTH', '6'],
            ]),
        ).toBe(6n);
        expect(announced(200, [['Content-Length', '6, 7']])).toBeUndefined();
        expect(
            announced(200, [
                ['Content-Length', '6'],
                ['Content-Length', '7'],
            ]),
        ).toBeUndefined();
        expect(
            announced(200, [
                ['Content-Length', '6'],
                ['Content-Length', 'x'],
            ]),
        ).toBeUndefined();
    });

    test('is none for a status with no content or a coded body', () => {
        const with12 = (status: number) => announced(status, [['Content-Length', '12']]);
        expect([99, 100, 199, 200, 204, 205, 304, 404].map(with12)).toEqual([
            12n,
            undefined,
            undefined,
            12n,
            undefined,
            12n,
            undefined,
            12n,
        ]);
        for (const coding of ['Content-Encoding', 'Transfer-Encoding']) {
            expect(
                announced(200, [
                    ['Content-Length', '12'],
                    [coding, 'gzip'],
                ]),
            ).toBeUndefined();
        }
        expect(
            announced(200, [
                ['Content-Length', '12'],
                ['Content-Language', 'en'],
            ]),
        ).toBe(12n);
    });
});

describe('a wait', () => {
    test('is the seconds a Retry-After names in nanoseconds, up to the most Rust holds', () => {
        expect(retryAfter([['Retry-After', '1.5']])).toBe(1_500_000_000n);
        expect(retryAfter([['Retry-After', '18446744073709550000']])).toBe(
            18_446_744_073_709_550_000_000_000_000n,
        );
        expect(retryAfter([['Retry-After', '18446744073709551615.999999999']])).toBe(
            2n ** 64n * 1_000_000_000n - 1n,
        );
        expect(retryAfter([['Retry-After', '18446744073709551616']])).toBeUndefined();
    });

    test('is read exactly as it is written, a part of a nanosecond a whole one', () => {
        expect(retryAfter([['Retry-After', '0.0000000001']])).toBe(1n);
        expect(retryAfter([['Retry-After', '1.0000000015']])).toBe(1_000_000_002n);
        expect(retryAfter([['Retry-After', '0.1']])).toBe(100_000_000n);
        expect(retryAfter([['Retry-After', '8389202.894']])).toBe(8_389_202_894_000_000n);
    });

    test('is measured from the response date to the one it names', () => {
        const date = ['Date', 'Sun, 06 Nov 1994 08:49:37 GMT'] as const;
        expect(retryAfter([date, ['Retry-After', 'Sun, 06 Nov 1994 08:51:37 GMT']])).toBe(
            120_000_000_000n,
        );
        expect(httpDate('Sun, 06 Nov 1994 08:49:37 GMT')).toBe(784_111_777);
    });
});

describe('a dictionary', () => {
    test('holds each member by its key, a key written again in its first place', () => {
        const members = dictionary('b=1, a=(x "y");p=?0, b=:aGk=:;q=@5, c=%"%c3%a9", d=-0.5');
        expect([...members.keys()]).toEqual(['b', 'a', 'c', 'd']);
        expect(members.get('b')).toEqual({
            bare: { kind: 'bytes', value: new Uint8Array([0x68, 0x69]) },
            parameters: new Map([['q', { kind: 'date', value: 5 }]]),
        });
        expect(members.get('a')).toEqual({
            items: [
                { bare: { kind: 'token', value: 'x' }, parameters: new Map() },
                { bare: { kind: 'string', value: 'y' }, parameters: new Map() },
            ],
            parameters: new Map([['p', { kind: 'boolean', value: false }]]),
        });
        expect(members.get('c')).toEqual({
            bare: { kind: 'display', value: 'é' },
            parameters: new Map(),
        });
        expect(members.get('d')).toEqual({
            bare: { kind: 'decimal', thousandths: -500 },
            parameters: new Map(),
        });
    });

    test('reads a negative zero as zero', () => {
        const members = dictionary('a=-0, b=-0.0');
        expect(members.get('a')).toEqual({
            bare: { kind: 'integer', value: 0 },
            parameters: new Map(),
        });
        expect(members.get('b')).toEqual({
            bare: { kind: 'decimal', thousandths: 0 },
            parameters: new Map(),
        });
    });

    test('is refused at the byte where reading stopped, and says nothing of the field', () => {
        const refused = (field: string): unknown => {
            try {
                dictionary(field);
            } catch (error) {
                expect(error).toBeInstanceOf(StructuredError);
                const { kind, at, message, name } = error as StructuredError;
                expect([kind, name]).toEqual(['malformed', 'StructuredError']);
                expect(message).toBe(
                    `the field is not written as RFC 9651 writes one, at byte ${at}`,
                );
                return at;
            }
            return undefined;
        };
        expect(refused('a=%"%')).toBe(5);
        expect(refused('a=%"%c')).toBe(6);
        expect(refused('a=%"%cz"')).toBe(7);
        expect(refused('a=%"é"')).toBe(5);
        expect(refused('a=?')).toBe(3);
        expect(refused('a="\\')).toBe(4);
        expect(refused('secret=hunter2 x')).toBe(15);
    });
});

describe('what a response says', () => {
    test('a Retry-After of digits is read up to the bound, and past it is no wait', () => {
        const after = (value: string) => retryAfter([['Retry-After', value]]);
        expect(after(`${'0'.repeat(63)}1`)).toBe(1_000_000_000n);
        expect(after(`${'0'.repeat(64)}1`)).toBeUndefined();
    });

    test('a Content-Length that is no length announces nothing, wherever it is', () => {
        const announced = (value: string) =>
            announcedLengthOf({ status: 200, headers: [['Content-Length', value]], body: '' });
        expect(announced('x, 5')).toBeUndefined();
        expect(announced('5, 5')).toBe(5n);
    });

    test('only a Set-Cookie sets a cookie', () => {
        expect(cookiesSetBy({ status: 200, headers: [['X-A', 'a=b']], body: '' })).toEqual([]);
    });

    test('a next page is followed only where the page has an origin it shares', () => {
        const response = { status: 200, headers: [['Link', '<y>; rel=next']] as const, body: '' };
        expect(() => nextPageOf(response, 'ftp://a.example/x')).toThrow(
            expect.objectContaining({ kind: 'elsewhere' }),
        );
    });
});

describe('a reference', () => {
    test('is resolved below a base with no authority as a path is', () => {
        expect(resolve('a:', 'b')).toBe('a:b');
        expect(resolve('a://h', 'b')).toBe('a://h/b');
        expect(split('http:///a').path).toBe('/a');
    });
});

describe('a structured field', () => {
    /** The byte `field` is refused at, where it is. */
    const refusedAt = (field: string) => {
        try {
            dictionary(field);
            return undefined;
        } catch (error) {
            return (error as StructuredError).at;
        }
    };

    test('is read without the spaces at its end, its fault at its byte', () => {
        expect(refusedAt('a="b  ')).toBe(4);
        expect(refusedAt('   ')).toBeUndefined();
        expect(dictionary('a=1 \t').get('a')).toMatchObject({
            bare: { kind: 'integer', value: 1 },
        });
    });

    test('a string and a display string hold printable ASCII, the space and the tilde among it', () => {
        expect(dictionary('a=" ~"').get('a')).toMatchObject({
            bare: { kind: 'string', value: ' ~' },
        });
        expect(dictionary('a=%" ~"').get('a')).toMatchObject({
            bare: { kind: 'display', value: ' ~' },
        });
        expect(refusedAt('a="\u001f"')).toBe(4);
        expect(refusedAt('a=%"\u001f"')).toBe(5);
        expect(refusedAt('a="\u007f"')).toBe(4);
        expect(refusedAt('a=%"\u007f"')).toBe(5);
    });

    test('a boolean is ?1 or ?0', () => {
        expect(dictionary('a=?1, b=?0').get('a')).toMatchObject({
            bare: { kind: 'boolean', value: true },
        });
    });
});
