import { type HttpRequest, exposedBody, misdirected } from '@nightworksio/lunarlight-http';
import { Secret } from '@nightworksio/lunarlight-secret';
import { describe, expect, test } from 'vitest';

import { kindOf } from '../../tools/thrown.ts';
import {
    CLIENT_ASSERTION_TYPE,
    Client,
    Exchange,
    Grant,
    JWT_BEARER,
    MOST_ANSWER_BYTES,
    type Preview,
    TOKEN_EXCHANGE,
    tokenType,
} from '../src/index.ts';
import { secure, withQuery } from '../src/address.ts';
import { Form, order } from '../src/form.ts';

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
            expect([url, kindOf(() => secure(url, false, true))]).toEqual([url, 'bad_url']);
        }
        expect(kindOf(() => secure('https://login.example/?a', true, false))).toBe('bad_url');
        expect(kindOf(() => secure('http://login.example/token', false, false))).toBe('bad_url');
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
        expect(kindOf(() => order(['a', 'b', 'a']))).toBe('bad_setting');
    });

    test('names each parameter once, and none empty', () => {
        const form = new Form().add('a', '1').add('b', Secret.of('2'));
        expect(form.written('form')).toBe('a=1&b=2');
        expect(kindOf(() => form.add('a', '3'))).toBe('bad_setting');
        expect(kindOf(() => form.add('', '3'))).toBe('bad_setting');
        expect(kindOf(() => form.add('c', Secret.of('')).with('sent'))).toBe('bad_setting');
        expect(form.add('c', Secret.of('')).with('emptied').written('form')).toBe('a=1&b=&c=');
        expect(form.with('sent').written('form')).toBe('a=1&b=2');
        expect(form.again('a', '3').written('form')).toBe('a=1&b=2&a=3');
        expect(kindOf(() => form.again('a', ''))).toBe('bad_setting');
        expect(form.followedBy(new Form().add('c', '3')).written('form')).toBe('a=1&b=2&c=3');
        expect(kindOf(() => form.followedBy(new Form().add('b', '3')))).toBe('bad_setting');
    });
});

