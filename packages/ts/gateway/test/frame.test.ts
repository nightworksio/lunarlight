import { describe, expect, test } from 'vitest';

import { hostNames, queryOf, under, withQuery, wss } from '../src/address.ts';
import { GatewayError, KINDS } from '../src/error.ts';
import {
    Limits,
    Written,
    byteAt,
    count,
    member,
    optional,
    parse,
    quoted,
    raw,
    read,
    textOf,
} from '../src/frame.ts';
import { instant, later, millis } from '../src/time.ts';

/** The kind and the offset `call` throws. */
function refused(call: () => unknown): [string, number | undefined] {
    try {
        call();
    } catch (error) {
        const { kind, offset } = error as GatewayError;
        return [kind, offset];
    }
    throw new Error('it was not refused');
}

const readAll = (text: string, limits = new Limits()) => read(text, limits);

describe('a frame', () => {
    test('is one object within its limits, each member once', () => {
        expect(readAll('{"op": 1}').value).toBeInstanceOf(Map);
        expect(readAll('﻿ {"op": 1} ').start).toBe(2);
        expect(refused(() => readAll('{'))).toEqual(['unreadable', 1]);
        expect(refused(() => readAll('[]'))).toEqual(['malformed', 0]);
        expect(refused(() => readAll('{"op": 1, "op": 2}'))).toEqual(['repeated', 10]);
        expect(refused(() => readAll('{"d": {"a": 1, "a": 1}, "d": 2}'))).toEqual(['repeated', 15]);
        expect(refused(() => readAll('{"é": 1, "é": 2}'))).toEqual(['repeated', 10]);
        expect(refused(() => readAll('{"op": 10}', new Limits(8, 1)))).toEqual(['too_large', 8]);
        expect(refused(() => readAll('{"d":{}}', new Limits(8, 1)))).toEqual(['too_deep', 5]);
        expect(refused(() => readAll('{}', new Limits(8, 0)))).toEqual(['too_deep', 0]);
        expect(new Limits().bytes).toBe(4 * 1024 * 1024);
        expect(new Limits().depth).toBe(128);
        expect(() => new Limits(-1)).toThrow('a limit is a count, not -1');
        expect(() => new Limits(1, 0.5)).toThrow(RangeError);
    });

    test('is JSON as RFC 8259 writes it', () => {
        const value = (text: string) => parse(text, 1000, 10).document.root.value;
        expect(value('[ ]')).toEqual([]);
        expect(value('{ }')).toEqual(new Map());
        expect(value('[true, false, null]')).toEqual([
            { start: 1, end: 5, value: true },
            { start: 7, end: 12, value: false },
            { start: 14, end: 18, value: null },
        ]);
        expect(value('-1.5e3')).toEqual(new Written('-1.5e3'));
        expect(value(String.raw`"\"\\\/\b\f\n\r\té😀😀"`)).toBe('"\\/\b\f\n\r\té😀😀');
        for (const [text, at] of [
            ['-', 0],
            ['nul', 0],
            ['[1,]', 3],
            ['[1 2]', 3],
            ['{"a" 1}', 5],
            ['{1: 2}', 1],
            ['{"a":1,}', 7],
            ['"\u0001"', 1],
            ['"open', 5],
            [String.raw`"\x"`, 1],
            [String.raw`"\u12"`, 3],
            [String.raw`"\ud83d"`, 1],
            [String.raw`"\ud83dA"`, 1],
            [String.raw`"\ude00"`, 1],
            ['"\ud83d"', 1],
            ['"a\ude00"', 2],
            ['"é\ud83d"', 3],
            ['1 2', 2],
        ] as const) {
            expect([text, refused(() => parse(text, 1000, 10))]).toEqual([
                text,
                ['unreadable', at],
            ]);
        }
    });

    test('has its members read where they are of their type, and none where missing or null', () => {
        const text =
            '{"s": 7, "t": null, "n": -1, "f": 1.5, "x": "a\\"b", "big": 9007199254740992}';
        const root = readAll(text);
        expect(optional(text, root, 's', count)).toBe(7);
        expect(optional(text, root, 't', count)).toBeUndefined();
        expect(optional(text, root, 'missing', count)).toBeUndefined();
        expect(optional(text, root, 'x', textOf)).toBe('a"b');
        for (const key of ['n', 'f', 'big', 'x']) {
            expect(refused(() => optional(text, root, key, count))).toEqual([
                'malformed',
                text.indexOf(`"${key}"`) + key.length + 4,
            ]);
        }
        expect(count(9007199254740991 as unknown as Written)).toBeUndefined();
        expect(count(new Written('9007199254740991'))).toBe(9_007_199_254_740_991);
        expect(member(member(root, 's'), 'anything')).toBeUndefined();
        expect(member(undefined, 'anything')).toBeUndefined();
        expect(raw(text, member(root, 'x'))).toBe('"a\\"b"');
        expect(raw(text, undefined)).toBe('null');
        expect(byteAt('éa', 1)).toBe(2);
    });

    test('writes a string as JSON writes it', () => {
        expect(quoted('plain')).toBe('"plain"');
        expect(quoted('a"b\\c\nd\re\tf\u0001g\u001fh\u007fé')).toBe(
            '"a\\"b\\\\c\\nd\\re\\tf\\u0001g\\u001fh\u007fé"',
        );
    });
});

