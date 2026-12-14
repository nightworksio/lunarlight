import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { Secret } from '@nightworksio/lunarlight-secret';

import { Authorization } from '../src/index.ts';

test('a parameter is found in any case, and nothing is shown', () => {
    const read = Authorization.parse('Digest username="ana", response="s3cr3t"');
    expect(read?.parameter('RESPONSE')?.expose()).toBe('s3cr3t');
    expect(read?.parameter('nonce')).toBeUndefined();
    expect(read?.token68()).toBeUndefined();
    expect(read?.is('DIGEST')).toBe(true);
    expect(JSON.stringify(read)).not.toContain('s3cr3t');
    expect(inspect(read, { customInspect: false, showHidden: true })).not.toContain('s3cr3t');
    expect(Authorization.parse(`Bearer ${'a'.repeat(Authorization.MOST_BYTES)}`)).toBeUndefined();
    expect(Authorization.parse('Bearer abc')?.basic()).toBeUndefined();
});

test('basic credentials are written as RFC 7617 writes them, or not at all', () => {
    const written = (user: string, password: string): string | undefined =>
        Authorization.basicHeader(user, Secret.of(password))?.expose();
    expect(written('Aladdin', 'open sesame')).toBe('Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ==');
    expect(written('test', '123\u00a3')).toBe('Basic dGVzdDoxMjPCow==');
    expect(written('\u0085', 'x')).toBe('Basic woU6eA==');
    for (const [user, password] of [
        ['a:b', 'c'],
        ['a\nb', 'c'],
        ['a', 'b\rc'],
        ['a', '\u007f'],
    ] as const) {
        expect(written(user, password)).toBeUndefined();
    }
    const named = Authorization.basicHeader('token', Secret.named('REGISTRY_TOKEN', 'hunter2'));
    expect(named?.redacted()).toBe('Basic [REDACTED:REGISTRY_TOKEN]');
    expect(`${String(named)} ${JSON.stringify(named)} ${inspect(named)}`).not.toContain('hunter2');
    expect(
        Authorization.parse(named?.expose() ?? '')
            ?.basic()
            ?.map((part) => part.expose()),
    ).toEqual(['token', 'hunter2']);
});

test('credentials are spaced as RFC 9110 lets them be, and nothing else stands between them', () => {
    const parameters = (value: string) => {
        const read = Authorization.parse(value);
        return read === undefined ? undefined : read.parameter('a')?.expose();
    };
    expect(Authorization.parse('Basic,a=b')).toBeUndefined();
    expect(parameters('Digest ,a=b')).toBe('b');
    expect(parameters('Digest a =b')).toBe('b');
    expect(parameters('Digest a= b')).toBe('b');
    expect(parameters('Digest a=b ,c=d')).toBe('b');
});

test('a Basic user may be empty, and a pair with no `:` is none', () => {
    const basic = (pair: string) =>
        Authorization.parse(`Basic ${btoa(pair)}`)
            ?.basic()
            ?.map((part) => part.expose());
    expect(basic(':pass')).toEqual(['', 'pass']);
    expect(basic('user:')).toEqual(['user', '']);
    expect(basic('user')).toBeUndefined();
});
