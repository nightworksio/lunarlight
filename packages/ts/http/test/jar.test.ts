import { inspect } from 'node:util';

import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { Secret } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { JAR_PER_KEY, JAR_TOTAL, Jar, JarError, type JarKind, SetCookie } from '../src/index.ts';

const LOGIN = 'http://127.0.0.1:8080/api/v2/auth/login';
const QUEUE = 'http://127.0.0.1:8080/api/v2/torrents/info';
const OTHER = 'http://127.0.0.1:9696/api/v1/indexer';

const clock = (): StoppedClock => new StoppedClock(new Date(1_700_000_000_000));

function cookie(text: string): SetCookie {
    const read = SetCookie.parse(text);
    if (read === undefined) {
        throw new TypeError(`${text} is no cookie`);
    }
    return read;
}

function refused(jar: Jar, url: string, text: string): JarKind | undefined {
    try {
        jar.set(url, cookie(text));
        return undefined;
    } catch (error) {
        return (error as JarError).kind;
    }
}

const sent = (jar: Jar, url: string): string | undefined => jar.header(url)?.expose();

const answered = (...cookies: string[]) => ({
    status: 200,
    headers: cookies.map((set) => ['Set-Cookie', set] as const),
    body: '',
});

test('a cookie set by one service is never sent to another, and comes back to its own', () => {
    const jar = new Jar(clock());
    expect(jar.keptBy()).toBe('origin');
    expect(jar.store(LOGIN, answered('SID=a-session-token; path=/'))).toEqual([]);
    expect(sent(jar, OTHER)).toBeUndefined();
    expect(sent(jar, 'https://127.0.0.1:8080/')).toBeUndefined();
    expect(sent(jar, QUEUE)).toBe('SID=a-session-token');
    expect(String(jar.header(QUEUE))).toBe('SID=[REDACTED]');
});

test('by host a cookie goes to every port, both schemes and, by its domain, the hosts under it', () => {
    const jar = new Jar(clock()).scope('host');
    expect(jar.keptBy()).toBe('host');
    jar.store(LOGIN, answered('SID=a; path=/'));
    expect(sent(jar, OTHER)).toBe('SID=a');
    expect(sent(jar, 'https://127.0.0.1/')).toBe('SID=a');
    expect(refused(jar, 'https://api.example.com/', 'w=1; Domain=.Example.com')).toBeUndefined();
    expect(sent(jar, 'https://www.example.com/')).toBe('w=1');
    expect(sent(jar, 'https://notexample.com/')).toBeUndefined();
    jar.set('https://example.com/', cookie('w=2'));
    expect(jar.len()).toBe(3);
    expect(sent(jar, 'https://example.com/')).toBe('w=1; w=2');
    expect(sent(jar, 'https://www.example.com/')).toBe('w=1');
    const origin = new Jar(clock());
    expect(refused(origin, 'https://api.example.com/', 'w=1; Domain=example.com')).toBeUndefined();
    expect(sent(origin, 'https://www.example.com/')).toBeUndefined();
    expect(sent(origin, 'https://api.example.com/')).toBe('w=1');
});

test('a domain the host is not within, a public suffix or an address under another is refused', () => {
    const set = 'https://api.example.co.uk/';
    for (const scope of ['origin', 'host'] as const) {
        const jar = new Jar(clock()).scope(scope).publicSuffixes(['.CO.uk']);
        expect(
            jar.store(
                set,
                answered('a=1; Domain=other.example', 'b=1; Domain=co.uk', 'c=1; Domain=uk'),
            ),
        ).toEqual([
            new JarError('domain'),
            new JarError('public_suffix'),
            new JarError('public_suffix'),
        ]);
        expect(refused(jar, set, 'a=1; Domain=example.co.uk')).toBeUndefined();
        expect(jar.len()).toBe(1);
    }
    const host = new Jar(clock()).scope('host');
    expect(refused(host, 'http://localhost/', 'a=1; Domain=localhost.')).toBe('public_suffix');
    expect(refused(host, 'http://localhost/', 'a=1; Domain=localhost')).toBeUndefined();
    expect(sent(host, 'http://a.localhost/')).toBeUndefined();
    expect(refused(host, 'http://10.0.0.1/', 'b=1; Domain=0.0.1')).toBe('domain');
    expect(refused(host, 'http://a.0x7f/', 'b=1; Domain=0x7f')).toBe('public_suffix');
    expect(refused(host, 'http://[::1]/', 'b=1; Domain=1]')).toBe('public_suffix');
    expect(refused(host, 'http://b.a.example./', 'b=1; Domain=a.example.')).toBeUndefined();
});

