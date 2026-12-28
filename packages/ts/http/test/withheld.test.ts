import { expect, test } from 'vitest';

import { Secret, SecretText } from '@nightworksio/lunarlight-secret';

import { tables } from '../../tools/files.ts';

import {
    ADDRESS_HEADERS,
    ADDRESS_LAST_WORDS,
    AUTHORIZATION_SCHEMES,
    CREDENTIAL_HEADERS,
    CREDENTIAL_HEADER_WORDS,
    MOST_MARKER_CHARS,
    OPEN_ENDS,
    OPEN_KEYS,
    OPEN_WORDS,
    PROTOCOL_NAMES,
    WITHHELD_HEADERS,
    carriesCredential,
    credentialsOf,
    isMarker,
    shownHeader,
    withholdsHeader,
} from '../src/index.ts';

test('a marker is what a secret is shown as and nothing more', () => {
    const named = (length: number): string => `[REDACTED:${'n'.repeat(length)}]`;
    for (const marker of ['[REDACTED]', '[REDACTED:A]', named(MOST_MARKER_CHARS)]) {
        expect(isMarker(marker), marker).toBe(true);
    }
    for (const text of [
        '',
        '[REDACTED',
        '[REDACTED:]',
        '[REDACTED:A',
        '[REDACTED:A B]',
        '[REDACTED:A]]',
        '[REDACTED]x',
        'x[REDACTED]',
        '[REDACTED][REDACTED:A]',
        named(MOST_MARKER_CHARS + 1),
    ]) {
        expect(isMarker(text), text).toBe(false);
    }
});

test('the credentials of a value are what is masked in it', () => {
    expect(credentialsOf('Cookie', 'a=1; b=; c=[REDACTED:C]; d=2')).toEqual(['1', '2']);
    expect(credentialsOf('Authorization', 'Bearer a')).toEqual(['a']);
});

test('the headers are the crate’s', () => {
    expect({
        ADDRESSES: [...ADDRESS_HEADERS],
        ADDRESS_LAST_WORDS,
        HEADERS: [...CREDENTIAL_HEADERS],
        NAMED: [...WITHHELD_HEADERS],
        OPEN_ENDS,
        OPEN_KEYS,
        OPEN_WORDS,
        PROTOCOL_NAMES,
        SCHEMES: AUTHORIZATION_SCHEMES,
        WORDS: CREDENTIAL_HEADER_WORDS,
    }).toEqual(tables('http')['WITHHELD']);
});

test('a header withholds what its name says is a credential', () => {
    for (const name of [
        'X-Gitlab-Token',
        'x_shopify_access_token',
        'Token',
        'X-Gotify-Key',
        'Ocp-Apim-Subscription-Key',
        'X-Functions-Key',
        'DD-APPLICATION-KEY',
        'X-Pass',
        'Cookie',
        'X-Tokens',
        'X-Forwarded-Authorization',
        'X-Jwts',
        'Idempotency-Key-Secret',
        'X-Reset-Token',
        'X-Token-Count-Key',
        'X-SessionId',
        'X-Tickets',
        'X-Authorizations',
    ]) {
        expect(withholdsHeader(name), name).toBe(true);
    }
    for (const name of [
        'Idempotency-Key',
        'X-Surrogate-Key',
        'X-Bypass',
        'X-Session-Count',
        'Public-Key-Pins',
        'X-Token-Count',
        'X-Rate-Limit-Remaining-Tokens',
        'x-ratelimit-limit-tokens',
        'X-OAuth-Scopes',
        'Sec-WebSocket-Key',
    ]) {
        expect(withholdsHeader(name), name).toBe(false);
    }
    expect(carriesCredential('x-gitlab-token')).toBe(false);
});

test('of an authorization no more is shown than a scheme that is known', () => {
    const named = Secret.named('KEY', 'hunter2');
    for (const [value, want] of [
        [SecretText.of(''), ''],
        [SecretText.of('Bearer '), 'Bearer '],
        [SecretText.of('hawk id="given"'), 'hawk [REDACTED]'],
        [SecretText.of('hunter2 '), '[REDACTED]'],
        [SecretText.of('Bearer'), '[REDACTED]'],
        [SecretText.of('').andSecret(named), '[REDACTED:KEY]'],
        [SecretText.of('Other ').andSecret(named), '[REDACTED]'],
    ] as const) {
        expect(shownHeader('Authorization', value)).toBe(want);
        expect(shownHeader('x_original_authorization', value)).toBe(want);
    }
});

test('a title of a link that is not text is withheld', () => {
    const link = SecretText.of("</y>; title*=UTF-8''%ff; rel=next");
    expect(shownHeader('Link', link)).toBe('</y>; title*=[REDACTED]; rel=next');
});
