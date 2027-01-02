import { inspect } from 'node:util';

import { utf8 } from '@nightworksio/lunarlight-shared';
import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { type Algorithm, compact, signingInput } from '@nightworksio/lunarlight-crypto';
import { verify } from '@nightworksio/lunarlight-crypto-rustcrypto';
import type { HttpResponse } from '@nightworksio/lunarlight-http';
import { Secret } from '@nightworksio/lunarlight-secret';
import { describe, expect, test } from 'vitest';

import { kindOf, rejected, thrown } from '../../tools/thrown.ts';
import {
    type AccessToken,
    AccessTokens,
    Failure,
    JwkSigner,
    Metadata,
    ProviderKeys,
    Refused,
    type RefusedKind,
    type Tell,
    TokenForm,
    type Written,
    bearerStatus,
} from '../src/index.ts';
import { IN_AN_ID_TOKEN } from '../src/token-form.ts';
import { auth0, keycloak, microsoft, okta } from '../src/vendors.ts';

const ISSUER = 'https://id.example';
const API = 'https://api.example';
const HEADER = { typ: 'at+jwt', alg: 'EdDSA', kid: 'one' };
const CLAIMS = {
    iss: ISSUER,
    aud: API,
    sub: 'u1',
    client_id: 'app',
    jti: 'id-1',
    iat: 1000,
    exp: 2000,
    scope: 'notes:read  notes:write',
};

/** RFC 8037's key of appendix A.1. */
const SIGNER = JwkSigner.of(
    Secret.of(
        JSON.stringify({
            kty: 'OKP',
            crv: 'Ed25519',
            d: 'nWGxne_9WmC6hEr0kuwsxERJxWl7MmkZcDusAxyuf2A',
            x: '11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo',
        }),
    ),
);

/** What the issuer publishes: the key that signs, named `one`. */
const PUBLISHED: HttpResponse = {
    status: 200,
    headers: [],
    body: JSON.stringify({
        keys: [
            {
                kty: 'OKP',
                crv: 'Ed25519',
                kid: 'one',
                x: '11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo',
            },
        ],
    }),
};

const keysOf = (issuer: string) =>
    new ProviderKeys(
        Metadata.read(
            {
                status: 200,
                headers: [],
                body: JSON.stringify({ issuer, jwks_uri: `${issuer}/keys` }),
            },
            issuer,
        ),
    );

const api = (algorithms: readonly Algorithm[] = ['Ed25519'], leeway?: number) =>
    new AccessTokens({
        issuers: [keysOf(ISSUER)],
        audiences: [API],
        algorithms,
        ...(leeway === undefined ? {} : { leeway }),
    });

/** The token of `header` and `claims`, signed. */
async function token(claims: object = CLAIMS, header: object = HEADER): Promise<string> {
    const input = signingInput(utf8(JSON.stringify(header)), utf8(JSON.stringify(claims)));
    return compact(input, await SIGNER.sign('Ed25519', utf8(input)));
}

/** What `tokens` makes of `presented` at 1500, its issuer answering `answer`, and where it was asked. */
async function checked(
    tokens: AccessTokens,
    presented: string,
    answer?: HttpResponse,
): Promise<{ readonly asked: readonly string[]; readonly came: Promise<AccessToken> }> {
    const asked: string[] = [];
    const came = tokens.check(
        (request) => {
            asked.push(request.url.expose());
            if (answer === undefined) {
                throw new Error('nothing answered');
            }
            return answer;
        },
        new StoppedClock(new Date(1_500_000)),
        verify,
        presented,
    );
    await came.catch(() => undefined);
    return { asked, came };
}

/** Why `tokens` refuses `presented`, with its issuer asked for nothing. */
async function unasked(tokens: AccessTokens, presented: string): Promise<unknown> {
    const { asked, came } = await checked(tokens, presented, PUBLISHED);
    expect(asked).toEqual([]);
    return ((await rejected(came)) as Refused).kind;
}