test('secure, same-site and the prefixes hold what they promise', () => {
    const jar = new Jar(clock()).scope('host');
    expect(refused(jar, 'http://a.example/', 's=1; Secure')).toBe('secure');
    expect(refused(jar, 'https://a.example/', 's=1; Secure')).toBeUndefined();
    expect(sent(jar, 'http://a.example/')).toBeUndefined();
    expect(refused(jar, 'http://a.example/x', 's=2; Path=/x')).toBe('overwrite');
    expect(refused(jar, 'http://b.example/', 's=2')).toBeUndefined();
    expect(refused(jar, 'https://a.example/', 'n=1; SameSite=None')).toBe('same_site');
    expect(refused(jar, 'https://a.example/', '__Secure-a=1')).toBe('prefix');
    expect(refused(jar, 'https://a.example/', '__Host-a=1; Secure; Path=/; Domain=a.example')).toBe(
        'prefix',
    );
    expect(refused(jar, 'https://a.example/', '__Host-a=1; Secure; Path=/')).toBeUndefined();
    const origin = new Jar(clock());
    expect(refused(origin, 'https://a.example/', 's=1; Secure')).toBeUndefined();
    expect(refused(origin, 'http://a.example/', 's=2')).toBeUndefined();
});

test('a Set-Cookie that is no cookie is not kept', () => {
    const jar = new Jar(clock()).scope('host');
    const answer = answered('a=1; Domain=..example', 'b=2; Domain=. a.example', 'c=3');
    expect(jar.store('https://a.example/', answer)).toEqual([]);
    expect(jar.len()).toBe(1);
    expect(sent(jar, 'https://b.a.example/')).toBeUndefined();
    expect(sent(jar, 'https://a.example/')).toBe('c=3');
});

test('a control character, a long cookie or a URL that is no http one is refused', () => {
    const jar = new Jar(clock());
    // A cookie read holds none, so the path a URL gives one is all that can.
    expect(refused(jar, 'https://a.example/\u0001/x', 'a=1')).toBe('character');
    expect(refused(jar, 'https://a.example/\u007f/x', 'a=1')).toBe('character');
    expect(refused(jar, 'https://a.example/\u0001/x', 'a=1; Path=/')).toBeUndefined();
    expect(refused(jar, 'https://a.example/\t/é/x', 'b=1')).toBeUndefined();
    expect(refused(jar, 'https://a.example/', 'c=1\t2é')).toBeUndefined();
    for (const text of ['a=1\u0001', 'a=1; Path=/\u007f', 'a=1; Domain=a\u0000.example']) {
        expect(SetCookie.parse(text)).toBeUndefined();
    }
    expect(sent(jar, 'https://a.example/')).toBe('a=1; c=1\t2é');
    const long = SetCookie.new('a', Secret.of('v'.repeat(4096)));
    expect(() => {
        jar.set('https://a.example/', long);
    }).toThrow(new JarError('too_long'));
    expect(refused(jar, 'ftp://a.example/', 'a=1')).toBe('url');
    expect(refused(jar, 'https://:443/', 'a=1')).toBe('url');
    expect(jar.header('mailto:a@a.example')).toBeUndefined();
    expect(new JarError('prefix').message).toContain('__Host-');
});

