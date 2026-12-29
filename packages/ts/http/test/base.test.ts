// The cases of the Rust crate's own tests of a base, answered the same.
import { expect, test } from 'vitest';

import {
    AuthorityError,
    Base,
    BaseError,
    type BaseFault,
    type Plain,
    graphqlEndpoint,
    hasLogin,
    hostAndPort,
    LED,
    led,
    originOf,
    split,
    withoutLogin,
} from '../src/index.ts';

function fault(text: string, plain: Plain = 'refused'): BaseFault | undefined {
    try {
        Base.new(text, plain);
        return undefined;
    } catch (refused) {
        if (refused instanceof BaseError) {
            return refused.kind;
        }
        throw refused;
    }
}

const PLAINS: readonly Plain[] = ['refused', 'loopback', 'allowed'];

test('https is a base wherever it points', () => {
    for (const text of [
        'https://api.example',
        'https://api.example/',
        'https://Git.Example:443/api/v4/',
        'https://[::1]:8443/x',
        'https://10.0.0.1',
    ]) {
        for (const plain of PLAINS) {
            const base = Base.new(text, plain);
            expect(String(base)).toBe(text);
            expect(base.asStr()).toBe(text);
            expect(base.isPlain()).toBe(false);
        }
    }
});

test('plain http goes only where it is allowed', () => {
    const loopback = [
        'http://localhost:8080/realms/test',
        'http://LOCALHOST/token',
        'http://127.0.0.1/token',
        'http://[::1]:9000/token',
    ];
    const elsewhere = [
        'http://server.example.com/token',
        'http://localhost.example.com/token',
        'http://127.0.0.2/token',
        'http://keycloak:8080/realms/test',
    ];
    for (const text of loopback) {
        expect(fault(text, 'refused')).toBe('plain');
        expect(Base.new(text, 'loopback').isPlain()).toBe(true);
        expect(fault(text, 'allowed')).toBeUndefined();
    }
    for (const text of elsewhere) {
        expect(fault(text, 'refused')).toBe('plain');
        expect(fault(text, 'loopback')).toBe('plain');
        expect(fault(text, 'allowed')).toBeUndefined();
    }
    expect(fault('http://localhost')).toBe('plain');
});

test('each fault is named', () => {
    for (const [text, expected] of [
        ['https://api.example/a b', 'character'],
        ['https://bücher.example', 'host_not_ascii'],
        ['https://server.bücher.example', 'host_not_ascii'],
        ['https://bücher.example:8443/a b', 'host_not_ascii'],
        ['https://user:pass@bücher.example/', 'host_not_ascii'],
        ['https://bücher@api.example', 'character'],
        ['https://bücher:pass@api.example', 'character'],
        ['https://api.example:\uff18\uff10', 'character'],
        ['https://api.example/bücher', 'character'],
        ['https://api.example?q=bücher', 'character'],
        ['bücher.example', 'character'],
        ['https://api.example/\x7f', 'character'],
        ['', 'scheme'],
        ['ftp://api.example', 'scheme'],
        ['HTTPS://api.example', 'scheme'],
        ['https:/api.example', 'scheme'],
        ['api.example/v1', 'scheme'],
        ['https://user@api.example', 'login'],
        ['https://:pass@api.example', 'login'],
        ['http://user:pass@localhost', 'login'],
        ['https://', 'host'],
        ['https:///v1', 'host'],
        ['https://[]/v1', 'host'],
        ['https://[::1', 'host'],
        ['https://[::1]x', 'host'],
        ['https://api.example:', 'host'],
        ['https://api.example:80a', 'host'],
        ['https://api.example/?tenant=a', 'query'],
        ['https://api.example/#top', 'fragment'],
        ['https://api.example/?a#top', 'fragment'],
    ] as const) {
        expect(fault(text, 'allowed'), text).toBe(expected);
    }
});

