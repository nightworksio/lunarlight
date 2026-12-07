import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { describe, expect, test } from 'vitest';

import { Held, LONGEST, MARGIN, MOST_ANSWER_BYTES, Token } from '../src/index.ts';
import { count, isCode } from '../src/answer.ts';
import { JsonNumber, JsonObject, read } from '../src/json.ts';

const answered = (
    body: Uint8Array | string | null,
    status = 200,
    headers: [string, string][] = [],
) => ({
    status,
    headers,
    body,
});

const kind = (made: () => unknown): unknown => {
    try {
        made();
    } catch (failed) {
        return (failed as { kind?: unknown }).kind;
    }
    return undefined;
};

describe('JSON', () => {
    const value = (text: string): unknown => read(text, 3)?.[0];

    test('is read value by value', () => {
        expect(read('null', 1)).toEqual([null]);
        expect(
            value(
                ' [true, false, null, "a\\"\\\\\\/\\b\\f\\n\\r\\t\\u00e9\\ud83d\\ude00", -1.5e+3] ',
            ),
        ).toEqual([true, false, null, 'a"\\/\b\f\n\r\té\u{1f600}', new JsonNumber('-1.5e+3')]);
        expect(value('[]')).toEqual([]);
        expect(value('﻿{}')).toEqual(new JsonObject(new Map()));
        const object = value('{ "a" : 1 , "b" : null }') as JsonObject;
        expect(object.member('a')).toEqual(new JsonNumber('1'));
        expect(object.member('b')).toBeUndefined();
        expect(object.member('c')).toBeUndefined();
    });

    test('is refused where it is not JSON, is deeper, or names a member twice', () => {
        for (const text of [
            '',
            ' ',
            '{"a":1,"a":2}',
            '[{"a":{"b":1,"b":2}}]',
            '[[[[1]]]]',
            '{"a":{"b":{"c":{}}}}',
            '"\\ud800"',
            '"\\ud800\\u0041"',
            '"\\udc00"',
            '"\\ud800x"',
            '"\\x"',
            '"\\u12"',
            '"a',
            '"\n"',
            '[1,]',
            '[1 2]',
            '{"a" 1}',
            '{1:2}',
            '{"a":1,}',
            '01',
            '1.',
            '-',
            'nul',
            'true false',
            '﻿﻿1',
        ]) {
            expect([text, read(text, 3)]).toEqual([text, undefined]);
        }
        expect(value('"\\u0041\\uD83D\\uDE00"')).toBe('A\u{1f600}');
    });
});

describe('an answer', () => {
    test('names a refusal by a code OAuth would write', () => {
        expect(isCode('invalid_grant')).toBe(true);
        expect(isCode('Invalid')).toBe(false);
        expect(isCode('')).toBe(false);
        expect(isCode('a'.repeat(64))).toBe(true);
        expect(isCode('a'.repeat(65))).toBe(false);
    });

    test('counts in whole numbers held exactly', () => {
        expect(count('0')).toBe(0);
        expect(count('9007199254740991')).toBe(Number.MAX_SAFE_INTEGER);
        expect(count('9007199254740992')).toBeUndefined();
        expect(count('1.0')).toBeUndefined();
        expect(count('')).toBeUndefined();
    });
});

