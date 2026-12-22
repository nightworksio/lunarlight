import { inspect } from 'node:util';

import { Secret } from '@nightworksio/lunarlight-secret';
import { describe, expect, test } from 'vitest';

import { kindOf, thrown } from '../../tools/thrown.ts';
import {
    Authorization,
    MOST_CALLBACK_BYTES,
    MOST_CALLBACK_FIELDS,
    State,
    Verifier,
    callback,
} from '../src/index.ts';

/** The verifier of RFC 7636, appendix B, and its challenge. */
const VERIFIER = 'dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk';
const CHALLENGE = 'E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM';

describe('a verifier', () => {
    test('is drawn, or written from bytes, or given', () => {
        expect(Verifier.drawn().secret.expose()).toMatch(/^[A-Za-z0-9_-]{43}$/);
        expect(Verifier.drawn((bytes) => bytes.fill(0xff)).secret.expose()).toBe(
            `${'_'.repeat(42)}8`,
        );
        expect(Verifier.fromBytes(new Uint8Array(32)).secret.expose()).toBe('A'.repeat(43));
        expect(Verifier.of(Secret.of(VERIFIER)).challenge()).toBe(CHALLENGE);
        expect(Verifier.of(Secret.of('~'.repeat(128))).secret.expose()).toHaveLength(128);
    });

    test('is refused where it is not one', () => {
        expect(kindOf(() => Verifier.fromBytes(new Uint8Array(31)))).toBe('bad_setting');
        expect(kindOf(() => Verifier.of(Secret.of('a'.repeat(42))))).toBe('bad_setting');
        expect(kindOf(() => Verifier.of(Secret.of('a'.repeat(129))))).toBe('bad_setting');
        expect(kindOf(() => Verifier.of(Secret.of(`${'a'.repeat(42)}+`)))).toBe('bad_setting');
        const empty = () => {
            throw new Error('no randomness');
        };
        expect(kindOf(() => Verifier.drawn(empty))).toBe('unrandom');
        expect(kindOf(() => State.drawn(empty))).toBe('unrandom');
    });

    test('is shown as a secret', () => {
        const verifier = Verifier.of(Secret.named('VERIFIER', VERIFIER));
        expect([JSON.stringify(verifier), inspect(verifier)]).toEqual([
            '{"secret":"[REDACTED:VERIFIER]"}',
            'Verifier { secret: [REDACTED:VERIFIER] }',
        ]);
        expect(inspect(verifier, { showHidden: true, depth: 9 })).not.toContain(VERIFIER);
    });
});

describe('a state', () => {
    test('is drawn, or written from bytes, or given, and compared', () => {
        expect(State.drawn().secret.expose()).toMatch(/^[A-Za-z0-9_-]{43}$/);
        expect(State.fromBytes(new Uint8Array(32)).is('A'.repeat(43))).toBe(true);
        const state = State.of(Secret.of('a b~'));
        expect([state.is('a b~'), state.is('a b'), state.is('')]).toEqual([true, false, false]);
        expect(State.of(Secret.of('x'.repeat(512))).secret.expose()).toHaveLength(512);
    });

    test('is shown as a secret', () => {
        const state = State.of(Secret.of('a b~'));
        expect([JSON.stringify(state), inspect(state)]).toEqual([
            '{"secret":"[REDACTED]"}',
            'State { secret: [REDACTED] }',
        ]);
        expect(inspect(state, { showHidden: true, depth: 9 })).not.toContain('a b~');
    });

    test('is refused where it is not one', () => {
        expect(kindOf(() => State.of(Secret.of('')))).toBe('bad_setting');
        expect(kindOf(() => State.of(Secret.of('x'.repeat(513))))).toBe('bad_setting');
        expect(kindOf(() => State.of(Secret.of('é')))).toBe('bad_setting');
        expect(kindOf(() => State.fromBytes(new Uint8Array(33)))).toBe('bad_setting');
    });
});

