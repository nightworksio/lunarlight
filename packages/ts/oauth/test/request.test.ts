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
import { Form, order } from '../src/form.ts';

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
        expect(new Form().add('a Z0*-._~+/é', '\n').written('form')).toBe(
            'a+Z0*-._%7E%2B%2F%C3%A9=%0A',
        );
    });

    test("is written with RFC 3986's unreserved characters where asked", () => {
        expect(new Form().add('a Z0*-._~+/é', '\n').written('unreserved')).toBe(
            'a%20Z0%2A-._~%2B%2F%C3%A9=%0A',
        );
    });

    test('is written in the order given, the rest after it', () => {
        const form = new Form().add('a', '1').again('b', '2').add('c', '3').again('b', '4');
        expect(form.ordered(order(['c', 'b', 'z'])).written('form')).toBe('c=3&b=2&b=4&a=1');
        expect(form.ordered([]).written('form')).toBe(form.written('form'));
        expect(kind(() => order(['a', 'b', 'a']))).toBe('bad_setting');
    });

    test('names each parameter once, and none empty', () => {
        const form = new Form().add('a', '1').add('b', Secret.of('2'));
        expect(form.written('form')).toBe('a=1&b=2');
        expect(kind(() => form.add('a', '3'))).toBe('bad_setting');
        expect(kind(() => form.add('', '3'))).toBe('bad_setting');
        expect(kind(() => form.add('c', Secret.of('')))).toBe('bad_setting');
        expect(form.again('a', '3').written('form')).toBe('a=1&b=2&a=3');
        expect(kind(() => form.again('a', ''))).toBe('bad_setting');
        expect(form.followedBy(new Form().add('c', '3')).written('form')).toBe('a=1&b=2&c=3');
        expect(kind(() => form.followedBy(new Form().add('b', '3')))).toBe('bad_setting');
    });
});

