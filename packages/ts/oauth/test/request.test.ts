import { exposedBody } from '@nightworksio/lunarlight-http';
import { Secret } from '@nightworksio/lunarlight-secret';
import { describe, expect, test } from 'vitest';

import {
    CLIENT_ASSERTION_TYPE,
    Client,
    Exchange,
    Grant,
    JWT_BEARER,
    TOKEN_EXCHANGE,
    tokenType,
} from '../src/index.ts';
import { secure, withQuery } from '../src/address.ts';
import { Form } from '../src/form.ts';
import { encoded, fields } from '../src/text.ts';

const kind = (made: () => unknown): unknown => {
    try {
        made();
    } catch (failed) {
        return (failed as { kind?: unknown }).kind;
    }
    return undefined;
};

describe('an address', () => {
    test('is https, or http to this machine', () => {
        for (const url of [
            'https://login.example/token',
            'https://login.example:443/token?a=b',
            'https://login.example',
            'https://[2001:db8::1]:8443/token',
            'http://localhost:8080/token',
            'http://LOCALHOST/token',
            'http://127.0.0.1/token',
            'http://[::1]/token',
        ]) {
            expect(secure(url, false, false)).toBe(url);
        }
        expect(secure('http://login.example/token', false, true)).toBe(
            'http://login.example/token',
        );
    });

    test('is refused where a credential would go elsewhere', () => {
        for (const url of [
            'ftp://login.example/token',
            'HTTPS://login.example/token',
            'https://login.example/to ken',
            'https://login.example/token#part',
            'https://user@login.example/token',
            'https:///token',
            'https://:443/token',
            'https://login.example:port/token',
            'https://login.example:/token',
            'https://[::1/token',
            'https://[::1]x/token',
            'https://[]/token',
            'https://login.example/é',
        ]) {
            expect([url, kind(() => secure(url, false, true))]).toEqual([url, 'bad_url']);
        }
        expect(kind(() => secure('https://login.example/?a', true, false))).toBe('bad_url');
        expect(kind(() => secure('http://login.example/token', false, false))).toBe('bad_url');
        expect(secure('https://[::1]', false, false)).toBe('https://[::1]');
    });

    test('takes a query after its own', () => {
        expect(withQuery('https://a.example/x', 'b=c')).toBe('https://a.example/x?b=c');
        expect(withQuery('https://a.example/x?', 'b=c')).toBe('https://a.example/x?b=c');
        expect(withQuery('https://a.example/x?a=1', 'b=c')).toBe('https://a.example/x?a=1&b=c');
    });
});

describe('a form', () => {
    test('is written as the URL Standard writes it', () => {
        expect(encoded('a Z0*-._~+/é')).toBe('a+Z0*-._%7E%2B%2F%C3%A9');
        expect(encoded('\n')).toBe('%0A');
    });

    test('is read as the URL Standard reads it', () => {
        expect(fields('a=1&&b&c=%2F+%41%zz&=d&e=%FF%C3')).toEqual([
            ['a', '1'],
            ['b', ''],
            ['c', '/ A%zz'],
            ['', 'd'],
            ['e', '��'],
        ]);
        expect(fields('')).toEqual([]);
        expect(fields('a=%4')).toEqual([['a', '%4']]);
    });

    test('names each parameter once, and none empty', () => {
        const form = new Form().add('a', '1').add('b', Secret.of('2'));
        expect(form.written()).toBe('a=1&b=2');
        expect(kind(() => form.add('a', '3'))).toBe('bad_setting');
        expect(kind(() => form.add('', '3'))).toBe('bad_setting');
        expect(kind(() => form.add('c', Secret.of('')))).toBe('bad_setting');
        expect(form.again('a', '3').written()).toBe('a=1&b=2&a=3');
        expect(kind(() => form.again('a', ''))).toBe('bad_setting');
        expect(form.followedBy(new Form().add('c', '3')).written()).toBe('a=1&b=2&c=3');
        expect(kind(() => form.followedBy(new Form().add('b', '3')))).toBe('bad_setting');
    });
});

describe('a client', () => {
    const secret = Secret.of('s');

    test('proves itself as it was made to', () => {
        expect(Client.public('app').form().written()).toBe('client_id=app');
        expect(Client.unnamed().form().written()).toBe('');
        expect(Client.unnamed().authorization()).toBeUndefined();
        expect(Client.post('app', secret).form().written()).toBe('client_id=app&client_secret=s');
        expect(Client.basic('app', secret).form().written()).toBe('');
        expect(Client.basic('a:p p', Secret.of('s é')).authorization()?.expose()).toBe(
            `Basic ${btoa('a%3Ap+p:s+%C3%A9')}`,
        );
        expect(Client.basic('app', secret).authorization()?.toString()).not.toContain(
            btoa('app:s'),
        );
        expect(Client.assertion(undefined, Secret.of('jwt')).form().written()).toBe(
            `client_assertion_type=${encodeURIComponent(CLIENT_ASSERTION_TYPE)}&client_assertion=jwt`,
        );
        expect(Client.assertion('app', Secret.of('jwt')).form().written()).toContain(
            'client_id=app&',
        );
        expect(Client.public('app').id).toBe('app');
    });

    test('is refused where Basic would carry nothing', () => {
        expect(kind(() => Client.basic('', secret).authorization())).toBe('bad_setting');
        expect(kind(() => Client.basic('app', Secret.of('')).authorization())).toBe('bad_setting');
    });
});

