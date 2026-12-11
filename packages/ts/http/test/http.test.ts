import { describe, expect, test } from 'vitest';

import {
    StructuredError,
    dictionary,
    header,
    headerOf,
    httpDate,
    retryAfter,
    retryAfterOf,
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
        expect([headerOf(response, 'retry-after'), retryAfterOf(response)]).toEqual(['7', 7]);
        expect([199, 200, 299, 300].map((status) => succeeded({ ...response, status }))).toEqual([
            false,
            true,
            true,
            false,
        ]);
    });
});

describe('a wait', () => {
    test('is the seconds a Retry-After names, up to the most Rust holds', () => {
        expect(retryAfter([['Retry-After', '1.5']])).toBe(1.5);
        expect(retryAfter([['Retry-After', '18446744073709550000']])).toBe(
            18_446_744_073_709_550_000,
        );
        expect(retryAfter([['Retry-After', '18446744073709551615.999999999']])).toBe(2 ** 64);
        expect(retryAfter([['Retry-After', '18446744073709551616']])).toBeUndefined();
    });

    test('is read exactly as it is written, a part of a nanosecond a whole one', () => {
        expect(retryAfter([['Retry-After', '0.0000000001']])).toBe(1e-9);
        expect(retryAfter([['Retry-After', '1.0000000015']])).toBe(1.000000002);
        expect(retryAfter([['Retry-After', '0.1']])).toBe(0.1);
    });

    test('is measured from the response date to the one it names', () => {
        const date = ['Date', 'Sun, 06 Nov 1994 08:49:37 GMT'] as const;
        expect(retryAfter([date, ['Retry-After', 'Sun, 06 Nov 1994 08:51:37 GMT']])).toBe(120);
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
