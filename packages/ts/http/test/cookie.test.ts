import { inspect } from 'node:util';

import { Secret } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { CookieError, SetCookie, cookieHeader, cookiesSetBy } from '../src/index.ts';

test('a cookie is written with its value held, and reads back', () => {
    const cookie = SetCookie.new('SID', Secret.of('31d4'))
        .expires(1_623_233_894)
        .maxAge(3600)
        .domain('Example.com')
        .path('/docs')
        .secure()
        .httpOnly()
        .sameSite('Strict');
    const written = (value: string) =>
        `SID=${value}; Expires=Wed, 09 Jun 2021 10:18:14 GMT; Max-Age=3600; Domain=example.com; Path=/docs; Secure; HttpOnly; SameSite=Strict`;
    expect(cookie.header().expose()).toBe(written('31d4'));
    expect(String(cookie.header())).toBe(written('[REDACTED]'));
    const read = SetCookie.parse(cookie.header().expose());
    expect([
        read?.name(),
        read?.value().expose(),
        read?.expiresAt(),
        read?.maxAgeSeconds(),
        read?.domainNamed(),
        read?.pathNamed(),
        read?.isSecure(),
        read?.isHttpOnly(),
        read?.sameSiteNamed(),
    ]).toEqual(['SID', '31d4', 1_623_233_894, 3600, 'example.com', '/docs', true, true, 'Strict']);
    expect(SetCookie.new('a', Secret.of('b')).maxAge(-5).maxAgeSeconds()).toBe(0);
});

test('neither a cookie nor an error shows a value', () => {
    const cookie = SetCookie.parse('SID=s3cr3t; Path=/');
    expect(JSON.stringify(cookie)).not.toContain('s3cr3t');
    expect(inspect(cookie, { customInspect: false, showHidden: true })).not.toContain('s3cr3t');
    expect(() => SetCookie.new('a', Secret.of('s3 cr3t'))).toThrow(new CookieError('value'));
    expect(new CookieError('value').message).not.toContain('s3');
    expect(new CookieError('name').message).toBe("a cookie's name is a token");
    expect(new CookieError('attribute').message).toMatch(/^a cookie's domain/);
});

test('a domain or a path that would not read back is refused', () => {
    const cookie = SetCookie.new('a', Secret.of('b'));
    for (const domain of ['', 'a b', 'a/b']) {
        expect(() => cookie.domain(domain)).toThrow(expect.objectContaining({ kind: 'attribute' }));
    }
    for (const path of ['', 'docs', '/a;b', '/a\u007f', '/a\u0085']) {
        expect(() => cookie.path(path)).toThrow(expect.objectContaining({ kind: 'attribute' }));
    }
});

test('a response reads every cookie it sets, and a header is written with its values held', () => {
    const response = {
        status: 200,
        headers: [
            ['Set-Cookie', 'a=1; Path=/'],
            ['Content-Type', 'text/plain'],
            ['set-cookie', 'no cookie'],
            ['SET-COOKIE', 'b=2'],
        ] as const,
        body: '',
    };
    expect(cookiesSetBy(response).map((one) => one.name())).toEqual(['a', 'b']);
    const header = cookieHeader([
        ['SID', Secret.of('31d4')],
        ['lang', Secret.of('en')],
    ]);
    expect(header.expose()).toBe('SID=31d4; lang=en');
    expect(String(header)).toBe('SID=[REDACTED]; lang=[REDACTED]');
});

test('a written cookie takes only what it can write, and drops a domain dot as a read one does', () => {
    const cookie = SetCookie.new('a', Secret.of('b'));
    expect(cookie.domain('.Example.com').domainNamed()).toBe('example.com');
    expect(() => cookie.domain('.')).toThrow(new CookieError('attribute'));
    for (const at of [1e13, -1e12, 1.5, Number.NaN]) {
        expect(() => cookie.expires(at)).toThrow(RangeError);
    }
    expect(cookie.expires(253_402_207_200).expiresAt()).toBe(253_402_207_200);
    for (const seconds of [1.5, Number.NaN, 4_294_967_296]) {
        expect(() => cookie.maxAge(seconds)).toThrow(RangeError);
    }
    expect(cookie.maxAge(4_294_967_295).maxAgeSeconds()).toBe(4_294_967_295);
});

test('a path or a same-site that cannot be read is the default, in the place of the one before', () => {
    const read = SetCookie.parse('a=b; Path=/x; Path=y; SameSite=Strict; SameSite=never');
    expect([read?.pathNamed(), read?.sameSiteNamed()]).toEqual([undefined, undefined]);
});