describe('a grant', () => {
    const endpoint = 'https://login.example/token';

    test('is written as a POST of its form, its credentials hidden', () => {
        const request = Grant.refresh(Secret.of('r1'))
            .scope('a b')
            .resource('https://one.example')
            .resource('https://two.example')
            .audience('api')
            .requestedTokenType(tokenType.ACCESS_TOKEN)
            .with('x', 'y')
            .withSecret('z', Secret.of('hidden'))
            .request(endpoint, Client.basic('app', Secret.of('s')));
        expect(request.method).toBe('POST');
        expect(request.url).toBe(endpoint);
        expect(request.mostBytes).toBe(65_536);
        expect(request.headers.map(([name]) => name)).toEqual([
            'Content-Type',
            'Accept',
            'Authorization',
        ]);
        expect(exposedBody(request)).toBe(
            'grant_type=refresh_token&refresh_token=r1&scope=a+b&resource=https%3A%2F%2Fone.example' +
                '&resource=https%3A%2F%2Ftwo.example&audience=api' +
                '&requested_token_type=urn%3Aietf%3Aparams%3Aoauth%3Atoken-type%3Aaccess_token&x=y&z=hidden',
        );
        expect(JSON.stringify(request)).not.toContain('hidden');
        expect(request.body?.toString()).not.toContain('r1');
    });

    test('of each type', () => {
        const body = (grant: Grant) => exposedBody(grant.request(endpoint, Client.unnamed()));
        expect(body(Grant.clientCredentials())).toBe('grant_type=client_credentials');
        expect(body(Grant.jwtBearer(Secret.of('j')))).toBe(
            `grant_type=${encodeURIComponent(JWT_BEARER)}&assertion=j`,
        );
        expect(body(Grant.authorizationCode(Secret.of('c')))).toBe(
            'grant_type=authorization_code&code=c',
        );
        expect(body(Grant.extension('device'))).toBe('grant_type=device');
        const exchange = new Exchange(Secret.of('sub'), tokenType.JWT).actor(
            Secret.of('act'),
            tokenType.ID_TOKEN,
        );
        expect(body(Grant.tokenExchange(exchange))).toBe(
            `grant_type=${encodeURIComponent(TOKEN_EXCHANGE)}&subject_token=sub` +
                `&subject_token_type=${encodeURIComponent(tokenType.JWT)}&actor_token=act` +
                `&actor_token_type=${encodeURIComponent(tokenType.ID_TOKEN)}`,
        );
        expect(Object.keys(tokenType)).toEqual([
            'ACCESS_TOKEN',
            'REFRESH_TOKEN',
            'ID_TOKEN',
            'SAML1',
            'SAML2',
            'JWT',
        ]);
    });

    test('answers the first thing wrong with it when it is written', () => {
        const unnamed = Client.unnamed();
        expect(kind(() => Grant.refresh(Secret.of('')).scope('').request(endpoint, unnamed))).toBe(
            'bad_setting',
        );
        expect(
            kind(() => Grant.clientCredentials().scope('a').scope('b').request(endpoint, unnamed)),
        ).toBe('bad_setting');
        expect(
            kind(() =>
                Grant.clientCredentials().with('grant_type', 'x').request(endpoint, unnamed),
            ),
        ).toBe('bad_setting');
        expect(
            kind(() =>
                Grant.clientCredentials().request(endpoint, Client.basic('', Secret.of('s'))),
            ),
        ).toBe('bad_setting');
        const empty = new Exchange(Secret.of(''), tokenType.JWT);
        expect(kind(() => empty.form())).toBe('bad_setting');
        expect(kind(() => empty.actor(Secret.of('a'), tokenType.JWT).form())).toBe('bad_setting');
        expect(kind(() => Grant.tokenExchange(empty).request(endpoint, unnamed))).toBe(
            'bad_setting',
        );
        expect(
            kind(() =>
                Grant.tokenExchange(new Exchange(Secret.of('s'), tokenType.JWT))
                    .with('subject_token', 'x')
                    .request(endpoint, unnamed),
            ),
        ).toBe('bad_setting');
        expect(
            kind(() =>
                Grant.clientCredentials()
                    .with('client_id', 'x')
                    .request(endpoint, Client.public('a')),
            ),
        ).toBe('bad_setting');
    });

    test('goes over plain http elsewhere only where it is allowed to', () => {
        const plain = 'http://login.example/token';
        expect(kind(() => Grant.clientCredentials().request(plain, Client.unnamed()))).toBe(
            'bad_url',
        );
        expect(Grant.clientCredentials().allowingHttp().request(plain, Client.unnamed()).url).toBe(
            plain,
        );
        expect(
            kind(() =>
                Grant.clientCredentials().request('http://localhost:1/token', Client.unnamed()),
            ),
        ).toBeUndefined();
    });
});