describe('a token', () => {
    test('is read with what came with it, each token a secret', () => {
        const token = Token.read(
            answered(
                '{"access_token":"a1","token_type":"Bearer","expires_in":"3600","refresh_token":"r1",' +
                    '"id_token":"i1","scope":"a b","issued_token_type":"urn:x"}',
            ),
        );
        expect(token.accessToken.expose()).toBe('a1');
        expect([token.tokenType, token.expiresIn, token.scope, token.issuedTokenType]).toEqual([
            'Bearer',
            3600,
            'a b',
            'urn:x',
        ]);
        expect([token.refreshToken?.expose(), token.idToken?.expose()]).toEqual(['r1', 'i1']);
        expect(JSON.stringify(token)).not.toMatch(/a1|r1|i1/);
        expect(token.accessToken.toString()).toBe('[REDACTED:access_token]');
    });

    test('lasts as long as it says, in whole seconds', () => {
        const lasts = (written: string) =>
            Token.read(answered(`{"access_token":"a","expires_in":${written}}`)).expiresIn;
        expect(lasts('0')).toBe(0);
        expect(lasts('-5')).toBe(0);
        expect(lasts('99999999999999999999')).toBe(Number.MAX_SAFE_INTEGER);
        for (const written of ['1.5', '1e3', '"1.5"', '"-5"', '""', 'true']) {
            expect([written, kind(() => lasts(written))]).toEqual([written, 'malformed']);
        }
        expect(
            Token.read(answered('{"access_token":"a","refresh_token":"","id_token":null}'))
                .refreshToken,
        ).toBe(undefined);
    });

    test('is refused as the answer says', () => {
        expect(kind(() => Token.read(answered('{}')))).toBe('tokenless');
        expect(kind(() => Token.read(answered('{"access_token":""}')))).toBe('tokenless');
        expect(kind(() => Token.read(answered('{"access_token":"a b"}')))).toBe('tokenless');
        expect(kind(() => Token.read(answered('{"access_token":1}')))).toBe('malformed');
        expect(kind(() => Token.read(answered('[]')))).toBe('malformed');
        expect(kind(() => Token.read(answered(new Uint8Array([0xff]))))).toBe('malformed');
        expect(kind(() => Token.read(answered(null)))).toBe('too_large');
        expect(kind(() => Token.read(answered(' '.repeat(MOST_ANSWER_BYTES + 1))))).toBe(
            'too_large',
        );
        expect(kind(() => Token.read(answered('{"error":1}')))).toBe('malformed');
        let failed: unknown;
        try {
            Token.read(answered('{"error":"Bad Thing"}'));
        } catch (thrown) {
            failed = thrown;
        }
        expect(failed).toMatchObject({ kind: 'refused', status: 200, code: undefined });
        try {
            Token.read(answered('{"error":"invalid_grant","error_codes":[70008]}', 400));
        } catch (thrown) {
            failed = thrown;
        }
        expect(failed).toMatchObject({
            kind: 'refused',
            status: 400,
            code: 'invalid_grant',
            number: 70_008,
        });
        try {
            Token.read(answered('{"error_codes":["7"]}', 400));
        } catch (thrown) {
            failed = thrown;
        }
        expect(failed).toMatchObject({ kind: 'refused', code: undefined, number: undefined });
        try {
            Token.read(answered(null, 302));
        } catch (thrown) {
            failed = thrown;
        }
        expect(failed).toMatchObject({ kind: 'refused', status: 302 });
        try {
            Token.read(answered('', 503, [['Retry-After', '7']]));
        } catch (thrown) {
            failed = thrown;
        }
        expect(failed).toMatchObject({ kind: 'busy', status: 503, retryAfter: 7 });
        try {
            Token.read(answered('', 429));
        } catch (thrown) {
            failed = thrown;
        }
        expect(failed).toMatchObject({ kind: 'busy', status: 429, retryAfter: undefined });
        expect(kind(() => Token.read(answered('{"access_token":"a"}', 199)))).toBe('refused');
    });
});

describe('a held token', () => {
    const token = (lasts?: number) =>
        Token.read(
            answered(
                lasts === undefined
                    ? '{"access_token":"a"}'
                    : `{"access_token":"a","expires_in":${lasts}}`,
            ),
        );

    test('is sent until its margin before its end', () => {
        const clock = new StoppedClock(new Date('2027-01-15T08:00:00Z'));
        const held = new Held();
        expect([MARGIN, LONGEST]).toEqual([300, 3600]);
        expect(held.current(clock)).toBeUndefined();
        expect(held.keep(token(600), clock)).toBe(true);
        clock.advance(299_999);
        expect(held.current(clock)?.expose()).toBe('a');
        clock.advance(1);
        expect(held.current(clock)).toBeUndefined();
        expect(held.keep(token(7200), clock)).toBe(true);
        clock.advance(3_299_999);
        expect(held.current(clock)?.expose()).toBe('a');
        held.forget();
        expect(held.current(clock)).toBeUndefined();
    });

    test('is not held where it lasts no longer than its margin, or did not say', () => {
        const clock = new StoppedClock(new Date('2027-01-15T08:00:00Z'));
        const held = new Held({ margin: 10, longest: 20 });
        expect(held.keep(token(10), clock)).toBe(false);
        expect(held.keep(token(), clock)).toBe(false);
        expect(held.keep(token(11), clock)).toBe(true);
        expect(held.keep(token(0), clock)).toBe(false);
        expect(held.current(clock)).toBeUndefined();
        const late = new StoppedClock(new Date(253_402_207_190_000));
        expect(new Held({ margin: 0 }).keep(token(9), late)).toBe(true);
        expect(new Held({ margin: 0 }).keep(token(11), late)).toBe(false);
    });

    test('takes no negative time', () => {
        expect(() => new Held({ margin: -1 })).toThrow(RangeError);
        expect(() => new Held({ longest: Number.NaN })).toThrow(RangeError);
    });
});
