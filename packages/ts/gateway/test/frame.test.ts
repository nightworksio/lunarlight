import { Credential } from '@nightworksio/lunarlight-http';
import { describe, expect, test } from 'vitest';

import { hostNames, queryOf, under, withQuery, wss } from '../src/address.ts';
import { GatewayError, KINDS, says } from '../src/error.ts';
import { Limits, boolOf, count, member, optional, parse, raw, read, textOf } from '../src/frame.ts';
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
        expect(readAll('{"op": 1}').kind).toBe('object');
        expect(readAll('\ufeff {"op": 1} ').span[0]).toBe(4);
        expect(refused(() => readAll('{'))).toEqual(['unreadable', 1]);
        expect(refused(() => readAll('[]'))).toEqual(['malformed', 0]);
        expect(refused(() => readAll('{"op": 1, "op": 2}'))).toEqual(['repeated', 10]);
        expect(refused(() => readAll('{"d": {"a": 1, "a": 1}, "d": 2}'))).toEqual(['repeated', 15]);
        expect(refused(() => readAll('{"é": 1, "é": 2}'))).toEqual(['repeated', 10]);
        const small = new Limits().bytes(8);
        expect(refused(() => readAll('{"op": 10}', small.depth(1)))).toEqual(['too_large', 8]);
        expect(refused(() => readAll('{"d":{}}', small.depth(1)))).toEqual(['too_deep', 5]);
        expect(refused(() => readAll('{}', small.depth(0)))).toEqual(['too_deep', 0]);
        expect(readAll('{"op": 1}', small.bytes(9).depth(1)).span).toEqual([0, 9]);
        expect([new Limits().mostBytes(), new Limits().mostDepth()]).toEqual([
            4 * 1024 * 1024,
            128,
        ]);
        expect([small.mostBytes(), small.mostDepth()]).toEqual([8, 128]);
        expect([small.depth(1).mostBytes(), small.depth(1).mostDepth()]).toEqual([8, 1]);
        expect(() => new Limits().bytes(-1)).toThrow('a limit is a count, not -1');
        expect(() => new Limits().depth(0.5)).toThrow('a limit is a count, not 0.5');
    });

    test('is JSON as RFC 8259 writes it, refused where it is wrong', () => {
        for (const [text, at] of [
            ['-', 0],
            ['nul', 0],
            ['', 0],
            ['[1,]', 3],
            ['{1: 2}', 1],
            [String.raw`"\x"`, 1],
            [String.raw`"\ude00"`, 1],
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
            '{"s": 7, "t": null, "n": -1, "f": 1.5, "x": "a\\"b", "big": 9007199254740992, "most": 9007199254740991, "yes": true, "list": [1]}';
        const root = readAll(text);
        expect(optional(root, 's', count)).toBe(7);
        expect(optional(root, 't', count)).toBeUndefined();
        expect(optional(root, 'missing', count)).toBeUndefined();
        expect(optional(root, 'x', textOf)).toBe('a"b');
        expect(optional(root, 'most', count)).toBe(9_007_199_254_740_991);
        expect(optional(root, 'yes', boolOf)).toBe(true);
        for (const key of ['n', 'f', 'big', 'x', 'yes']) {
            expect(refused(() => optional(root, key, count))).toEqual([
                'malformed',
                text.indexOf(`"${key}"`) + key.length + 4,
            ]);
        }
        expect(refused(() => optional(root, 's', textOf))).toEqual(['malformed', 6]);
        expect(boolOf(member(root, 'x'))).toBeUndefined();
        expect(count(undefined)).toBeUndefined();
        expect(textOf(undefined)).toBeUndefined();
        expect(member(member(root, 's'), 'anything')).toBeUndefined();
        expect(member(member(root, 'list'), '0')).toBeUndefined();
        expect(member(undefined, 'anything')).toBeUndefined();
        expect(raw(text, member(root, 'x'))).toBe('"a\\"b"');
        expect(raw(text, undefined)).toBe('null');
        const accented = '{"é": "à"}';
        expect(raw(accented, member(readAll(accented), 'é'))).toBe('"à"');
        expect(count(member(parse('{"a": 1, "a": 2}', 100, 10).root(), 'a'))).toBe(2);
        // A whole number written with an exponent is not written as digits alone.
        expect(count(member(readAll('{"a": 1e3}'), 'a'))).toBeUndefined();
        // A text of digits is no count, nor is a negative number.
        expect(count(member(readAll('{"a": "5"}'), 'a'))).toBeUndefined();
        expect(count(member(readAll('{"a": -5}'), 'a'))).toBeUndefined();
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
            'wss://@gateway.discord.gg/',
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
        // An address is no name, whatever domain it would end in.
        expect(under(wss('wss://192.0.2.1/'), ['0.2.1'])).toBe(false);
        expect(under(wss('wss://[::1]/'), ['[::1]'])).toBe(false);
        // A name with digits in its labels is a name.
        expect(under(wss('wss://1a.example.com/'), ['example.com'])).toBe(true);
        expect(under(wss('wss://gw.example.a1/'), ['example.a1'])).toBe(true);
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
        expect(() => hostNames(['a\u0001b'])).toThrow('"a\\u{1}b" is not a host name');
        expect(() => hostNames(['a\u00a0b'])).toThrow('"a\\u{a0}b" is not a host name');
        expect(hostNames([`${'a.'.repeat(126)}a`])).toHaveLength(1);
        expect(hostNames(['api.0xg'])).toEqual(['api.0xg']);
    });
});

