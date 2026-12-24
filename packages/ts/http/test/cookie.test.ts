import { inspect } from 'node:util';

import { Secret } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import {
    CookieError,
    EARLIEST_TIMESTAMP,
    MOST_MAX_AGE,
    SetCookie,
    cookieHeader,
    cookiesOf,
    cookiesSetBy,
} from '../src/index.ts';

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

test('a domain of a dot alone is no domain, in the place of the one before', () => {
    const domain = (text: string): string | undefined => SetCookie.parse(text)?.domainNamed();
    expect(domain('a=b; Domain=.Example.COM')).toBe('example.com');
    expect(SetCookie.parse('a=b; Domain=.')).toBeDefined();
    expect(domain('a=b; Domain=.')).toBeUndefined();
    expect(domain('a=b; Domain=a.example; Domain=.')).toBeUndefined();
    expect(domain('a=b; Domain=.Shop.Example; Domain=. \t ;')).toBeUndefined();
    // An empty one is read past, and the one before it holds.
    expect(domain('a=b; Domain=a.example; Domain=')).toBe('a.example');
    expect(domain('a=b; Domain=.; Domain=A.example')).toBe('a.example');
    expect(SetCookie.parse('a=b; Domain=x; Domain=.')?.header().expose()).toBe('a=b');
});

test('a domain no host is within makes the text no cookie, where it is the one that holds', () => {
    // One `.` is taken off and no more, and what is left reads back as another domain where it
    // starts with a `.` or a blank.
    const refused = [
        'a=b; Domain=..Example',
        'a=b; Domain=..',
        'a=b; Domain=...',
        'a=b; Domain=. x',
        'a=b; Domain=.\tx',
        'a=b; Domain=b.example; Domain=..a',
        'a=b; Domain=..a; Domain=',
        'a=b; Domain=..a; Path=/; Secure',
    ];
    expect(refused.map((text) => SetCookie.parse(text))).toEqual(refused.map(() => undefined));
    // The last is the one that holds, so one before it is not judged.
    const domain = (text: string): string | null | undefined => {
        const read = SetCookie.parse(text);
        return read === undefined ? undefined : (read.domainNamed() ?? null);
    };
    expect(domain('a=b; Domain=..a; Domain=b.example')).toBe('b.example');
    expect(domain('a=b; Domain=..a; Domain=.')).toBeNull();
    expect(domain('a=b; Domain=. x; Domain=.x')).toBe('x');
    // A `.` or a blank past the first character is kept.
    expect(domain('a=b; Domain=a..b')).toBe('a..b');
    expect(domain('a=b; Domain=a b.')).toBe('a b.');
    const cookie = SetCookie.new('a', Secret.of('b'));
    expect(cookie.domain('a..b').domainNamed()).toBe('a..b');
    for (const written of ['..', '..example', '...']) {
        expect(() => cookie.domain(written)).toThrow(new CookieError('attribute'));
    }
});

test('what is read is read the same from what it writes', () => {
    const texts = [
        'a=b',
        ' a b = "1, 2" ; Domain=.A_b.Example ; Path=/x y ; Secure ; HttpOnly ; SameSite=none',
        'a==; Expires=Wed, 09 Jun 2021 10:18:14 GMT; Max-Age=-1; Path=x',
        'a=b; Max-Age=99999999999; Domain=.; Path=/; SameSite=Lax; Other',
        'a=\t1\t2\t; Domain=a..b.; Path=/é\tx',
        'a=b; Domain=xn--caf-dma.example; Max-Age=0',
        'a=b; Domain=É.example',
    ];
    const held = (read: SetCookie | undefined): unknown => [
        read?.name(),
        read?.value().expose(),
        read?.expiresAt(),
        read?.maxAgeSeconds(),
        read?.domainNamed(),
        read?.pathNamed(),
        read?.isSecure(),
        read?.isHttpOnly(),
        read?.sameSiteNamed(),
    ];
    for (const text of texts) {
        const read = SetCookie.parse(text);
        expect(read).toBeDefined();
        expect(held(SetCookie.parse(read?.header().expose() ?? ''))).toEqual(held(read));
    }
    expect(
        SetCookie.parse(texts[1] ?? '')
            ?.header()
            .expose(),
    ).toBe('a b="1, 2"; Domain=a_b.example; Path=/x y; Secure; HttpOnly; SameSite=None');
});