describe('a JWT access token', () => {
    test('of a named issuer for this API is taken, and says what it claims', async () => {
        const claims = {
            ...CLAIMS,
            acr: '2',
            roles: ['admin'],
            groups: [{ value: 'g1', display: 'Guides' }],
        };
        const { asked, came } = await checked(api(), await token(claims), PUBLISHED);
        const says = await came;
        expect(asked).toEqual(['https://id.example/keys']);
        expect([says.issuer, says.audiences, says.subject, says.clientId, says.id]).toEqual([
            ISSUER,
            [API],
            'u1',
            'app',
            'id-1',
        ]);
        expect([says.issued, says.expires]).toEqual([new Date(1_000_000), new Date(2_000_000)]);
        expect([says.scopes, says.roles, says.groups, says.entitlements]).toEqual([
            ['notes:read', 'notes:write'],
            ['admin'],
            ['g1'],
            [],
        ]);
        expect([says.claim('acr'), says.claim('exp'), says.claim('amr')]).toEqual([
            '2',
            undefined,
            undefined,
        ]);
        says.granted([]);
        says.granted(['notes:write', 'notes:read']);
        expect(
            kindOf(() => {
                says.granted(['notes:read', 'admin']);
            }),
        ).toBe('insufficient_scope');
    });

    test('is shown with nothing of a person', async () => {
        const { came } = await checked(api(), await token(), PUBLISHED);
        const says = await came;
        expect(JSON.parse(JSON.stringify(says))).toEqual({
            issuer: ISSUER,
            audiences: [API],
            clientId: 'app',
            scopes: ['notes:read', 'notes:write'],
            expires: '1970-01-01T00:33:20.000Z',
            subject: '[REDACTED]',
        });
        expect(inspect(says)).toContain('AccessToken {');
        expect(inspect(says)).not.toContain('u1');
    });

    test('says it is one, as an ID token does not', async () => {
        for (const typ of ['application/at+jwt', 'AT+JWT']) {
            const { came } = await checked(
                api(),
                await token(CLAIMS, { ...HEADER, typ }),
                PUBLISHED,
            );
            expect((await came).subject).toBe('u1');
        }
        for (const typ of [undefined, 'JWT', 'text/at+jwt', 'xat+jwt', 'at+jwtx', 'atjwt', 1]) {
            expect([typ, await unasked(api(), await token(CLAIMS, { ...HEADER, typ }))]).toEqual([
                typ,
                'wrong_type',
            ]);
        }
    });

    test('is signed with an algorithm of the API, never a shared secret', async () => {
        const good = await token();
        expect(await unasked(api([]), good)).toBe('wrong_algorithm');
        expect(await unasked(api(['EcdsaP256Sha256']), good)).toBe('wrong_algorithm');
        const shared = await token(CLAIMS, { ...HEADER, alg: 'HS256' });
        expect(await unasked(api(['HmacSha256', 'Ed25519']), shared)).toBe('wrong_algorithm');
    });

    test('that cannot pass has no key asked for', async () => {
        const without = (name: string) =>
            Object.fromEntries(Object.entries(CLAIMS).filter(([claim]) => claim !== name));
        const cases: readonly (readonly [object, RefusedKind])[] = [
            [{ ...CLAIMS, iss: `${ISSUER}/` }, 'wrong_issuer'],
            [{ ...CLAIMS, aud: ISSUER }, 'wrong_audience'],
            [{ ...CLAIMS, aud: [] }, 'wrong_audience'],
            [without('aud'), 'wrong_audience'],
            [{ ...CLAIMS, exp: 1440 }, 'expired'],
            [{ ...CLAIMS, iat: 1561 }, 'not_yet_valid'],
            [{ ...CLAIMS, nbf: 1561 }, 'not_yet_valid'],
            [{ ...CLAIMS, cnf: {} }, 'bound'],
            [{ ...CLAIMS, sub: '' }, 'malformed'],
            ...['iss', 'sub', 'client_id', 'jti', 'iat', 'exp'].map(
                (name) => [without(name), 'malformed'] as const,
            ),
            ...[
                { exp: '2000' },
                { exp: -1 },
                { exp: 1e21 },
                { exp: 253_402_207_201 },
                { scope: [] },
                { aud: [1] },
                { aud: 1 },
                { roles: 'admin' },
                { groups: [1] },
                { groups: [{ display: 'a' }] },
            ].map((wrong) => [{ ...CLAIMS, ...wrong }, 'malformed'] as const),
        ];
        for (const [claims, kind] of cases) {
            expect([claims, await unasked(api(), await token(claims))]).toEqual([claims, kind]);
        }
        expect(await unasked(api(), 'a.b')).toBe('malformed');
        const [head, body] = (await token()).split('.');
        expect(await unasked(api(), `${String(head)}.${String(body)}.`)).toBe('malformed');
    });

    test('holds to the last second of its leeway, and its fraction is passed over', async () => {
        for (const claims of [
            { ...CLAIMS, exp: 1441 },
            { ...CLAIMS, iat: 1560, nbf: 1560.75 },
            { ...CLAIMS, exp: 253_402_207_200 },
        ]) {
            const { came } = await checked(api(), await token(claims), PUBLISHED);
            expect((await came).subject).toBe('u1');
        }
        expect(await unasked(api(['Ed25519'], 0), await token({ ...CLAIMS, exp: 1500 }))).toBe(
            'expired',
        );
        expect(thrown(() => api(['Ed25519'], -1))).toEqual(
            new RangeError('a leeway is not negative'),
        );
        expect(thrown(() => api(['Ed25519'], Number.NaN))).toBeInstanceOf(RangeError);
    });

    test('is checked by the keys of the issuer it names among those of the API', async () => {
        const other = 'https://other.example';
        const both = new AccessTokens({
            issuers: [keysOf(ISSUER), keysOf(other)],
            audiences: [API, 'notes'],
            algorithms: ['Ed25519'],
        });
        expect(both.issuers()).toEqual([ISSUER, other]);
        const presented = await token({ ...CLAIMS, iss: other, aud: ['x', 'notes'] });
        const { asked, came } = await checked(both, presented, PUBLISHED);
        expect(asked).toEqual(['https://other.example/keys']);
        expect((await came).issuer).toBe(other);
    });

    test('that is forged, or names a key that is not there, is refused', async () => {
        const signature = (await token()).split('.')[2];
        const raised = (await token({ ...CLAIMS, scope: 'admin' })).split('.');
        const forged = `${String(raised[0])}.${String(raised[1])}.${String(signature)}`;
        const unknown = await token(CLAIMS, { ...HEADER, kid: 'two' });
        for (const [presented, kind] of [
            [forged, 'wrong_signature'],
            [unknown, 'unknown_key'],
        ] as const) {
            const { came } = await checked(api(), presented, PUBLISHED);
            const refused = (await rejected(came)) as Refused;
            expect([refused.kind, refused.unchecked]).toEqual([kind, undefined]);
        }
    });

    test('whose issuer does not answer is unchecked, and is not called bad', async () => {
        const { came } = await checked(api(), await token());
        const refused = (await rejected(came)) as Refused;
        expect([refused.name, refused.kind, refused.unchecked?.kind]).toEqual([
            'Refused',
            'unchecked',
            'unanswered',
        ]);
        expect(refused.fault).toBeUndefined();
        expect(refused.message).toBe(
            'the access token could not be checked: nothing answered the request',
        );
        expect(refused.cause).toBe(refused.unchecked);
        expect(JSON.parse(JSON.stringify(refused.said))).toEqual({
            id: 'oauth.refused.unchecked',
            arguments: { reason: { id: 'oauth.reason.unanswered', arguments: {} } },
        });
    });

    test('that meets a fault that is no refusal hands it on', async () => {
        const fault = new TypeError('no time');
        const throwing = {
            now: () => {
                throw fault;
            },
        };
        const send = () => PUBLISHED;
        expect(await rejected(api().check(send, throwing, verify, await token()))).toBe(fault);
    });
});

