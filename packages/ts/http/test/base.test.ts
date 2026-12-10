// The cases of the Rust crate's own tests of a base, answered the same.
import { expect, test } from 'vitest';

import { Base, BaseError, type BaseFault, type Plain, led, originOf, split } from '../src/index.ts';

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
        ['https://bücher.example', 'character'],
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
        ['https://user@git.example/api/v4/x', true],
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
        ['https://İ.example/', 'https://İ.example'],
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
    const shown = led('https://blobs.example/a?sig=s3cr3t');
    expect([shown.redacted(), shown.expose()]).toEqual([
        'https://blobs.example[REDACTED]',
        'https://blobs.example/a?sig=s3cr3t',
    ]);
    for (const whole of [
        'data:text/plain,x',
        'https://u:p@blobs.example/a',
        'https://Blobs.example/a',
    ]) {
        expect([led(whole).redacted(), led(whole).expose()]).toEqual(['[REDACTED]', whole]);
    }
    expect(led('https://blobs.example:8443/').redacted()).toBe(
        'https://blobs.example:8443[REDACTED]',
    );
});