test('a text with a control character is no cookie, wherever it stands', () => {
    const codes = [...Array.from({ length: 0x20 }, (_, code) => code), 0x7f];
    const controls = codes.filter((code) => code !== 9).map((code) => String.fromCodePoint(code));
    expect(controls).toHaveLength(32);
    for (const control of controls) {
        const texts = [
            `a${control}c=b`,
            `a=b${control}c`,
            `a=b; Domain=a${control}.example`,
            `a=b; Path=/x${control}y`,
            `a=b; Expires=Wed, 09 Jun 2021 10:18:14 GMT${control}`,
            `a=b; Other=${control}`,
            `a=b;${control}`,
            `${control}a=b`,
        ];
        expect(texts.map((text) => SetCookie.parse(text))).toEqual(texts.map(() => undefined));
    }
    // A tab is none of them, and the first character past them is kept.
    const value = (text: string): string | undefined => SetCookie.parse(text)?.value().expose();
    expect(['a=1\t2', 'a=1 2', 'a=~', 'a=\u0080', 'a=\uffff', 'a=😀'].map(value)).toEqual([
        '1\t2',
        '1 2',
        '~',
        '\u0080',
        '\uffff',
        '😀',
    ]);
});

test('what is read is written as one line, and made again where a server writes it', () => {
    // What a server may not write and a user agent reads all the same is kept as written.
    const text = 'a b="1, 2\\é\t3"; Domain=a_b.example; Path=/x\ty';
    const lenient = SetCookie.parse(text);
    expect([lenient?.name(), lenient?.domainNamed(), lenient?.pathNamed()]).toEqual([
        'a b',
        'a_b.example',
        '/x\ty',
    ]);
    expect(lenient?.header().expose()).toBe(text);
    // What a server may write is made again through the builder, the same.
    const strict = SetCookie.parse('SID=31d4; Max-Age=60; Domain=.A.example; Path=/docs; Secure');
    const made = SetCookie.new('SID', Secret.of('31d4'))
        .maxAge(60)
        .domain(strict?.domainNamed() ?? '')
        .path(strict?.pathNamed() ?? '')
        .secure();
    expect(made.header().expose()).toBe(
        'SID=31d4; Max-Age=60; Domain=a.example; Path=/docs; Secure',
    );
    expect(strict?.header().expose()).toBe(made.header().expose());
});

test('a cookie refused says why, and a moment or a lifetime past what Rust holds is refused', () => {
    const named = new CookieError('name');
    expect([named.name, named.message]).toEqual(['CookieError', "a cookie's name is a token"]);
    expect(new CookieError('value').message).toBe(
        'a cookie\'s value is printable ASCII without a space, `"`, `,`, `;` or `\\`',
    );
    const cookie = SetCookie.new('a', Secret.of('b'));
    expect(cookie.expires(EARLIEST_TIMESTAMP).expiresAt()).toBe(EARLIEST_TIMESTAMP);
    expect(() => cookie.expires(EARLIEST_TIMESTAMP - 1)).toThrow(
        new RangeError('a cookie expires at a whole second the Rust crate holds'),
    );
    expect(() => cookie.maxAge(2 ** 32)).toThrow(
        new RangeError('a cookie lives a whole number of seconds that 32 bits hold'),
    );
});

test('an attribute with no value is read as one with an empty value', () => {
    const read = SetCookie.parse('a=b; Domain; Max-Age=00000000000000000000000000000000000060');
    expect([read?.domainNamed(), read?.maxAgeSeconds()]).toEqual([undefined, 60]);
    expect(SetCookie.parse(`a=b; Max-Age=${'9'.repeat(400)}`)?.maxAgeSeconds()).toBe(MOST_MAX_AGE);
    expect(SetCookie.parse('=b')).toBeUndefined();
    expect(SetCookie.parse(' =b')).toBeUndefined();
    expect(cookiesOf(' =1; a; b=2').map(([name]) => name)).toEqual(['b']);
});