test('a path holds itself and what is below it, the longest first', () => {
    const jar = new Jar(clock());
    const url = 'https://a.example/docs/web/page';
    jar.set(url, cookie('deep=1'));
    jar.set(url, cookie('root=1; Path=/'));
    jar.set(url, cookie('slash=1; Path=/docs/'));
    expect(sent(jar, 'https://a.example/docs/web/x')).toBe('deep=1; slash=1; root=1');
    expect(sent(jar, 'https://a.example/docs/webby')).toBe('slash=1; root=1');
    expect(sent(jar, 'https://a.example')).toBe('root=1');
    jar.set('https://a.example', cookie('top=1'));
    expect(sent(jar, 'https://a.example/x')).toBe('root=1; top=1');
});

test('a cookie lives as its max-age or its expires says, held to 400 days', () => {
    const time = clock();
    const jar = new Jar(time);
    const url = 'https://a.example/';
    jar.set(url, cookie('m=1; Max-Age=10; Expires=Wed, 09 Jun 2100 10:18:14 GMT'));
    jar.set(url, cookie('far=1; Expires=Wed, 09 Jun 2100 10:18:14 GMT'));
    jar.set(url, cookie('s=1'));
    time.advance(9_000);
    expect(sent(jar, url)).toBe('m=1; far=1; s=1');
    time.advance(1_000);
    expect(sent(jar, url)).toBe('far=1; s=1');
    time.advance(400 * 86_400_000 - 10_000);
    expect(sent(jar, url)).toBe('s=1');
    jar.set(url, cookie('s=; Max-Age=0'));
    expect(jar.isEmpty()).toBe(true);
    const last = new Jar(new StoppedClock(new Date(253_402_207_200_000)));
    last.set(url, cookie('a=1; Max-Age=5'));
    expect(last.len()).toBe(1);
});

test('past its limits the cookie used longest ago goes, and of two used at once the one made first', () => {
    const jar = new Jar(clock()).limits(2, 3);
    const a = 'https://a.example/';
    const b = 'https://b.example/';
    jar.set(a, cookie('one=1'));
    jar.set(a, cookie('two=1'));
    sent(jar, a);
    jar.set(a, cookie('three=1'));
    expect(sent(jar, a)).toBe('two=1; three=1');
    jar.set(a, cookie('two=2'));
    expect(sent(jar, a)).toBe('two=2; three=1');
    jar.set(b, cookie('four=1'));
    jar.set(b, cookie('five=1'));
    expect(sent(jar, a)).toBe('three=1');
    expect(jar.len()).toBe(3);
    expect(jar.isEmpty()).toBe(false);
    jar.clear();
    expect(jar.isEmpty()).toBe(true);
    expect([JAR_PER_KEY, JAR_TOTAL]).toEqual([50, 3000]);
});

test('nothing it says shows a name or a value', () => {
    const jar = new Jar(clock());
    jar.set('https://a.example/', cookie('session-of-alice=s3cr3t'));
    const shown = `${JSON.stringify(jar)} ${inspect(jar, { customInspect: false, showHidden: true })}`;
    expect(shown).not.toContain('alice');
    expect(shown).not.toContain('s3cr3t');
});

test('a jar holds a whole number of cookies above 0, and any max-age to 400 days', () => {
    for (const [perKey, total] of [
        [50, -1],
        [Number.NaN, Number.NaN],
        [0.5, 10],
        [0, 10],
    ] as const) {
        expect(() => new Jar(clock()).limits(perKey, total)).toThrow(RangeError);
    }
    const time = clock();
    const jar = new Jar(time);
    jar.set('https://a.example/', SetCookie.new('w', Secret.of('1')).maxAge(4_294_967_295));
    time.advance(400 * 86_400_000 - 1);
    expect(jar.len()).toBe(1);
    time.advance(1);
    expect(jar.len()).toBe(0);
});

test('a refusal says why in a sentence of its own', () => {
    const kinds = [
        'url',
        'character',
        'too_long',
        'domain',
        'public_suffix',
        'secure',
        'overwrite',
        'same_site',
        'prefix',
    ] as const;
    expect(kinds.map((kind) => new JarError(kind).message)).toEqual([
        'a cookie is kept for an `http` or `https` URL with a host',
        'a cookie holds no control character',
        "a cookie's name and value are 4096 bytes at most together",
        "a cookie's domain is one the host that set it is within",
        "a cookie's domain is no public suffix",
        'a secure cookie is set over `https`',
        'plain `http` sets no cookie beside a secure one of its name',
        'a cookie sent from every site is secure',
        'a `__Secure-` cookie is secure, and a `__Host-` one secure, with no domain and the path `/`',
    ]);
    expect(new JarError('url').name).toBe('JarError');
    expect(() => new Jar(clock()).limits(0, 1)).toThrow(
        new RangeError('a jar holds a whole number of cookies above 0'),
    );
});

