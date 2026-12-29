import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    MOST_URL_BYTES,
    SPECIAL_SCHEMES,
    Url,
    UrlError,
    Userinfo,
    defaultPort,
    isSpecial,
} from '../src/index.ts';

test("the special schemes and the most bytes are the crate's", () => {
    expect(tables('url')['SPECIAL_SCHEMES']).toEqual(SPECIAL_SCHEMES);
    expect(tables('url')['MOST_URL_BYTES']).toBe(MOST_URL_BYTES);
    expect(defaultPort('http')).toBe(80);
    expect(defaultPort('wss')).toBe(443);
    expect(defaultPort('file')).toBeUndefined();
    expect(defaultPort('git')).toBeUndefined();
    expect(isSpecial('file') && !isSpecial('git')).toBe(true);
});

test('each part is read as the crate reads it', () => {
    const url = Url.parse('HTTPS://user:pa55@EXAMPLE.com:8443/a/../b?q#f');
    expect(url.exposeHref()).toBe('https://user:pa55@example.com:8443/b?q#f');
    expect(url.scheme()).toBe('https');
    expect(url.isSpecial()).toBe(true);
    expect(url.host()).toEqual({ kind: 'domain', text: 'example.com' });
    expect(url.hostStr()).toBe('example.com');
    expect(url.port()).toBe(8443);
    expect(url.portOrKnownDefault()).toBe(8443);
    expect(url.path()).toBe('/b');
    expect(url.pathSegments()).toEqual(['b']);
    expect(url.hasOpaquePath()).toBe(false);
    expect(url.query()).toBe('q');
    expect(url.fragment()).toBe('f');
    expect(url.origin()).toBe('https://example.com:8443');
    expect(Url.parse('http://h').portOrKnownDefault()).toBe(80);
});

test('an empty query or fragment is told apart from none', () => {
    expect(Url.parse('http://h/').query()).toBeUndefined();
    expect(Url.parse('http://h/?').query()).toBe('');
    expect(Url.parse('http://h/?#').query()).toBe('');
    expect(Url.parse('http://h/?#').fragment()).toBe('');
    expect(Url.parse('http://h/#x').query()).toBeUndefined();
    expect(Url.parse('http://h/?#x').query()).toBe('');
    expect(Url.parse('http://h/').fragment()).toBeUndefined();
    expect(Url.parse('mailto:x?').query()).toBe('');
    expect(Url.parse('mailto:x').query()).toBeUndefined();
});

test('a host is a domain, an address, opaque, empty or none', () => {
    expect(Url.parse('http://0x7f.1/').host()).toEqual({ kind: 'ipv4', text: '127.0.0.1' });
    expect(Url.parse('http://10.20.30.40/').host()).toEqual({ kind: 'ipv4', text: '10.20.30.40' });
    expect(Url.parse('http://1.2.3.4.example/').host()).toEqual({
        kind: 'domain',
        text: '1.2.3.4.example',
    });
    expect(Url.parse('http://x.1y/').host()).toEqual({ kind: 'domain', text: 'x.1y' });
    expect(Url.parse('http://x1/').host()).toEqual({ kind: 'domain', text: 'x1' });
    expect(Url.parse('http://[::1]/').host()).toEqual({ kind: 'ipv6', text: '[::1]' });
    expect(Url.parse('sc://H%41/').host()).toEqual({ kind: 'opaque', text: 'H%41' });
    expect(Url.parse('file:///x').host()).toEqual({ kind: 'empty', text: '' });
    expect(Url.parse('sc:/x').host()).toBeUndefined();
    expect(Url.parse('sc:/x').hostStr()).toBeUndefined();
    expect(Url.parse('mailto:x').hasOpaquePath()).toBe(true);
    expect(Url.parse('mailto:x').pathSegments()).toBeUndefined();
    expect(Url.parse('sc:/a/b').pathSegments()).toEqual(['a', 'b']);
    expect(Url.parse('sc://h').pathSegments()).toEqual(['']);
});