describe('a form of its own', () => {
    const OTHER = 'https://other.example';
    const header = { typ: 'JWT', alg: 'EdDSA', kid: 'one' };
    const { client_id: azp, ...shared } = CLAIMS;
    const claims = { ...shared, azp };
    const of = (tells: readonly Tell[], written?: Written, client = 'azp', issuer = ISSUER) =>
        new AccessTokens({
            issuers: [{ keys: keysOf(issuer), form: TokenForm.plain(client, tells, written) }],
            audiences: [API],
            algorithms: ['Ed25519'],
        });

    test('is of the issuer it was named for, and of no other', async () => {
        const both = new AccessTokens({
            issuers: [
                keysOf(ISSUER),
                { keys: keysOf(OTHER), form: TokenForm.plain('azp', ['audience']) },
            ],
            audiences: [API],
            algorithms: ['Ed25519'],
        });
        expect(both.issuers()).toEqual([ISSUER, OTHER]);
        const foreign = await token({ ...claims, iss: OTHER }, header);
        const { asked, came } = await checked(both, foreign, PUBLISHED);
        expect(asked).toEqual(['https://other.example/keys']);
        expect((await came).clientId).toBe('app');
        expect(await unasked(both, await token(claims, header))).toBe('wrong_type');
        expect(await unasked(both, await token(claims))).toBe('malformed');
    });

    test('says what its typ may be, as freely as any media type is written', async () => {
        for (const typ of [undefined, 'jwt', 'application/JWT', 'at+jwt']) {
            const { came } = await checked(
                of(['audience']),
                await token(claims, { ...header, typ }),
                PUBLISHED,
            );
            expect((await came).subject).toBe('u1');
        }
        for (const typ of ['', 'xjwt', 'jwtx', 'text/jwt', 'logout+jwt']) {
            const presented = await token(claims, { ...header, typ });
            expect([typ, await unasked(of(['audience']), presented)]).toEqual([typ, 'wrong_type']);
        }
    });

    test('takes a token that any one thing it names tells apart, and no other', async () => {
        const own = { ...claims, aud: ['app', API] };
        const api = of(['audience', { claim: 'grant' }, { claim: 'use', text: 'access' }]);
        for (const told of [claims, { ...own, grant: [] }, { ...own, use: 'access' }]) {
            const { came } = await checked(api, await token(told, header), PUBLISHED);
            expect((await came).subject).toBe('u1');
        }
        for (const untold of [
            own,
            { ...own, use: 'id' },
            { ...own, use: ['access'] },
            { ...own, grant: null },
            { ...claims, azp: '' },
            { ...claims, azp: undefined },
            { ...claims, nonce: 'n' },
            { ...claims, at_hash: 'h' },
            { ...claims, c_hash: 'h' },
        ]) {
            const kind = await unasked(api, await token(untold, header));
            expect([untold, kind]).toEqual([untold, 'wrong_type']);
        }
    });

    test('has each claim where it says', async () => {
        const api = of(
            ['audience'],
            { id: 'uti', scopes: 'scp', listed: true, roles: ['access', 'roles'] },
            'cid',
        );
        const bare = { ...shared, cid: 'web', uti: 'u-1', roles: ['no'] };
        const elsewhere = { ...bare, scp: ['a b'] };
        const access = { roles: ['editor'] };
        const { came } = await checked(
            api,
            await token({ ...elsewhere, access }, header),
            PUBLISHED,
        );
        const says = await came;
        expect([says.clientId, says.id, says.scopes, says.roles]).toEqual([
            'web',
            'u-1',
            ['a b'],
            ['editor'],
        ]);
        for (const none of [{}, { access: 'editor' }, { access: {} }]) {
            const { came: read } = await checked(
                api,
                await token({ ...bare, ...none }, header),
                PUBLISHED,
            );
            expect([(await read).scopes, (await read).roles]).toEqual([[], []]);
        }
        for (const wrong of [
            { ...elsewhere, scp: 'a' },
            { ...elsewhere, uti: undefined },
            { ...elsewhere, access: { roles: 'editor' } },
        ]) {
            expect(await unasked(api, await token(wrong, header))).toBe('malformed');
        }
        const { came: read } = await checked(
            of(['audience'], { id: null, roles: [] }),
            await token({ ...claims, roles: ['a'] }, header),
            PUBLISHED,
        );
        expect([(await read).id, (await read).roles]).toEqual([undefined, []]);
        const deep = of(['audience'], { id: null, roles: ['access', 'app', 'roles'] });
        for (const [access, held] of [
            [{ app: { roles: ['editor'] } }, ['editor']],
            ['editor', []],
        ]) {
            const { came: found } = await checked(
                deep,
                await token({ ...claims, access }, header),
                PUBLISHED,
            );
            expect((await found).roles).toEqual(held);
        }
    });

    test('changes nothing else that is asked', async () => {
        const api = of(['audience']);
        const cases: readonly (readonly [object, RefusedKind])[] = [
            [{ ...claims, aud: 'https://x.example' }, 'wrong_audience'],
            [{ ...claims, exp: 1440 }, 'expired'],
            [{ ...claims, cnf: {} }, 'bound'],
            [{ ...claims, sub: undefined }, 'malformed'],
        ];
        for (const [made, kind] of cases) {
            expect(await unasked(api, await token(made, header))).toBe(kind);
        }
        const apart = of(['audience'], { neverFor: ['https://x.example', API] });
        expect(await unasked(apart, await token(claims, header))).toBe('wrong_audience');
    });

    test('is refused where it cannot tell an ID token apart, or is of no issuer', () => {
        const refused = (...made: Parameters<typeof of>) => kindOf(() => of(...made));
        expect(refused([])).toBe('bad_setting');
        for (const claim of [...IN_AN_ID_TOKEN, '']) {
            // Another that is enough alone does not make up for it, as either lets a token pass.
            expect([claim, refused(['audience', { claim }])]).toEqual([claim, 'bad_setting']);
            expect(refused([{ claim, text: 'a' }])).toBe('bad_setting');
        }
        for (const written of [
            { id: '' },
            { scopes: '' },
            { roles: ['a', ''] },
            { issuer: OTHER },
        ]) {
            expect([written, refused(['audience'], written)]).toEqual([written, 'bad_setting']);
        }
        expect(refused(['audience'], {}, '')).toBe('bad_setting');
        for (const template of [`${ISSUER}/{tenantid}`, `${ISSUER}/{`, `${ISSUER}/}`]) {
            expect(refused(['audience'], {}, 'azp', template)).toBe('bad_setting');
        }
        expect(of(['audience'], { issuer: ISSUER }).issuers()).toEqual([ISSUER]);
    });

    test('of a vendor is of the one issuer it is made for, where it is made for one', () => {
        const suits = (form: TokenForm, issuer: string) =>
            new AccessTokens({
                issuers: [{ keys: keysOf(issuer), form }],
                audiences: [API],
                algorithms: ['Ed25519'],
            }).issuers();
        expect(suits(keycloak.tokenForm(), ISSUER)).toEqual([ISSUER]);
        expect(suits(auth0.tokenForm(), ISSUER)).toEqual([ISSUER]);
        const server = 'https://example.okta.com/oauth2/default';
        expect(suits(okta.tokenForm(server), server)).toEqual([server]);
        expect(kindOf(() => suits(okta.tokenForm(server), ISSUER))).toBe('bad_setting');

        const id = 'aaaabbbb-0000-cccc-1111-dddd2222eeee';
        for (const cloud of microsoft.Cloud.ALL) {
            const form = microsoft.tokenForm(cloud, microsoft.Tenant.of(id));
            const issuer = cloud.issuer(microsoft.Tenant.of(id)) ?? '';
            expect(suits(form, issuer)).toEqual([issuer]);
            expect(kindOf(() => suits(form, ISSUER))).toBe('bad_setting');
            expect(form.isApart(['x', cloud.graph()])).toBe(true);
            expect(form.isApart(['x', id])).toBe(false);
        }
    });

    test("of Keycloak reads an API's own roles where it is told to", () => {
        const roles = ['resource_access', 'notes-api', 'roles'];
        expect(keycloak.tokenForm(roles).roles).toEqual(roles);
        expect(keycloak.tokenForm().roles).toEqual(['realm_access', 'roles']);
    });
});