describe('a client', () => {
    const secret = Secret.of('s');

    test('proves itself as it was made to', () => {
        expect(Client.public('app').form().written('form')).toBe('client_id=app');
        expect(Client.unnamed().form().written('form')).toBe('');
        expect(Client.unnamed().authorization('form')).toBeUndefined();
        expect(Client.post('app', secret).form().written('form')).toBe(
            'client_id=app&client_secret=s',
        );
        expect(Client.basic('app', secret).form().written('form')).toBe('');
        expect(Client.basic('a:p p', Secret.of('s é')).authorization('form')?.expose()).toBe(
            `Basic ${btoa('a%3Ap+p:s+%C3%A9')}`,
        );
        // A control character is carried too, encoded: none is dropped.
        expect(
            Client.basic('a\tb', Secret.of('c\r\nd\u007f')).authorization('form')?.expose(),
        ).toBe(`Basic ${btoa('a%09b:c%0D%0Ad%7F')}`);
        expect(Client.basic('a b', Secret.of('c~d*')).authorization('unreserved')?.expose()).toBe(
            `Basic ${btoa('a%20b:c~d%2A')}`,
        );
        expect(Client.basic('app', secret).authorization('form')?.toString()).not.toContain(
            btoa('app:s'),
        );
        expect(Client.assertion(undefined, Secret.of('jwt')).form().written('form')).toBe(
            `client_assertion_type=${encodeURIComponent(CLIENT_ASSERTION_TYPE)}&client_assertion=jwt`,
        );
        expect(Client.assertion('app', Secret.of('jwt')).form().written('form')).toContain(
            'client_id=app&',
        );
        expect(Client.public('app').id).toBe('app');
    });

    test('is refused where Basic would carry nothing', () => {
        expect(kind(() => Client.basic('', secret).authorization('form'))).toBe('bad_setting');
        expect(kind(() => Client.basic('app', Secret.of('')).authorization('form'))).toBe(
            'bad_setting',
        );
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
        expect(request.url.expose()).toBe(endpoint);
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
        expect(
            Grant.clientCredentials().allowingHttp().request(plain, Client.unnamed()).url.expose(),
        ).toBe(plain);
        expect(
            kind(() =>
                Grant.clientCredentials().request('http://localhost:1/token', Client.unnamed()),
            ),
        ).toBeUndefined();
    });

    test('is written in the order its caller names, the rest after it', () => {
        const order = ['grant_type', 'client_id', 'refresh_token', 'client_secret'];
        const body = (client: Client) =>
            exposedBody(Grant.refresh(Secret.of('r')).order(order).request(endpoint, client));
        expect(body(Client.post('app', Secret.of('s')))).toBe(
            'grant_type=refresh_token&client_id=app&refresh_token=r&client_secret=s',
        );
        expect(body(Client.public('app'))).toBe(
            'grant_type=refresh_token&client_id=app&refresh_token=r',
        );
        expect(
            kind(() =>
                Grant.clientCredentials()
                    .order(['scope', 'grant_type', 'scope'])
                    .request(endpoint, Client.public('app')),
            ),
        ).toBe('bad_setting');
    });

    test("is written with RFC 3986's unreserved characters where asked", () => {
        const request = Grant.clientCredentials()
            .scope('a b*c~')
            .encoding('unreserved')
            .request(endpoint, Client.post('app id', Secret.of('s')));
        expect(exposedBody(request)).toBe(
            'grant_type=client_credentials&scope=a%20b%2Ac~&client_id=app%20id&client_secret=s',
        );
    });

    test('is read within the bound its caller narrows, and names the agent it is given', () => {
        const request = Grant.clientCredentials()
            .within(16_384)
            .within(70_000)
            .identified('app/1.0')
            .request(endpoint, Client.basic('app', Secret.of('s')));
        expect(request.mostBytes).toBe(16_384);
        expect(request.headers.map(([name]) => name)).toEqual([
            'User-Agent',
            'Content-Type',
            'Accept',
            'Authorization',
        ]);
        expect(request.headers[0]?.[1].expose()).toBe('app/1.0');
        const wider = Grant.clientCredentials().within(Number.MAX_SAFE_INTEGER);
        expect(wider.request(endpoint, Client.public('app')).mostBytes).toBe(65_536);
        for (const agent of [
            '',
            'app\r\nX-Other: 1',
            'app\u0000',
            'app\u007f',
            'app ',
            ' app',
            'app\t',
        ]) {
            expect(
                kind(() =>
                    Grant.clientCredentials()
                        .identified(agent)
                        .request(endpoint, Client.public('a')),
                ),
            ).toBe('bad_setting');
        }
        // A tab inside is a field-value's, as http writes it.
        const tabbed = Grant.clientCredentials()
            .identified('app/1.0\t(+https://app.example.com)')
            .request(endpoint, Client.public('a'));
        expect(tabbed.headers[0]?.[1].expose()).toBe('app/1.0\t(+https://app.example.com)');
    });

    test('takes a bound of a safe integer of 0 or more alone, and keeps a refusal a later bound replaces', () => {
        expect(
            Grant.clientCredentials().within(0).request(endpoint, Client.public('a')).mostBytes,
        ).toBe(0);
        for (const bytes of [Number.NaN, -1, 1.5, Infinity, 2 ** 53]) {
            const refused = Grant.clientCredentials().within(bytes);
            expect(kind(() => refused.request(endpoint, Client.public('a')))).toBe('bad_setting');
            expect(kind(() => refused.within(16_384).request(endpoint, Client.public('a')))).toBe(
                'bad_setting',
            );
        }
    });

    test('keeps the first refusal whatever is given after it', () => {
        const kept = Grant.clientCredentials()
            .identified('')
            .order(['a', 'a'])
            .within(-1)
            .identified('app')
            .order(['client_id'])
            .within(1);
        expect(kind(() => kept.request(endpoint, Client.public('a')))).toBe('bad_setting');
        const anything = Grant.prototype as unknown as { identified(agent: unknown): Grant };
        const named = anything.identified.call(Grant.clientCredentials(), 1);
        expect(kind(() => named.request(endpoint, Client.public('a')))).toBe('bad_setting');
    });
});