test('an endpoint keeps its query', () => {
    const endpoint = Base.endpoint('http://localhost:8080/token?tenant=a', 'loopback');
    expect(endpoint.query()).toBe('tenant=a');
    expect(endpoint.path()).toBe('/token');
    expect(endpoint.isOrigin()).toBe(false);
    expect(String(Base.endpoint('https://api.example/token?'))).toBe('https://api.example/token?');
    expect(() => Base.endpoint('https://api.example/token?a#b')).toThrow(
        expect.objectContaining({ kind: 'fragment' }),
    );
});

test('a base is an origin where it has no path', () => {
    expect(Base.new('https://registry.example').isOrigin()).toBe(true);
    expect(Base.new('https://registry.example/').isOrigin()).toBe(true);
    expect(Base.new('https://registry.example/v2').isOrigin()).toBe(false);
    expect(Base.new('https://registry.example/v2').query()).toBeUndefined();
});

test('a URL is below a base of its origin and path', () => {
    const base = Base.new('https://Git.Example:443/api/v4/');
    expect(base.origin()).toBe('https://git.example');
    expect(base.path()).toBe('/api/v4/');
    for (const [url, below] of [
        ['https://git.example/api/v4/projects', true],
        ['https://GIT.example:443/api/v4/projects?page=2', true],
        ['https://user@git.example/api/v4/x', false],
        ['https://user:pass@git.example/api/v4/x', false],
        ['https://git.example/api/v4/', true],
        ['https://git.example/api/v4', false],
        ['https://git.example/api/v40/x', false],
        ['https://git.example/api/x', false],
        ['http://git.example/api/v4/x', false],
        ['https://git.example:8443/api/v4/x', false],
        ['https://other.example/api/v4/x', false],
        ['/api/v4/x', false],
    ] as const) {
        expect(base.holds(url), url).toBe(below);
    }
    const root = Base.new('https://api.github.com');
    expect(root.holds('https://api.github.com/repos')).toBe(true);
    expect(root.holds('https://api.github.com')).toBe(false);
});

test('an origin is written one way', () => {
    for (const [url, origin] of [
        ['HTTPS://Blobs.Example:443/x?y', 'https://blobs.example'],
        ['http://h.example:8080/', 'http://h.example:8080'],
        ['http://h.example:80/', 'http://h.example'],
        ['http://h.example:0080', 'http://h.example'],
        ['https://h.example:000', 'https://h.example:0'],
        ['https://user:pass@h.example/', 'https://h.example'],
        ['https://a@b@h.example/', 'https://h.example'],
        ['https://[::1]:5000/v2/', 'https://[::1]:5000'],
        ['https://İ.example/', undefined],
        ['ftp://h.example/', undefined],
        ['/relative', undefined],
        ['https:no-authority', undefined],
        ['https://:8080', undefined],
        ['https://h.example:x', undefined],
    ] as const) {
        expect(originOf(url), url).toBe(origin);
    }
});

test('an error names its fault and never the text', () => {
    expect(() => Base.new('https://user:hunter2@api.example')).toThrow(new BaseError('login'));
    try {
        Base.new('https://user:hunter2@api.example');
    } catch (refused) {
        expect(refused).toBeInstanceOf(BaseError);
        expect(String(refused)).toBe('BaseError: the URL has a login in it');
        expect(JSON.stringify(refused)).not.toContain('hunter2');
    }
    for (const kind of [
        'character',
        'host_not_ascii',
        'scheme',
        'plain',
        'login',
        'host',
        'query',
        'fragment',
    ] as const) {
        expect(new BaseError(kind).message.startsWith('the URL ')).toBe(true);
        expect(new BaseError(kind).kind).toBe(kind);
    }
    expect(JSON.stringify(Base.endpoint('https://a.example/?token=hunter2'))).toBe('{}');
});

