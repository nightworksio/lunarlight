import { describe, expect, test } from 'vitest';

import { kindOf } from '../../tools/thrown.ts';
import { ENDPOINTS, LISTS, Metadata, WellKnown } from '../src/index.ts';

const answered = (body: string) => ({ status: 200, headers: [], body });

describe('where metadata is published', () => {
    test('is after the issuer, or between its host and its path', () => {
        const open = WellKnown.OPENID_CONFIGURATION;
        const server = WellKnown.OAUTH_AUTHORIZATION_SERVER;
        expect([open.name, server.name]).toEqual([
            'openid-configuration',
            'oauth-authorization-server',
        ]);
        expect(open.url('https://i.example/t/')).toBe(
            'https://i.example/t/.well-known/openid-configuration',
        );
        expect(server.url('https://i.example/t')).toBe(
            'https://i.example/.well-known/oauth-authorization-server/t',
        );
        expect(server.url('https://i.example')).toBe(
            'https://i.example/.well-known/oauth-authorization-server',
        );
        expect(server.url('https://i.example/')).toBe(
            'https://i.example/.well-known/oauth-authorization-server',
        );
        expect(open.url('https://i.example/t//')).toBe(
            'https://i.example/t/.well-known/openid-configuration',
        );
        expect(server.url('https://i.example/t///')).toBe(
            'https://i.example/.well-known/oauth-authorization-server/t',
        );
        expect(server.url('https://i.example//')).toBe(
            'https://i.example/.well-known/oauth-authorization-server',
        );
        expect(kindOf(() => open.url('https://i.example/?a'))).toBe('bad_url');
        expect(kindOf(() => open.url('http://i.example'))).toBe('bad_url');
        expect(open.urlAllowingHttp('http://i.example')).toBe(
            'http://i.example/.well-known/openid-configuration',
        );
    });

    test('is asked for with a GET', () => {
        const request = WellKnown.OPENID_CONFIGURATION.request('https://i.example');
        expect([request.method, request.url.expose(), request.body, request.mostBytes]).toEqual([
            'GET',
            'https://i.example/.well-known/openid-configuration',
            undefined,
            65_536,
        ]);
        expect(request.headers.map(([name, value]) => [name, value.expose()])).toEqual([
            ['Accept', 'application/json'],
        ]);
        expect(
            WellKnown.OPENID_CONFIGURATION.requestAllowingHttp('http://i.example').url.expose(),
        ).toBe('http://i.example/.well-known/openid-configuration');
        expect(kindOf(() => WellKnown.OPENID_CONFIGURATION.request('http://i.example'))).toBe(
            'bad_url',
        );
    });
});

describe('metadata', () => {
    const issuer = 'https://i.example';

    test('is read for the issuer asked', () => {
        const metadata = Metadata.read(
            answered(
                JSON.stringify({
                    issuer,
                    authorization_endpoint: `${issuer}/authorize`,
                    token_endpoint: `${issuer}/token`,
                    jwks_uri: `${issuer}/keys`,
                    code_challenge_methods_supported: ['plain', 'S256'],
                    scopes_supported: null,
                    authorization_response_iss_parameter_supported: true,
                    other: { deep: [1] },
                }),
            ),
            issuer,
        );
        expect(metadata.issuer).toBe(issuer);
        expect(metadata.authorizationEndpoint()).toBe(`${issuer}/authorize`);
        expect(metadata.tokenEndpoint()).toBe(`${issuer}/token`);
        expect(metadata.jwksUri()).toBe(`${issuer}/keys`);
        expect(metadata.endpoint('userinfo_endpoint')).toBeUndefined();
        expect(metadata.supported('code_challenge_methods_supported')).toEqual(['plain', 'S256']);
        expect(metadata.supported('scopes_supported')).toBeUndefined();
        expect([metadata.pkce(), metadata.issParameter]).toEqual([true, true]);
        expect(ENDPOINTS).toHaveLength(9);
        expect(LISTS).toHaveLength(9);
    });

    test('says nothing it was not told', () => {
        const bare = Metadata.read(answered(JSON.stringify({ issuer })), issuer);
        expect([bare.pkce(), bare.issParameter, bare.tokenEndpoint()]).toEqual([
            false,
            false,
            undefined,
        ]);
        const plain = Metadata.read(
            answered(JSON.stringify({ issuer, code_challenge_methods_supported: ['plain'] })),
            issuer,
        );
        expect(plain.pkce()).toBe(false);
    });

    test('is refused where it is not what was asked', () => {
        const read = (members: Record<string, unknown>) =>
            kindOf(() => Metadata.read(answered(JSON.stringify(members)), issuer));
        expect(read({ issuer: `${issuer}/` })).toBe('wrong_issuer');
        expect(read({})).toBe('wrong_issuer');
        expect(read({ issuer: 1 })).toBe('malformed');
        expect(read({ issuer, token_endpoint: 'http://i.example/token' })).toBe('bad_url');
        expect(read({ issuer, token_endpoint: 1 })).toBe('malformed');
        // An endpoint may have a query, as an issuer may not.
        const queried = { issuer, token_endpoint: `${issuer}/token?tenant=a` };
        expect(Metadata.read(answered(JSON.stringify(queried)), issuer).tokenEndpoint()).toBe(
            `${issuer}/token?tenant=a`,
        );
        expect(read({ issuer, scopes_supported: 'openid' })).toBe('malformed');
        expect(read({ issuer, scopes_supported: ['openid', 1] })).toBe('malformed');
        expect(read({ issuer, authorization_response_iss_parameter_supported: 'yes' })).toBe(
            'malformed',
        );
        expect(kindOf(() => Metadata.read({ status: 404, headers: [], body: '' }, issuer))).toBe(
            'refused',
        );
    });

    test('takes plain http elsewhere only where it is allowed to', () => {
        const plain = 'http://i.example';
        const body = answered(JSON.stringify({ issuer: plain, token_endpoint: `${plain}/token` }));
        expect(kindOf(() => Metadata.read(body, plain))).toBe('bad_url');
        expect(Metadata.readAllowingHttp(body, plain).tokenEndpoint()).toBe(`${plain}/token`);
    });
});
