import { inspect } from 'node:util';

import { StoppedClock } from '@nightworksio/lunarlight-clock';
import type { HttpResponse } from '@nightworksio/lunarlight-http';
import { Secret } from '@nightworksio/lunarlight-secret';
import { describe, expect, test } from 'vitest';

import { kindOf } from '../../tools/thrown.ts';
import { Held, LONGEST, MARGIN, MOST_ANSWER_BYTES, Token } from '../src/index.ts';
import { count, isCode } from '../src/answer.ts';

const answered = (
    body: Uint8Array | string | null,
    status = 200,
    headers: [string, string][] = [],
) => ({
    status,
    headers,
    body,
});

describe('an answer', () => {
    test('names a refusal by a code OAuth would write', () => {
        expect(isCode('invalid_grant')).toBe(true);
        expect(isCode('Invalid')).toBe(false);
        expect(isCode('invalid-grant')).toBe(false);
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
        expect(JSON.parse(JSON.stringify(token))).toEqual({
            accessToken: '[REDACTED:access_token]',
            tokenType: 'Bearer',
            expiresIn: 3600,
            refreshToken: '[REDACTED:refresh_token]',
            idToken: '[REDACTED:id_token]',
            scope: 'a b',
            issuedTokenType: 'urn:x',
        });
        const bare = Token.read(answered('{"access_token":"a1"}'));
        expect(inspect(bare, { breakLength: Infinity })).toBe(
            'Token { accessToken: [REDACTED:access_token], tokenType: null, expiresIn: null, ' +
                'refreshToken: null, idToken: null, scope: null, issuedTokenType: null }',
        );
        expect(inspect(token, { showHidden: true, depth: 9 })).not.toMatch(/a1|r1|i1/);
    });

    test('lasts as long as it says, in whole seconds', () => {
        const lasts = (written: string) =>
            Token.read(answered(`{"access_token":"a","expires_in":${written}}`)).expiresIn;
        expect(lasts('0')).toBe(0);
        expect(lasts('-5')).toBe(0);
        expect(lasts('99999999999999999999')).toBe(Number.MAX_SAFE_INTEGER);
        for (const written of ['1.5', '1e3', '"1.5"', '"-5"', '"1-5"', '""', 'true']) {
            expect([written, kindOf(() => lasts(written))]).toEqual([written, 'malformed']);
        }
        expect(
            Token.read(answered('{"access_token":"a","refresh_token":"","id_token":null}'))
                .refreshToken,
        ).toBeUndefined();
    });

    test('is refused as the answer says', () => {
        expect(kindOf(() => Token.read(answered('{}')))).toBe('tokenless');
        expect(kindOf(() => Token.read(answered('{"access_token":""}')))).toBe('tokenless');
        for (const access of ['a b', 'a ', 'a\\tb', 'a\\u007f', '\\u00e9']) {
            expect(kindOf(() => Token.read(answered(`{"access_token":"${access}"}`)))).toBe(
                'tokenless',
            );
        }
        expect(kindOf(() => Token.read(answered('{"access_token":1}')))).toBe('malformed');
        expect(kindOf(() => Token.read(answered('[]')))).toBe('malformed');
        expect(kindOf(() => Token.read(answered('{"access_token":"a","access_token":"b"}')))).toBe(
            'malformed',
        );
        expect(
            kindOf(() =>
                Token.read(answered(`{"access_token":"a","x":${'['.repeat(16)}${']'.repeat(16)}}`)),
            ),
        ).toBe('malformed');
        expect(
            kindOf(() =>
                Token.read(answered(`{"access_token":"a","x":${'['.repeat(15)}${']'.repeat(15)}}`)),
            ),
        ).toBeUndefined();
        expect(kindOf(() => Token.read(answered(new Uint8Array([0xff]))))).toBe('malformed');
        expect(kindOf(() => Token.read(answered(null)))).toBe('too_large');
        expect(kindOf(() => Token.read(answered(' '.repeat(MOST_ANSWER_BYTES + 1))))).toBe(
            'too_large',
        );
        expect(kindOf(() => Token.read(answered('{"error":1}')))).toBe('malformed');
        const limited = (response: HttpResponse): unknown => {
            try {
                return Token.read(response);
            } catch (thrown) {
                return thrown;
            }
        };
        expect(limited({ status: 200, headers: [], body: null, mostBytes: 1 })).toMatchObject({
            kind: 'too_large',
            mostBytes: 1,
            message: 'the answer is longer than is read, which is 1 byte',
        });
        expect(limited({ status: 200, headers: [], body: null })).toMatchObject({
            mostBytes: MOST_ANSWER_BYTES,
        });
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
        expect(failed).toMatchObject({ kind: 'busy', status: 503, retryAfter: 7_000_000_000n });
        try {
            Token.read(answered('', 429));
        } catch (thrown) {
            failed = thrown;
        }
        expect(failed).toMatchObject({
            kind: 'rate_limited',
            status: 429,
            retryAfter: undefined,
        });
        expect(kindOf(() => Token.read(answered('{"access_token":"a"}', 199)))).toBe('refused');
        expect(kindOf(() => Token.read(answered('{"access_token":"a"}', 300)))).toBe('refused');
        // An answer of the most bytes is read whole.
        const most = '{"access_token":"a"}'.padEnd(MOST_ANSWER_BYTES, ' ');
        expect(Token.read(answered(most)).accessToken.expose()).toBe('a');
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
        expect([JSON.stringify(held), inspect(held)]).toEqual([
            '{"margin":300,"longest":3600,"token":"[REDACTED:access_token]"}',
            'Held { margin: 300, longest: 3600, token: [REDACTED:access_token] }',
        ]);
        held.forget();
        expect(held.current(clock)).toBeUndefined();
        expect(JSON.stringify(held)).toBe('{"margin":300,"longest":3600,"token":null}');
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
        // One that lasts to the last millisecond there is, and no further, is held.
        const last = new StoppedClock(new Date(253_402_207_190_999));
        expect(new Held({ margin: 0 }).keep(token(10), last)).toBe(true);
    });

    test('is held until the instant its caller names, with nothing taken off', () => {
        const clock = new StoppedClock(new Date('2027-01-15T08:00:00Z'));
        const held = new Held({ margin: 600 });
        held.keepUntil(Secret.of('read'), new Date('2027-01-15T08:01:00Z'));
        clock.advance(59_999);
        expect(held.current(clock)?.expose()).toBe('read');
        clock.advance(1);
        expect(held.current(clock)).toBeUndefined();
        held.keepUntil(Secret.of('ended'), new Date('2027-01-15T08:00:00Z'));
        expect(held.current(clock)).toBeUndefined();
        held.keepUntil(Secret.of('never'), new Date(Number.NaN));
        expect(held.current(clock)).toBeUndefined();
    });

    test('is current at an instant its caller gives as at a clock showing it', () => {
        const start = new Date('2027-01-15T08:00:00Z');
        const held = new Held();
        expect(held.currentAt(start)).toBeUndefined();
        expect(held.keep(token(3600), new StoppedClock(start))).toBe(true);
        for (const after of [-1, 0, 3_299_999, 3_300_000, 3_300_001]) {
            const at = new Date(start.getTime() + after);
            expect(held.currentAt(at)).toBe(held.current(new StoppedClock(at)));
        }
        expect(held.currentAt(new Date(start.getTime() + 3_299_999))?.expose()).toBe('a');
        expect(held.currentAt(new Date(start.getTime() + 3_300_000))).toBeUndefined();
        held.keepUntil(Secret.of('read'), new Date('2027-01-15T08:01:00Z'));
        expect(held.currentAt(new Date('2027-01-15T08:00:59.999Z'))?.expose()).toBe('read');
        expect(held.currentAt(new Date('2027-01-15T08:01:00Z'))).toBeUndefined();
        expect(held.currentAt(new Date(Number.NaN))).toBeUndefined();
    });

    test('takes no negative time', () => {
        expect(() => new Held({ margin: -1 })).toThrow(
            new RangeError('a margin and a longest time are not negative'),
        );
        expect(() => new Held({ margin: 0, longest: 0 })).not.toThrow();
        expect(() => new Held({ longest: Number.NaN })).toThrow(RangeError);
    });
});
