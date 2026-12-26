import { describe, expect, test } from 'vitest';

import { kindOf, thrown } from '../../tools/thrown.ts';
import {
    type Failure,
    MOST_ANSWER_BYTES,
    ProtectedResource,
    bearerChallenge,
    bearerStatus,
} from '../src/index.ts';

const API = 'https://api.example/notes';
const PATH = '/.well-known/oauth-protected-resource';

const answer = (document: unknown) => ({
    status: 200,
    headers: [],
    body: typeof document === 'string' ? document : JSON.stringify(document),
});

describe("an API's metadata", () => {
    test('is between its host and what follows it', () => {
        for (const [resource, url] of [
            ['https://a.example', `https://a.example${PATH}`],
            ['https://a.example/', `https://a.example${PATH}`],
            ['https://a.example/b/', `https://a.example${PATH}/b/`],
            ['https://a.example:8443/?b=c', `https://a.example:8443${PATH}?b=c`],
            ['https://a.example?b=/c', `https://a.example${PATH}?b=/c`],
        ] as const) {
            expect(ProtectedResource.of(resource).metadataUrl).toBe(url);
            const request = ProtectedResource.request(resource);
            expect([request.method, request.url.expose(), request.mostBytes]).toEqual([
                'GET',
                url,
                MOST_ANSWER_BYTES,
            ]);
        }
    });

    test('says what it was given, leaves out the rest, and is read back', () => {
        expect(ProtectedResource.of(API).document()).toBe(`{"resource":"${API}"}`);
        expect(ProtectedResource.of(API, { methods: [], scopes: [] }).document()).toBe(
            `{"resource":"${API}"}`,
        );
        const document = ProtectedResource.of(API, {
            issuers: ['https://id.example'],
            scopes: ['a', 'b'],
            methods: ['header', 'body', 'query'],
            name: 'Notes',
        }).document();
        expect(document).toBe(
            `{"resource":"${API}","authorization_servers":["https://id.example"],` +
                '"scopes_supported":["a","b"],' +
                '"bearer_methods_supported":["header","body","query"],"resource_name":"Notes"}',
        );
        const read = ProtectedResource.read(answer(document), API);
        expect(read).toEqual({
            resource: API,
            metadataUrl: `https://api.example${PATH}/notes`,
            issuers: ['https://id.example'],
            scopes: ['a', 'b'],
            methods: ['header', 'body', 'query'],
            name: 'Notes',
        });
        const asked = `${API}?v=2`;
        expect(ProtectedResource.read(answer({ resource: asked }), asked).resource).toBe(asked);
        const bare = ProtectedResource.read(answer({ resource: API }), API);
        expect([bare.issuers, bare.scopes, bare.methods, bare.name]).toEqual([
            [],
            [],
            undefined,
            undefined,
        ]);
    });

    test('is read for the API it was asked for alone, of the types it has', () => {
        const kind = (document: unknown) =>
            kindOf(() => ProtectedResource.read(answer(document), API));
        expect(kind({ resource: `${API}/` })).toBe('wrong_resource');
        expect(kind({})).toBe('wrong_resource');
        expect(kind({ resource: API, scopes_supported: 'a' })).toBe('malformed');
        expect(kind({ resource: API, bearer_methods_supported: [1] })).toBe('malformed');
        expect(kind({ resource: API, resource_name: 1 })).toBe('malformed');
        const plain = thrown(() =>
            ProtectedResource.read(
                answer({ resource: API, authorization_servers: ['http://id.example'] }),
                API,
            ),
        ) as Failure;
        expect([plain.kind, plain.endpoint, plain.fault]).toEqual([
            'bad_url',
            'authorization_servers',
            'plain',
        ]);
        expect(plain.message).toBe(
            'a URL is not one a credential may be sent to, authorization_servers: plain',
        );
        const other = thrown(() => ProtectedResource.read(answer({}), API)) as Failure;
        expect(other.message).toBe('the metadata names another API than the one it was asked for');
    });

    test('is of a URL a token may be sent to, and plain http where it is allowed', () => {
        const plain = 'http://api.example';
        for (const call of [
            () => ProtectedResource.of(plain),
            () => ProtectedResource.request(plain),
            () => ProtectedResource.read(answer({ resource: plain }), plain),
            () => ProtectedResource.of('https://api.example/#a'),
            () => ProtectedResource.of(API, { issuers: ['https://id.example?a'] }),
        ]) {
            expect(kindOf(call)).toBe('bad_url');
        }
        const allowed = ProtectedResource.of(plain, {
            issuers: ['http://id.example'],
            allowingHttp: true,
        });
        const read = ProtectedResource.readAllowingHttp(answer(allowed.document()), plain);
        expect(read.issuers).toEqual(['http://id.example']);
        expect(ProtectedResource.requestAllowingHttp(plain).url.expose()).toBe(allowed.metadataUrl);
    });

    test('names scopes and methods as their RFCs write them', () => {
        for (const described of [
            { scopes: ['a', 'b c'] },
            { scopes: [''] },
            { methods: ['header', 'cookie'] },
        ]) {
            expect(kindOf(() => ProtectedResource.of(API, described))).toBe('bad_setting');
        }
    });
});

describe('a challenge', () => {
    test('is written with what it has in one order', () => {
        expect(bearerChallenge()).toBe('Bearer');
        expect(
            bearerChallenge({
                resource: ProtectedResource.of('https://api.example/'),
                scopes: ['a', 'b'],
                fault: 'insufficient_scope',
                realm: String.raw`my "notes" \ files`,
            }),
        ).toBe(
            String.raw`Bearer realm="my \"notes\" \\ files", error="insufficient_scope", ` +
                `scope="a b", resource_metadata="https://api.example${PATH}"`,
        );
        expect(bearerChallenge({ realm: ' ~', scopes: ['!#[]~'] })).toBe(
            'Bearer realm=" ~", scope="!#[]~"',
        );
    });

    test('is answered with the status of its fault', () => {
        expect(bearerStatus()).toBe(401);
        expect(bearerStatus('invalid_request')).toBe(400);
        expect(bearerStatus('invalid_token')).toBe(401);
        expect(bearerStatus('insufficient_scope')).toBe(403);
    });

    test('holds nothing a field or a scope does not', () => {
        for (const realm of ['a\nb', 'café', '\u{7f}', 'a\n']) {
            expect(kindOf(() => bearerChallenge({ realm }))).toBe('bad_setting');
        }
        for (const scope of ['', 'a b', 'a"b', 'a\\b', 'é', 'a\n']) {
            expect(kindOf(() => bearerChallenge({ scopes: ['x', scope] }))).toBe('bad_setting');
        }
    });
});