test('a text is parted as RFC 3986 parts one', () => {
    expect(split('https://u@a:1/x?q#f')).toEqual({
        scheme: 'https',
        authority: 'u@a:1',
        path: '/x',
        query: 'q',
        fragment: 'f',
    });
    expect(split(':x/y')).toEqual({
        scheme: undefined,
        authority: undefined,
        path: ':x/y',
        query: undefined,
        fragment: undefined,
    });
    expect(split('//a')).toEqual({
        scheme: undefined,
        authority: 'a',
        path: '',
        query: undefined,
        fragment: undefined,
    });
});

test('a port is 16 bits, with any zeros before it', () => {
    for (const port of ['0', '65535', '065535', '0000000000000000000080', '00']) {
        expect(Base.new(`https://api.example:${port}/v1`, 'refused').path()).toBe('/v1');
    }
    for (const port of ['65536', '99999', '100000', '4294967297', '9'.repeat(40)]) {
        expect(originOf(`https://api.example:${port}/`)).toBeUndefined();
        expect(() => Base.new(`https://api.example:${port}/v1`, 'refused')).toThrow(
            expect.objectContaining({ kind: 'host' }),
        );
    }
});

test('a URL led to shows its origin alone', () => {
    const shown = led('https://blobs.example/a?sig=s3cr3t', LED);
    expect([shown.redacted(), shown.expose()]).toEqual([
        'https://blobs.example[REDACTED:a URL the service led to]',
        'https://blobs.example/a?sig=s3cr3t',
    ]);
    for (const whole of [
        'data:text/plain,x',
        'https://u:p@blobs.example/a',
        'https://Blobs.example/a',
    ]) {
        expect([led(whole, LED).redacted(), led(whole, LED).expose()]).toEqual([
            '[REDACTED:a URL the service led to]',
            whole,
        ]);
    }
    expect(led('https://blobs.example:8443/', LED).redacted()).toBe(
        'https://blobs.example:8443[REDACTED:a URL the service led to]',
    );
    // A caller with a word of its own names the secret so.
    expect(led('https://blobs.example/a', 'a URL the registry led to').redacted()).toBe(
        'https://blobs.example[REDACTED:a URL the registry led to]',
    );
});

test('a URL two readers split apart has no origin', () => {
    for (const url of [
        // A WHATWG reader ends the authority at the `\`, and sends this to `evil.example`.
        'https://evil.example\\@hub.docker.com/v2/x?page=2',
        'https://evil.example\\@hub.docker.com',
        'HTTP://evil.example\\@hub.docker.com/',
        'https://hub.docker.com\\@evil.example/',
        'https://hub.docker.com\\evil/',
        'https://\\evil.example/',
        'https://user:pa\\ss@hub.docker.com/',
        // A tab or a newline is dropped by one reader and kept by the other.
        'https://evil.example\t@hub.docker.com/',
        'https://evil.example\n@hub.docker.com/',
        'https://evil.example\r@hub.docker.com/',
        'https://hub.docker.com\t/v2/',
        'https://hub.docker\n.com/v2/',
        'https://hub.docker.com:44\t3/',
        'https://hub.docker.com /v2/',
        'https://hüb.docker.com/v2/',
        'https://hub.docker.com\u0000/v2/',
        // A host written as a name with a `%` is decoded by one reader.
        'https://evil.example%5C@hub.docker.com%2F/',
        'https://hub%2edocker.com/v2/',
        'https://evil.example%2F@/',
        'https://evil.example%40hub.docker.com/',
        // A character no domain holds, which one reader refuses.
        'https://hub<docker.com/',
        'https://hub>docker.com/',
        'https://hub^docker.com/',
        'https://hub|docker.com/',
        'https://hub[docker.com/',
        'https://hub]docker.com/',
        'https://a[b:80]/',
        // An address in brackets with more than an address's characters.
        'https://[::1%25eth0]/',
        'https://[v1.x]/',
        'https://[::1\\]/',
    ]) {
        expect(originOf(url), JSON.stringify(url)).toBeUndefined();
        expect(led(url, LED).redacted(), JSON.stringify(url)).toBe(
            '[REDACTED:a URL the service led to]',
        );
    }
});