test('a URL is joined against its base', () => {
    const base = Url.parse('https://example.com/a/b?c');
    expect(base.join('d').exposeHref()).toBe('https://example.com/a/d');
    expect(base.join('?e').exposeHref()).toBe('https://example.com/a/b?e');
    expect(() => Url.parse('mailto:x').join('y')).toThrow(UrlError);
    expect(() => Url.parse('no scheme')).toThrow('the text is no URL');
    const error = new UrlError();
    expect([error.name, error.kind]).toEqual(['UrlError', 'invalid']);
    expect(error.said.id).toBe('url.platform.invalid');
});

/** Why reading `input` throws, as its kind and its message's id, or `undefined` where it reads. */
function refused(read: () => Url): [string, string] | undefined {
    try {
        read();
        return undefined;
    } catch (error) {
        const { kind, said } = error as UrlError;
        return [kind, said.id];
    }
}

test('a text is read up to its most bytes and refused past them', () => {
    const tooLong = ['too_long', 'url.kind.too_long'];
    const at = `http://h/${'a'.repeat(65_527)}`;
    expect([at.length, MOST_URL_BYTES]).toEqual([65_536, 65_536]);
    expect(Url.parse(at).exposeHref()).toBe(at);
    expect(refused(() => Url.parse(`${at}b`))).toEqual(tooLong);
    // The spaces at its ends count, though the platform takes them off, and so do the bytes of a
    // character of UTF-8 written in more than one.
    expect(refused(() => Url.parse(` ${at}`))).toEqual(tooLong);
    expect(refused(() => Url.parse(`http://h/${'\u00e9'.repeat(32_763)}ab`))).toEqual(tooLong);
    expect(refused(() => Url.parse(`http://h/${'\u00e9'.repeat(32_763)}a`))).toBeUndefined();
    // Read against a base, the text alone is held to it.
    const base = Url.parse('http://h/');
    const path = `/${'a'.repeat(65_535)}`;
    expect(base.join(path).path()).toBe(path);
    expect(refused(() => base.join(`${path}b`))).toEqual(tooLong);
    expect(refused(() => Url.parse('no scheme'))).toEqual(['invalid', 'url.platform.invalid']);
    const error = new UrlError('too_long');
    expect([error.kind, error.message]).toEqual([
        'too_long',
        'the text is too long to be read as a URL',
    ]);
});

test('a run of @ in a login is read whole, each but the last in the password', () => {
    const url = Url.parse(`http://:${'@'.repeat(65_526)}h/`);
    expect(url.userinfo()?.exposePassword()).toBe('%40'.repeat(65_525));
    expect(url.hostStr()).toBe('h');
});

test('a login is shown by nothing but what exposes it', () => {
    const url = Url.parse('https://user:pass@example.com/a');
    expect(String(url)).toBe('https://[REDACTED]@example.com/a');
    expect(JSON.stringify({ url })).toBe('{"url":"https://[REDACTED]@example.com/a"}');
    expect(inspect(url)).toBe('https://[REDACTED]@example.com/a');
    const login = url.userinfo();
    expect(login).toBeInstanceOf(Userinfo);
    expect(login?.exposeUsername()).toBe('user');
    expect(login?.exposePassword()).toBe('pass');
    expect(login?.hasPassword()).toBe(true);
    expect([String(login), JSON.stringify(login), inspect(login)]).toEqual([
        '[REDACTED]',
        '"[REDACTED]"',
        '[REDACTED]',
    ]);
    expect(Url.parse('https://token@example.com/').toString()).toBe(
        'https://[REDACTED]@example.com/',
    );
    expect(Url.parse('https://token@example.com/').userinfo()?.hasPassword()).toBe(false);
    expect(Url.parse('https://:secret@example.com/').toString()).toBe(
        'https://[REDACTED]@example.com/',
    );
    expect(Url.parse('https://example.com/').userinfo()).toBeUndefined();
    expect(Url.parse('https://example.com/').toString()).toBe('https://example.com/');
    const queried = Url.parse('https://example.com/a?token=given');
    expect(String(queried)).toBe('https://example.com/a?[REDACTED]');
    expect(queried.query()).toBe('token=given');
});