describe('an error', () => {
    test('has a sentence of its own for each kind', () => {
        // Each as the Rust crate's `Display` writes it.
        expect(
            Object.fromEntries(KINDS.map((kind) => [kind, new GatewayError(kind).message])),
        ).toEqual({
            unreadable: 'the frame is not JSON',
            too_large: 'the frame is longer than the session reads',
            too_deep: 'the frame nests deeper than the session reads',
            repeated: 'the frame names a member twice',
            malformed: 'the frame is not written as the platform writes one',
            closed: 'the platform closed the connection, and reconnecting cannot help',
            disabled: 'Socket Mode is turned off for the app',
            refused: 'the platform refused the token or the request for a connection',
            unreachable: 'the request for a connection may not reach its host',
            outside: 'the platform named an address outside the domains the session may connect to',
            bad_url: 'the URL is not a wss address with a host',
            bad_token: Credential.REFUSED,
            bad_agent: 'the User-Agent is empty, or holds a byte its header cannot carry',
            not_ready: 'there is no connection ready to send on',
            bad_payload: 'what was to be sent is not JSON',
            oversized: 'what was to be sent is longer than the platform takes',
            reserved: 'the session sends that itself',
            limited: "sending more now would pass the platform's rate limit",
        });
        for (const kind of KINDS) {
            expect(says(kind)).toBe(new GatewayError(kind).message);
        }
        const error = new GatewayError('refused', {
            offset: 7,
            closeCode: 4004,
            status: 200,
            answered: 'invalid_auth',
            retryAfter: 1500.5,
        });
        expect(error.message).toBe(
            'the platform refused the token or the request for a connection, at byte 7, with close code 4004, with status 200, saying invalid_auth, for 1501 ms more',
        );
        expect([
            error.name,
            error.kind,
            error.offset,
            error.closeCode,
            error.status,
            error.answered,
            error.retryAfter,
        ]).toEqual(['GatewayError', 'refused', 7, 4004, 200, 'invalid_auth', 1501]);
        expect(JSON.stringify(error.said)).not.toContain('invalid_auth');
        expect(error.said.id).toBe('gateway.part.wait');
        expect(new GatewayError('bad_token').said.id).toBe(Credential.refused().said.id);
        expect(new GatewayError('disabled').said.id).toBe('gateway.reason.disabled');
        expect(new GatewayError('not_ready').message).toBe(
            'there is no connection ready to send on',
        );
        expect(new GatewayError('not_ready').retryAfter).toBeUndefined();
        expect(new GatewayError('limited', { retryAfter: 30 }).retryAfter).toBe(30);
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