test('a URL two readers split alike keeps its origin', () => {
    for (const [url, origin] of [
        // An `@` in the path, the query or the fragment is no login.
        ['https://hub.docker.com/@evil.example', 'https://hub.docker.com'],
        ['https://hub.docker.com/x\\@evil.example', 'https://hub.docker.com'],
        ['https://hub.docker.com?@evil.example', 'https://hub.docker.com'],
        ['https://hub.docker.com#@evil.example', 'https://hub.docker.com'],
        ['https://evil.example/\\@hub.docker.com', 'https://evil.example'],
        ['https://evil.example?\\@hub.docker.com', 'https://evil.example'],
        // A login, ended by its last `@` in both readings.
        ['https://evil.example@hub.docker.com/', 'https://hub.docker.com'],
        ['https://a@b@hub.docker.com/', 'https://hub.docker.com'],
        ['https://user%5C:p%40ss@hub.docker.com/', 'https://hub.docker.com'],
        ['https://u[s]e^r@hub.docker.com/', 'https://hub.docker.com'],
        // What follows the path is no host, whatever it holds.
        ['https://hub.docker.com/v2/\tx y', 'https://hub.docker.com'],
        ['https://[2001:DB8::1]:8443/', 'https://[2001:db8::1]:8443'],
        ['https://[::ffff:127.0.0.1]/', 'https://[::ffff:127.0.0.1]'],
    ] as const) {
        expect(originOf(url), JSON.stringify(url)).toBe(origin);
    }
});

test('a URL a client sends elsewhere is below no base', () => {
    const base = Base.new('https://hub.docker.com/v2');
    for (const url of [
        'https://evil.example\\@hub.docker.com/v2/x?page=2',
        'https://evil.example\t@hub.docker.com/v2/x',
        'https://hub.docker.com\\@evil.example/v2/x',
        // The same origin, and a path a client sends as another.
        'https://hub.docker.com/v2/../admin',
        'https://hub.docker.com/v2/./x',
        'https://hub.docker.com/v2/..',
        'https://hub.docker.com/v2/%2e%2E/admin',
        'https://hub.docker.com/v2/.%2e/admin',
        'https://hub.docker.com/v2/%2E./admin',
        'https://hub.docker.com/v2/%2e',
        'https://hub.docker.com/v2/x/..\\..\\..\\admin',
        'https://hub.docker.com/v2/.\t./admin',
        'https://hub.docker.com/v2/\n',
        'https://hub.docker.com/v2/r\u00e9po',
        // A login, which a client sends on as a credential of its own; an encoded `\` is a
        // login's to both readers.
        'https://user@hub.docker.com/v2/x',
        'https://evil.example%5C@hub.docker.com/v2/x',
    ]) {
        expect(base.holds(url), JSON.stringify(url)).toBe(false);
    }
    for (const url of [
        'https://hub.docker.com/v2/x?page=2',
        'https://hub.docker.com/v2/x?next=..\\..\\@evil.example',
        'https://hub.docker.com/v2/x#..',
        'https://hub.docker.com/v2/...',
        'https://hub.docker.com/v2/.x/..y',
        'https://hub.docker.com/v2/%2e%2e%2e',
        'https://hub.docker.com/v2/a%2Fb',
    ]) {
        expect(base.holds(url), JSON.stringify(url)).toBe(true);
    }
});

test('a base whose host a client reads otherwise is refused', () => {
    for (const text of [
        'https://hub.docker.com\\evil',
        'https://\\hub.docker.com',
        'https://hub%2edocker.com',
        'https://hub|docker.com/v2',
        'https://[::1%25lo]:5000',
        'https://[fe80::1]x',
    ]) {
        expect(fault(text, 'allowed'), JSON.stringify(text)).toBe('host');
    }
    expect(fault('https://evil.example\\@hub.docker.com', 'allowed')).toBe('login');
    expect(fault('https://[2001:db8::1]:5000/v2')).toBeUndefined();
});

