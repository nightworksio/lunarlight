import { describe, expect, test } from 'vitest';

import { kindOf } from '../../tools/thrown.ts';
import { ENDPOINTS, Failure, LISTS, Metadata, WellKnown } from '../src/index.ts';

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

    /** What `read` throws, as the failure names it. */
    const refusal = (read: () => unknown) => {
        try {
            read();
        } catch (error) {
            const { kind, endpoint, fault, message } = error as Failure;
            return { kind, endpoint, fault, message };
        }
        throw new Error('nothing was refused');
    };

    test('names the endpoint a refusal is about, and what is wrong with its URL', () => {
        const read = (members: Record<string, unknown>) =>
            refusal(() => Metadata.read(answered(JSON.stringify(members)), issuer));
        expect(read({ issuer, token_endpoint: 'http://i.example/token' })).toEqual({
            kind: 'bad_url',
            endpoint: 'token_endpoint',
            fault: 'plain',
            message: 'a URL is not one a credential may be sent to, token_endpoint: plain',
        });
        expect(read({ issuer, jwks_uri: `${issuer}/keys#a` })).toMatchObject({
            endpoint: 'jwks_uri',
            fault: 'fragment',
        });
        expect(read({ issuer, token_endpoint: 1 })).toMatchObject({
            kind: 'malformed',
            endpoint: 'token_endpoint',
            fault: undefined,
        });
        expect(read({ issuer, scopes_supported: 'openid' })).toMatchObject({
            kind: 'malformed',
            endpoint: undefined,
        });
        expect(refusal(() => WellKnown.OPENID_CONFIGURATION.url('http://i.example'))).toMatchObject(
            {
                kind: 'bad_url',
                endpoint: undefined,
                fault: 'plain',
            },
        );
        expect(new Failure('bad_url').fault).toBeUndefined();
    });

    test('reads only the endpoints a caller names, and holds those to the rule', () => {
        const body = answered(
            JSON.stringify({
                issuer,
                authorization_endpoint: 'http://i.example/authorize',
                token_endpoint: 'https://user@i.example/token',
                jwks_uri: `${issuer}/keys`,
                pushed_authorization_request_endpoint: `${issuer}/par`,
            }),
        );
        expect(refusal(() => Metadata.read(body, issuer))).toMatchObject({
            endpoint: 'authorization_endpoint',
            fault: 'plain',
        });
        const keys = Metadata.readEndpoints(body, issuer, ['jwks_uri']);
        expect([keys.jwksUri(), keys.tokenEndpoint(), keys.authorizationEndpoint()]).toEqual([
            `${issuer}/keys`,
            undefined,
            undefined,
        ]);
        const named = Metadata.readEndpoints(body, issuer, [
            'pushed_authorization_request_endpoint',
            'jwks_uri',
            'jwks_uri',
            'end_session_endpoint',
        ]);
        expect(named.endpoint('pushed_authorization_request_endpoint')).toBe(`${issuer}/par`);
        expect(named.endpoint('end_session_endpoint')).toBeUndefined();
        expect(
            refusal(() => Metadata.readEndpoints(body, issuer, ['jwks_uri', 'token_endpoint'])),
        ).toMatchObject({ kind: 'bad_url', endpoint: 'token_endpoint', fault: 'login' });
        expect(Metadata.readEndpoints(body, issuer, []).jwksUri()).toBeUndefined();
        const plain = 'http://i.example';
        const elsewhere = answered(
            JSON.stringify({ issuer: plain, jwks_uri: `${plain}/keys`, token_endpoint: 'ftp://x' }),
        );
        expect(Metadata.readEndpointsAllowingHttp(elsewhere, plain, ['jwks_uri']).jwksUri()).toBe(
            `${plain}/keys`,
        );
        expect(refusal(() => Metadata.readEndpoints(elsewhere, plain, ['jwks_uri']))).toMatchObject(
            {
                endpoint: 'jwks_uri',
                fault: 'plain',
            },
        );
    });
});