describe('a client', () => {
    const secret = Secret.of('s');

    test('a bound credential in the body holds the request to its hosts', () => {
        const bound = Secret.named('CLIENT_SECRET', 's').onlyTo(['login.example']);
        const to = (endpoint: string, held: Secret): HttpRequest =>
            Grant.clientCredentials().request(endpoint, Client.post('app', held));
        const here = to('https://login.example/token', bound);
        expect(
            here.carries.map((carried) => [carried.name, carried.bound.hosts().map(String)]),
        ).toEqual([['CLIENT_SECRET', ['login.example']]]);
        expect(misdirected(here)).toBeUndefined();
        const refused = misdirected(to('https://other.example/token', bound));
        expect([refused?.kind, refused?.secretName, refused?.host]).toEqual([
            'unlisted',
            'CLIENT_SECRET',
            'other.example',
        ]);
        // A credential bound to nothing, and a plain parameter, hold the request to nothing.
        expect(to('https://other.example/token', Secret.of('s')).carries).toEqual([]);
        expect(new Form().add('scope', 'read').add('token', bound).carried()).toHaveLength(1);
    });

    test('proves itself as it was made to', () => {
        expect(Client.public('app').form().written('form')).toBe('client_id=app');
        expect(Client.unnamed().form().written('form')).toBe('');
        expect(Client.unnamed().authorization('form', 'sent')).toBeUndefined();
        expect(Client.post('app', secret).form().written('form')).toBe(
            'client_id=app&client_secret=s',
        );
        expect(Client.basic('app', secret).form().written('form')).toBe('');
        const held = Client.basic(
            'app',
            Secret.named('CLIENT_SECRET', 's').onlyTo(['login.example']),
        );
        for (const secrets of ['sent', 'emptied'] as const) {
            const header = held.authorization('form', secrets);
            expect(header?.bound()?.hosts().map(String), secrets).toEqual(['login.example']);
        }
        expect(Client.basic('app', secret).authorization('form', 'sent')?.bound()).toBeUndefined();
        expect(
            Client.basic('a:p p', Secret.of('s é')).authorization('form', 'sent')?.expose(),
        ).toBe(`Basic ${btoa('a%3Ap+p:s+%C3%A9')}`);
        // A control character is carried too, encoded: none is dropped.
        expect(
            Client.basic('a\tb', Secret.of('c\r\nd\u007f')).authorization('form', 'sent')?.expose(),
        ).toBe(`Basic ${btoa('a%09b:c%0D%0Ad%7F')}`);
        expect(
            Client.basic('a b', Secret.of('c~d*')).authorization('unreserved', 'sent')?.expose(),
        ).toBe(`Basic ${btoa('a%20b:c~d%2A')}`);
        expect(Client.basic('app', secret).authorization('form', 'sent')?.toString()).not.toContain(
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
        expect(kindOf(() => Client.basic('', secret).authorization('form', 'sent'))).toBe(
            'bad_setting',
        );
        expect(kindOf(() => Client.basic('app', Secret.of('')).authorization('form', 'sent'))).toBe(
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
        expect(request.mostBytes).toBe(MOST_ANSWER_BYTES);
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
        expect(
            kindOf(() => Grant.refresh(Secret.of('')).scope('').request(endpoint, unnamed)),
        ).toBe('bad_setting');
        expect(
            kindOf(() =>
                Grant.clientCredentials().scope('a').scope('b').request(endpoint, unnamed),
            ),
        ).toBe('bad_setting');
        expect(
            kindOf(() =>
                Grant.clientCredentials().with('grant_type', 'x').request(endpoint, unnamed),
            ),
        ).toBe('bad_setting');
        expect(
            kindOf(() =>
                Grant.clientCredentials().request(endpoint, Client.basic('', Secret.of('s'))),
            ),
        ).toBe('bad_setting');
        const empty = new Exchange(Secret.of(''), tokenType.JWT);
        // An empty credential is refused where it is written to be sent.
        expect(kindOf(() => empty.form().with('sent'))).toBe('bad_setting');
        const acted = empty.actor(Secret.of('a'), tokenType.JWT);
        expect(kindOf(() => acted.form().with('sent'))).toBe('bad_setting');
        expect(kindOf(() => new Exchange(Secret.of('s'), '').form())).toBe('bad_setting');
        // An exchange refused for its subject is refused for it whatever actor it is given.
        expect(
            kindOf(() =>
                new Exchange(Secret.of('s'), '').actor(Secret.of('a'), tokenType.JWT).form(),
            ),
        ).toBe('bad_setting');
        expect(kindOf(() => Grant.tokenExchange(empty).request(endpoint, unnamed))).toBe(
            'bad_setting',
        );
        expect(
            kindOf(() =>
                Grant.tokenExchange(new Exchange(Secret.of('s'), tokenType.JWT))
                    .with('subject_token', 'x')
                    .request(endpoint, unnamed),
            ),
        ).toBe('bad_setting');
        expect(
            kindOf(() =>
                Grant.clientCredentials()
                    .with('client_id', 'x')
                    .request(endpoint, Client.public('a')),
            ),
        ).toBe('bad_setting');
    });

    test('goes over plain http elsewhere only where it is allowed to', () => {
        const plain = 'http://login.example/token';
        expect(kindOf(() => Grant.clientCredentials().request(plain, Client.unnamed()))).toBe(
            'bad_url',
        );
        expect(
            Grant.clientCredentials().allowingHttp().request(plain, Client.unnamed()).url.expose(),
        ).toBe(plain);
        expect(
            kindOf(() =>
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
            kindOf(() =>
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
        expect(wider.request(endpoint, Client.public('app')).mostBytes).toBe(MOST_ANSWER_BYTES);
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
                kindOf(() =>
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
            expect(kindOf(() => refused.request(endpoint, Client.public('a')))).toBe('bad_setting');
            expect(kindOf(() => refused.within(16_384).request(endpoint, Client.public('a')))).toBe(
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
        expect(kindOf(() => kept.request(endpoint, Client.public('a')))).toBe('bad_setting');
        const anything = Grant.prototype as unknown as { identified(agent: unknown): Grant };
        const named = anything.identified.call(Grant.clientCredentials(), 1);
        expect(kindOf(() => named.request(endpoint, Client.public('a')))).toBe('bad_setting');
    });
});

describe("a grant's preview", () => {
    const endpoint = 'https://oauth2.example.com/token';
    const exposed = (request: HttpRequest): (readonly [string, string])[] =>
        request.headers.map(([name, value]) => [name, value.expose()] as const);

    test('writes the refreshing request with its token and secret left empty', () => {
        const grant = Grant.refresh(Secret.of('the-refresh-token')).identified('agent/1');
        const posted = Client.post('client.apps', Secret.of('the-secret'));
        const preview = grant.preview(endpoint, posted);
        expect(preview).toEqual({
            method: 'POST',
            url: endpoint,
            headers: [
                ['User-Agent', 'agent/1'],
                ['Content-Type', 'application/x-www-form-urlencoded'],
                ['Accept', 'application/json'],
            ],
            body: 'grant_type=refresh_token&refresh_token=&client_id=client.apps&client_secret=',
        });
        expect([preview, preview.headers, preview.headers[0]].map(Object.isFrozen)).toEqual([
            true,
            true,
            true,
        ]);
        // The request with its credentials holds the same, header by header, but for them.
        const sent = grant.request(endpoint, posted);
        expect(preview.headers).toEqual(exposed(sent));
        expect(preview.body).toBe(
            String(exposedBody(sent))
                .replace('=the-refresh-token', '=')
                .replace('=the-secret', '='),
        );
        // Sent in HTTP Basic, the secret is left empty beside the client's id.
        const basic = grant.preview(endpoint, Client.basic('s6BhdRkqt3', Secret.of('gX1fBat3bV')));
        expect(basic.headers.at(-1)).toEqual(['Authorization', `Basic ${btoa('s6BhdRkqt3:')}`]);
        expect(basic.body).toBe('grant_type=refresh_token&refresh_token=');
        // A preview is no request, so no client takes it.
        const taken: Preview extends HttpRequest ? true : false = false;
        expect(taken).toBe(false);
    });

    test('writes the asserting request with its assertion left empty', () => {
        const grant = Grant.jwtBearer(Secret.of('eyJ.e.s'));
        const preview = grant.preview(endpoint, Client.unnamed());
        expect(preview.body).toBe(`grant_type=${encodeURIComponent(JWT_BEARER)}&assertion=`);
        expect(preview.body).toBe(
            String(exposedBody(grant.request(endpoint, Client.unnamed()))).replace('=eyJ.e.s', '='),
        );
        expect(Grant.jwtBearer(Secret.of('')).preview(endpoint, Client.unnamed())).toEqual(preview);
        const proof = Client.assertion('app', Secret.of('eyJ.e.s'));
        expect(Grant.clientCredentials().preview(endpoint, proof).body).toBe(
            `grant_type=client_credentials&client_id=app&client_assertion_type=${encodeURIComponent(CLIENT_ASSERTION_TYPE)}&client_assertion=`,
        );
    });

    test('leaves every credential of every grant empty', () => {
        const exchange = new Exchange(Secret.of('s'), tokenType.JWT).actor(
            Secret.of('a'),
            tokenType.JWT,
        );
        const jwt = encodeURIComponent(tokenType.JWT);
        expect(
            Grant.tokenExchange(exchange)
                .audience('x')
                .withSecret('extra', Secret.of('e'))
                .preview(endpoint, Client.public('app')).body,
        ).toBe(
            `grant_type=${encodeURIComponent(TOKEN_EXCHANGE)}&audience=x&extra=&subject_token=&subject_token_type=${jwt}&actor_token=&actor_token_type=${jwt}&client_id=app`,
        );
        expect(
            Grant.refresh(Secret.of('r'))
                .order(['client_id', 'refresh_token'])
                .encoding('unreserved')
                .scope('a b')
                .preview(endpoint, Client.public('app')).body,
        ).toBe('client_id=app&refresh_token=&grant_type=refresh_token&scope=a%20b');
    });

    test('throws what its request throws but for an empty credential', () => {
        const client = Client.public('app');
        for (const grant of [
            Grant.refresh(Secret.of('')),
            Grant.tokenExchange(
                new Exchange(Secret.of(''), tokenType.JWT).actor(Secret.of(''), tokenType.JWT),
            ),
            Grant.clientCredentials().withSecret('extra', Secret.of('')),
        ]) {
            expect(kindOf(() => grant.request(endpoint, client))).toBe('bad_setting');
            expect(kindOf(() => grant.preview(endpoint, client))).toBeUndefined();
        }
        for (const empty of [
            Client.post('app', Secret.of('')),
            Client.basic('app', Secret.of('')),
            Client.assertion(undefined, Secret.of('')),
        ]) {
            expect(kindOf(() => Grant.clientCredentials().request(endpoint, empty))).toBe(
                'bad_setting',
            );
            expect(
                kindOf(() => Grant.clientCredentials().preview(endpoint, empty)),
            ).toBeUndefined();
        }
        for (const grant of [
            Grant.extension(''),
            Grant.clientCredentials().scope(''),
            Grant.clientCredentials().with('client_id', 'other'),
            Grant.clientCredentials().order(['a', 'a']),
            Grant.clientCredentials().identified(''),
        ]) {
            expect(kindOf(() => grant.preview(endpoint, client))).toBe('bad_setting');
        }
        expect(
            kindOf(() =>
                Grant.clientCredentials().preview(endpoint, Client.basic('', Secret.of('s'))),
            ),
        ).toBe('bad_setting');
        expect(
            kindOf(() => Grant.clientCredentials().preview('http://login.example/token', client)),
        ).toBe('bad_url');
    });
});