describe('a refusal', () => {
    test('says what is wrong, and tells a client a missing scope from a bad token alone', () => {
        const says = {
            malformed: 'the access token is not written as its specification writes it',
            wrong_type: 'the token does not say it is an access token',
            wrong_algorithm: 'the access token is signed with an algorithm that is not accepted',
            wrong_issuer: 'the access token is of no issuer that is accepted',
            bound: 'the access token is bound to a key, whose proof is not checked',
            wrong_audience: 'the access token is not meant for this API',
            expired: 'the access token has expired',
            not_yet_valid: 'the access token is not valid yet',
            unknown_key: 'the access token names a key its issuer does not publish',
            unfit_key: 'the key the access token names does not fit how it is signed',
            wrong_signature: "the access token's signature is not its key's",
            inactive: "the access token's issuer says it is not active",
            insufficient_scope: 'the access token lacks a scope that is asked for',
        };
        for (const [kind, message] of Object.entries(says)) {
            const refused = new Refused(kind as keyof typeof says);
            const fault = kind === 'insufficient_scope' ? kind : 'invalid_token';
            expect([refused.kind, refused.message, refused.fault]).toEqual([kind, message, fault]);
            expect([refused.unchecked, refused.cause]).toEqual([undefined, undefined]);
            expect(refused.said.id).toBe(`oauth.refused.${kind}`);
        }
    });

    test("of a key that is not there is the token's, and any other failure is not", () => {
        for (const kind of ['unknown_key', 'unfit_key'] as const) {
            expect(Refused.of(new Failure(kind)).kind).toBe(kind);
        }
        const busy = new Failure('busy');
        expect([Refused.of(busy).kind, Refused.of(busy).unchecked]).toEqual(['unchecked', busy]);
        expect(bearerStatus(Refused.of(busy).fault)).toBe(401);
    });
});