test('a control character in the path a URL gives a cookie is refused in host scope too', () => {
    const jar = new Jar(clock()).scope('host');
    expect(refused(jar, 'https://a.example/\u0001/x', 'a=1')).toBe('character');
    expect(refused(jar, 'https://a.example/\u0001/x', 'a=1; Domain=a.example')).toBe('character');
    expect(refused(jar, 'https://a.example/', 'a=1; Domain=a.example')).toBeUndefined();
});

test('a name and a value of 4096 bytes together are kept', () => {
    const jar = new Jar(clock());
    jar.set('https://a.example/', SetCookie.new('a', Secret.of('x'.repeat(4095))));
    expect(jar.len()).toBe(1);
    expect(() => {
        jar.set('https://a.example/', SetCookie.new('a', Secret.of('x'.repeat(4096))));
    }).toThrow(new JarError('too_long'));
});

test('a cookie set over https takes the place of a secure one of its name', () => {
    const jar = new Jar(clock()).scope('host');
    jar.set('https://a.example/', cookie('a=1; Secure'));
    expect(refused(jar, 'https://a.example/', 'a=2')).toBeUndefined();
    expect(sent(jar, 'https://a.example/')).toBe('a=2');
});

test('of the cookies used longest ago the one made first goes, wherever it is held', () => {
    const jar = new Jar(clock()).limits(2, 10);
    const a = 'https://a.example/';
    jar.set(a, cookie('y=1'));
    jar.set(a, cookie('x=1'));
    jar.set(a, cookie('y=2'));
    jar.set(a, cookie('z=1'));
    expect(sent(jar, a)).toBe('y=2; z=1');
});

test('a host is an address by its last label or its brackets alone', () => {
    const jar = new Jar(clock()).scope('host');
    expect(refused(jar, 'https://x.a.1b/', 'a=1; Domain=a.1b')).toBeUndefined();
    expect(refused(jar, 'https://1a.b.example./', 'a=1; Domain=b.example.')).toBeUndefined();
    expect(refused(jar, 'https://[::ffff:1.2.3.4]/', 'a=1; Domain=3.4]')).toBe('domain');
});

test('a cookie let go is the one of its name, domain and path, whatever its value', () => {
    const jar = new Jar(clock()).scope('host');
    jar.set(LOGIN, cookie('SID=one'));
    jar.set(LOGIN, cookie('SID=two; Path=/'));
    jar.set(LOGIN, cookie('lang=nl'));
    jar.letGo(LOGIN, cookie('SID=renewed'));
    expect(sent(jar, LOGIN)).toBe('lang=nl; SID=two');
    // Where the jar would refuse the cookie, it holds none of it to let go.
    jar.letGo('ftp://127.0.0.1/', cookie('SID=two; Path=/'));
    jar.letGo(LOGIN, cookie('SID=two; Path=/; Domain=other.example'));
    expect(jar.len()).toBe(2);
});

test('a plain cookie beside a secure one of its name is let go all the same', () => {
    const jar = new Jar(clock()).scope('host');
    jar.set('http://api.example/api/login', cookie('SID=plain'));
    jar.set('https://api.example/', cookie('SID=secure; Secure'));
    // Taking it away as a server would is refused here, as RFC 6265bis has plain `http` leave a
    // cookie beside a secure one alone.
    expect(refused(jar, 'http://api.example/api/login', 'SID=plain; Max-Age=0')).toBe('overwrite');
    jar.letGo('http://api.example/api/login', cookie('SID=plain'));
    expect(sent(jar, 'http://api.example/api/x')).toBeUndefined();
    expect(jar.len()).toBe(1);
});