describe('an address', () => {
    test('is a wss URL with a host and no login', () => {
        expect(wss('wss://gateway.discord.gg/?v=10').href).toBe('wss://gateway.discord.gg/?v=10');
        for (const text of [
            'https://gateway.discord.gg/',
            'ws://gateway.discord.gg/',
            'wss://user:pass@gateway.discord.gg/',
            'wss://user@gateway.discord.gg/',
            'wss://:pass@gateway.discord.gg/',
            'not a url',
        ]) {
            expect([text, refused(() => wss(text))]).toEqual([text, ['bad_url', undefined]]);
        }
    });

    test('has its query read and written as it is', () => {
        expect(queryOf(wss('wss://a.example/'))).toBeUndefined();
        expect(queryOf(wss('wss://a.example/?'))).toBe('');
        expect(queryOf(wss('wss://a.example/?b=c#d?e'))).toBe('b=c');
        expect(queryOf(wss('wss://a.example/#d?e'))).toBeUndefined();
        expect(withQuery(wss('wss://a.example/?b#c'), 'd e')).toBe('wss://a.example/?d%20e#c');
        expect(withQuery(wss('wss://a.example/?b'), '')).toBe('wss://a.example/?');
        expect(withQuery(wss('wss://a.example/?b'), undefined)).toBe('wss://a.example/');
    });

    test('is under a domain by whole labels', () => {
        const discord = hostNames(['discord.gg']);
        const isUnder = (text: string) => under(wss(text), discord);
        expect(isUnder('wss://discord.gg/')).toBe(true);
        expect(isUnder('wss://gateway-us-east1-b.discord.gg/')).toBe(true);
        expect(isUnder('wss://GATEWAY.Discord.GG./')).toBe(true);
        expect(isUnder('wss://evildiscord.gg/')).toBe(false);
        expect(isUnder('wss://discord.gg.evil.example/')).toBe(false);
        expect(isUnder('wss://192.0.2.1/')).toBe(false);
        expect(isUnder('wss://0x7f.1/')).toBe(false);
        expect(isUnder('wss://[2001:db8::1]/')).toBe(false);
        expect(under(wss('wss://wss-primary.slack.com/link'), hostNames(['Slack.com.']))).toBe(
            true,
        );
        expect(under(wss('wss://wss-primary.slack.com/'), [])).toBe(false);
    });

    test('names a domain by a host name', () => {
        expect(hostNames(['API.example.', 'localhost', 'xn--bcher-kva.example'])).toEqual([
            'api.example',
            'localhost',
            'xn--bcher-kva.example',
        ]);
        for (const name of [
            '',
            '.',
            'a..b',
            '-a.example',
            'a-.example',
            'a_b.example',
            `${'a'.repeat(64)}.example`,
            `${'a.'.repeat(126)}ab`,
            '10.1',
            'api.0x7f',
            'api.0X',
        ]) {
            expect(() => hostNames([name])).toThrow(`${JSON.stringify(name)} is not a host name`);
        }
        expect(hostNames([`${'a.'.repeat(126)}a`])).toHaveLength(1);
        expect(hostNames(['api.0xg'])).toEqual(['api.0xg']);
    });
});

describe('an error', () => {
    test('has a sentence of its own for each kind', () => {
        const sentences = KINDS.map((kind) => new GatewayError(kind).message);
        expect(new Set(sentences).size).toBe(16);
        expect(KINDS).toHaveLength(16);
        const error = new GatewayError('refused', {
            offset: 7,
            closeCode: 4004,
            status: 200,
            said: 'invalid_auth',
            wait: 1500.5,
        });
        expect(error.message).toBe(
            'the platform refused the token or the request for a connection, at byte 7, with close code 4004, with status 200, saying invalid_auth, for 1500 ms more',
        );
        expect([
            error.name,
            error.kind,
            error.offset,
            error.closeCode,
            error.status,
            error.said,
            error.wait,
        ]).toEqual(['GatewayError', 'refused', 7, 4004, 200, 'invalid_auth', 1500.5]);
        expect(new GatewayError('not_ready').message).toBe(
            'there is no connection ready to send on',
        );
    });
});

describe('the time', () => {
    test('ends at the last instant Rust holds', () => {
        expect(later(1000, 500)).toBe(1500);
        expect(later(1000, Number.MAX_SAFE_INTEGER)).toBe(253_402_207_200_999);
        expect(millis(new Date(5))).toBe(5);
        expect(() => millis(new Date(Number.NaN))).toThrow('the time is not a valid date');
        expect(instant(undefined)).toBeUndefined();
        expect(instant(5)).toEqual(new Date(5));
    });
});