describe('an authorization request', () => {
    const state = State.of(Secret.of('st'));
    const verifier = Verifier.of(Secret.of(VERIFIER));
    const endpoint = 'https://login.example/authorize';

    test('is written in one order', () => {
        const url = Authorization.of('app', state, verifier)
            .with('nonce', 'n')
            .scope('openid email')
            .redirectUri('https://app.example/back')
            .url(`${endpoint}?tenant=t`)
            .expose();
        expect(url).toBe(
            `${endpoint}?tenant=t&response_type=code&client_id=app&state=st&scope=openid+email` +
                `&redirect_uri=https%3A%2F%2Fapp.example%2Fback&code_challenge=${CHALLENGE}` +
                '&code_challenge_method=S256&nonce=n',
        );
        expect(Authorization.of('app', state, verifier).url(endpoint).toString()).toBe(
            '[REDACTED]',
        );
    });

    test('answers the first thing wrong with it', () => {
        const made = Authorization.of('app', state, verifier);
        expect(kindOf(() => made.redirectUri('https://app.example/back#x').url(endpoint))).toBe(
            'bad_setting',
        );
        expect(kindOf(() => made.scope('').scope('a').url(endpoint))).toBe('bad_setting');
        expect(kindOf(() => made.with('state', 'x').url(endpoint))).toBe('bad_setting');
        expect(kindOf(() => made.with('code_challenge', 'x').url(endpoint))).toBe('bad_setting');
        expect(kindOf(() => made.with('a', '').with('b', 'c').url(endpoint))).toBe('bad_setting');
        expect(kindOf(() => Authorization.of('', state, verifier).url(endpoint))).toBe(
            'bad_setting',
        );
        expect(kindOf(() => made.redirectUri('#').url('ftp://x'))).toBe('bad_url');
        // The first failure is the one thrown, whatever fails after it.
        const failing = made.scope('');
        const first = thrown(() => failing.url(endpoint));
        expect(thrown(() => failing.scope('').with('', 'x').url(endpoint))).toBe(first);
    });

    test('goes over plain http elsewhere only where it is allowed to', () => {
        const made = Authorization.of('app', state, verifier);
        expect(kindOf(() => made.url('http://login.example/authorize'))).toBe('bad_url');
        expect(made.allowingHttp().url('http://login.example/authorize').expose()).toMatch(
            /^http:\/\/login/,
        );
    });
});

describe('a callback', () => {
    const state = State.of(Secret.of('st'));

    test('gives the code', () => {
        expect(callback('https://app.example/back?code=c1&state=st', state).expose()).toBe('c1');
        expect(callback('/back?state=st&code=c%2B1+2#frag', state).expose()).toBe('c+1 2');
        expect(callback('?state=st&code=c&iss=https%3A%2F%2Fi', state, 'https://i').expose()).toBe(
            'c',
        );
        expect(callback('?state=st&code=c', state).toString()).toBe('[REDACTED:code]');
    });

    test('is refused where a parameter is named twice, before its state is read', () => {
        for (const url of [
            '?code=a&state=other&code=b',
            '?code=a&state=st&state=other',
            '?code=a&state=st&iss=one&iss=two',
            '?code=a&state=st&error=access_denied&error=access_denied',
            '?code=a&state=st&other=1&other=1',
            '?code=a&state=st&a%62=1&ab',
            '?state=other&x&x',
        ]) {
            expect(
                kindOf(() => callback(url, state)),
                url,
            ).toBe('malformed');
        }
        expect(callback('?code=a&state=st&other=1&others=1', state).expose()).toBe('a');
    });

    test('is read within its bounds, and is malformed past them', () => {
        const queryOf = (fields: number) =>
            [
                ...Array.from({ length: fields - 2 }, (_, at) => `p${at}=v`),
                'state=st',
                'code=a',
            ].join('&');
        expect(callback(`/cb?${queryOf(MOST_CALLBACK_FIELDS)}`, state).expose()).toBe('a');
        // Nothing between two `&` is no parameter, and is not counted as one.
        expect(callback(`/cb?&&${queryOf(MOST_CALLBACK_FIELDS)}&&`, state).expose()).toBe('a');
        expect(kindOf(() => callback(`/cb?${queryOf(MOST_CALLBACK_FIELDS + 1)}`, state))).toBe(
            'malformed',
        );
        const short = 'state=st&code=a&pad=';
        const most = `${short}${'v'.repeat(MOST_CALLBACK_BYTES - short.length)}`;
        // The path before the query and the fragment after it are not counted.
        expect(callback(`https://app.example/back?${most}#frag`, state).expose()).toBe('a');
        expect(kindOf(() => callback(`/cb?${most}v`, state))).toBe('malformed');
    });

    test('is refused as it says', () => {
        expect(kindOf(() => callback('https://app.example/back', state))).toBe('wrong_state');
        expect(kindOf(() => callback('state=st&code=c', state))).toBe('wrong_state');
        // An issuer the answer names is not asked about where none is expected.
        expect(callback('?state=st&code=c&iss=https://j', state).expose()).toBe('c');
        expect(kindOf(() => callback('?state=other&code=c', state))).toBe('wrong_state');
        expect(kindOf(() => callback('?state=st&state=st&code=c', state))).toBe('malformed');
        expect(kindOf(() => callback('?state=st&code=c', state, 'https://i'))).toBe('wrong_issuer');
        expect(kindOf(() => callback('?state=st&code=c&iss=https://j', state, 'https://i'))).toBe(
            'wrong_issuer',
        );
        expect(kindOf(() => callback('?state=st', state))).toBe('malformed');
        expect(kindOf(() => callback('?state=st&code=', state))).toBe('malformed');
        let failed: unknown;
        try {
            callback('?state=st&error=access_denied&error_description=no', state);
        } catch (thrown) {
            failed = thrown;
        }
        expect(failed).toMatchObject({ kind: 'refused', code: 'access_denied' });
        try {
            callback('?state=st&error=Denied+By+User', state);
        } catch (thrown) {
            failed = thrown;
        }
        expect(failed).toMatchObject({ kind: 'refused', code: undefined });
    });
});