test('an authority is split into its host and port one way, and its error names the part', () => {
    expect(hostAndPort('api.example:0000065535')).toEqual(['api.example', 65_535]);
    expect(hostAndPort('[::1]')).toEqual(['[::1]', undefined]);
    expect(hostAndPort('[::1]:0')).toEqual(['[::1]', 0]);
    for (const [authority, kind] of [
        ['a:b:80', 'port'],
        ['api.example:', 'port'],
        ['[::1]x', 'port'],
        ['[]x', 'port'],
        ['[::1', 'host'],
        ['[]', 'host'],
        [':80', 'host'],
    ] as const) {
        expect(() => hostAndPort(authority), authority).toThrow(
            expect.objectContaining({ name: 'AuthorityError', kind }),
        );
    }
    expect(new AuthorityError('host').message).toBe('the authority has no host that can be read');
    expect(new AuthorityError('port').message).toBe(
        'the authority has a port that is not a number up to 65535',
    );
});

test('a login is found past the controls and spaces a WHATWG reader drops at either end', () => {
    expect(hasLogin('\u0000\u001f https:user@api.example/ \u0001')).toBe(true);
    expect(hasLogin(' \u0007//user@api.example')).toBe(true);
    expect(hasLogin('\u0001https:api.example/\u0000')).toBe(false);
    // A long run is read once, not again from each of its characters.
    expect(hasLogin(`${' '.repeat(1 << 20)}x`)).toBe(false);
});

test('a login is not left out where a WHATWG reader would find another past it', () => {
    // RFC 3986 ends the authority at the `/`; with its host empty, a WHATWG reader passes every
    // `/` and finds `b@c`.
    expect(withoutLogin('http://a@/b@c')).toBeUndefined();
    expect(withoutLogin('http://a@h/b@c')).toBe('http://h/b@c');
});

test("GraphQL is asked where the REST API's version would be", () => {
    for (const [base, version, graphql] of [
        ['https://api.example', 'v3', 'https://api.example/graphql'],
        ['https://api.example/', 'v3', 'https://api.example/graphql'],
        ['https://ghe.example/api/v3', 'v3', 'https://ghe.example/api/graphql'],
        ['https://git.example/api/v4', 'v4', 'https://git.example/api/graphql'],
        ['https://git.example/gitlab/api/v4//', 'v4', 'https://git.example/gitlab/api/graphql'],
        // Another version, or a segment that only ends in it, is kept.
        ['https://git.example/api/v3', 'v4', 'https://git.example/api/v3/graphql'],
        ['https://git.example/api/xv4', 'v4', 'https://git.example/api/xv4/graphql'],
        ['https://git.example/api/V4', 'v4', 'https://git.example/api/V4/graphql'],
        // The version alone is the whole path.
        ['https://api.example/v3', 'v3', 'https://api.example/graphql'],
        // A host is no version, however it is named.
        ['https://v3', 'v3', 'https://v3/graphql'],
        ['http://v3:8080', 'v3', 'http://v3:8080/graphql'],
        // No version names nothing to take off.
        ['https://api.example/rest/', '', 'https://api.example/rest/graphql'],
        // A query and a fragment are left out.
        ['https://api.example/api/v1?x=1', 'v1', 'https://api.example/api/graphql'],
        ['https://api.example/api/v1#top', 'v1', 'https://api.example/api/graphql'],
        ['https://Api.Example:443/API/v1', 'v1', 'https://Api.Example:443/API/graphql'],
    ] as const) {
        expect(graphqlEndpoint(base, version), `${base} ${version}`).toBe(graphql);
    }
});

