import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';

import {
    ADDRESS_HEADERS,
    CREDENTIAL_HEADERS,
    MOST_MARKER_CHARS,
    WITHHELD_HEADERS,
    carriesCredential,
    credentialsOf,
    isMarker,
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
        HEADERS: [...CREDENTIAL_HEADERS],
        NAMED: [...WITHHELD_HEADERS],
    }).toEqual(tables('http')['WITHHELD']);
});

test('a header withholds what its name says is a credential', () => {
    for (const name of [
        'X-Gitlab-Token',
        'x_shopify_access_token',
        'Token',
        'X-Gotify-Key',
        'X-Pass',
        'Cookie',
    ]) {
        expect(withholdsHeader(name), name).toBe(true);
    }
    for (const name of ['Idempotency-Key', 'X-Tokens', 'X-Bypass', 'X-Token-Count']) {
        expect(withholdsHeader(name), name).toBe(false);
    }
    expect(carriesCredential('x-gitlab-token')).toBe(false);
});