test('a fault says what is wrong in a sentence of its own', () => {
    expect(
        (
            [
                'character',
                'host_not_ascii',
                'scheme',
                'plain',
                'login',
                'host',
                'query',
                'fragment',
            ] as const
        ).map((kind) => new BaseError(kind).message),
    ).toEqual([
        'the URL holds a character a URL writes encoded',
        'the URL has a host past ASCII: write it in its ASCII form (xn--), which lunarlight-idna gives',
        'the URL is neither https nor http',
        'the URL is plain http to a host it may not be sent to',
        'the URL has a login in it',
        'the URL has no host that every reader finds, or a port that is not a number up to 65535',
        'the URL has a query',
        'the URL has a fragment',
    ]);
});

test('an endpoint with a query is no origin', () => {
    expect(Base.endpoint('https://api.example?x=1').isOrigin()).toBe(false);
    expect(Base.endpoint('https://api.example/?x=1').isOrigin()).toBe(false);
});

test('a login is found where a WHATWG reader finds an authority, and nowhere else', () => {
    // A reference with no scheme opens an authority with two of `/` and `\` alone.
    expect(hasLogin('/user@api.example')).toBe(false);
    expect(hasLogin('\\\\user@api.example')).toBe(true);
    // A scheme is a letter and then letters, digits, `+`, `-` and `.`, before the first `:`.
    expect(hasLogin('http@')).toBe(false);
    expect(hasLogin('a/b://user@api.example')).toBe(false);
    expect(hasLogin('\\\\user@api.example/a:')).toBe(true);
    // After a special scheme, in any case, any run of `/` and `\` opens the authority.
    for (const scheme of ['https', 'ws', 'wss', 'ftp', 'WSS']) {
        expect(hasLogin(`${scheme}:\\\\user@api.example`), scheme).toBe(true);
    }
    expect(hasLogin('mailto:\\\\user@mail.example')).toBe(false);
    expect(hasLogin('https:a/b@api.example')).toBe(false);
    // The authority ends at the first `/`, `\`, `?` or `#`, and runs to the end where none is.
    expect(hasLogin('https://?@api.example')).toBe(false);
    expect(hasLogin('\\\\user@')).toBe(true);
    // Another scheme opens one with `//` alone, a tab dropped from between them, and ends it at
    // a `/`, `?` or `#`.
    expect(hasLogin('foo:/\t/user@api.example')).toBe(true);
    expect(hasLogin('foo:/\t/api.example/@')).toBe(false);
    expect(hasLogin('foo:\\\\user@api.example')).toBe(false);
});

test('a login is left out where RFC 3986 finds it, and nowhere else', () => {
    expect(withoutLogin('https:user@api.example/')).toBeUndefined();
});

test('a host and a port are read as every reader reads them', () => {
    expect(originOf('https://api.example:443/')).toBe('https://api.example');
    expect(originOf('http://api.example:80/')).toBe('http://api.example');
    expect(originOf('https://api.example:80/')).toBe('https://api.example:80');
    expect(originOf('//api.example/')).toBeUndefined();
    expect(originOf('https://[g[::1]/')).toBeUndefined();
    expect(originOf('https://api.example:1e3/')).toBeUndefined();
    expect(originOf(`https://api.example:${'0'.repeat(400)}8/`)).toBe('https://api.example:8');
    expect(originOf(`https://api.example:${'9'.repeat(400)}/`)).toBeUndefined();
});

test('the GraphQL endpoint of a base that is a query or a fragment alone is at its root', () => {
    expect(graphqlEndpoint('?a', 'v4')).toBe('/graphql');
    expect(graphqlEndpoint('#a', 'v4')).toBe('/graphql');
});

test('a refused URL carries the id of what is wrong with it', () => {
    expect(JSON.stringify(new BaseError('plain').said)).toBe(
        '{"id":"http.base.plain","arguments":{}}',
    );
});
