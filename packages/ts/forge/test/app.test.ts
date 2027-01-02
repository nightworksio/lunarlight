import { inspect } from 'node:util';

import { secondIn } from '@nightworksio/lunarlight-shared';
import { CryptoError, type Sign } from '@nightworksio/lunarlight-crypto';
import { Secret } from '@nightworksio/lunarlight-secret';
import { describe, expect, test } from 'vitest';

import {
    APP_JWT_LASTS,
    Api,
    App,
    ForgeError,
    type HttpRequest,
    type HttpResponse,
    type Installation,
    MOST_APP_JWT,
    MOST_TOKEN_REPOSITORIES,
    Moment,
    Narrowing,
    Token,
} from '../src/index.ts';
import { kindOf } from './thrown.ts';

/** GitHub's API, carrying the app's JWT. */
const asserted = Api.github().token(Token.access(Secret.of('header.claims.signature')));

/** The moment `text` writes. */
function at(text: string): Moment {
    const moment = Moment.parse(text);
    if (moment === undefined) {
        throw new TypeError(`no moment ${text}`);
    }
    return moment;
}

/** The claims of the signing input `input`. */
function claims(input: string): unknown {
    const [, payload = ''] = input.split('.');
    return JSON.parse(Buffer.from(payload, 'base64url').toString('utf8')) as unknown;
}

/** What answers each request with the next of `answers`, a status and a body. */
function answering(
    ...answers: (readonly [number, string])[]
): (asked: HttpRequest) => HttpResponse {
    let next = 0;
    return () => {
        const [status, body] = answers[next] ?? [500, ''];
        next += 1;
        return { status, headers: [], body };
    };
}

describe('an app', () => {
    test('asserts itself with a JWT issued a minute back, lasting whole seconds up to ten minutes', () => {
        const app = App.of('Iv23liABCDEF');
        expect([app.issuer(), app.lasts()]).toEqual(['Iv23liABCDEF', APP_JWT_LASTS]);
        const now = at('2026-11-16T12:00:00.750Z');
        const exp = (lasts: number): number =>
            (claims(App.of('1').lasting(lasts).signingInput(now)) as { exp: number }).exp -
            secondIn(now.epochNanoseconds);
        expect([exp(120), exp(120.9), exp(3600), exp(0), exp(-5), exp(Number.NaN)]).toEqual([
            120, 120, 600, 1, 1, 1,
        ]);
        expect(App.of('1').lasting(Number.POSITIVE_INFINITY).lasts()).toBe(MOST_APP_JWT);
    });

    test('without an issuer, or at the ends of time, is refused', async () => {
        expect(kindOf(() => App.of('').signingInput(at('2026-01-01T00:00:00Z')))).toBe('empty');
        expect(kindOf(() => App.of('1').signingInput(at('-009999-01-02T01:59:59Z')))).toBe(
            'unsigned',
        );
        expect(kindOf(() => App.of('1').signingInput(at('9999-12-30T22:00:00Z')))).toBe('unsigned');
        // An Invalid Date is no time, and no moment is made of it to sign a JWT at.
        expect(() => Moment.of(new Date(Number.NaN))).toThrow(RangeError);
        const never = await App.of('1')
            .sign(
                () => Promise.resolve(new Uint8Array()),
                undefined as never,
                at('9999-12-30T22:00:00Z'),
            )
            .catch((error: unknown) => (error as ForgeError).kind);
        expect(never).toBe('unsigned');
        const refused = new ForgeError('unsigned');
        expect(refused.message).toBe("the app's JWT could not be signed");
        expect(refused.crypto).toBeUndefined();
        const signer: Sign = () =>
            Promise.reject(new CryptoError('wrong_key', undefined, 'RsaPkcs1Sha256'));
        const thrown = await App.of('1')
            .sign(signer, undefined as never, at('2026-01-01T00:00:00Z'))
            .catch((error: unknown) => error);
        expect(thrown).toBeInstanceOf(ForgeError);
        expect((thrown as ForgeError).kind).toBe('unsigned');
        expect((thrown as ForgeError).crypto).toBeInstanceOf(CryptoError);
        expect((thrown as ForgeError).message).toMatch(/^the app's JWT could not be signed: ./);
        const odd: Sign = () => Promise.reject(new Error('no'));
        const said = await App.of('1')
            .sign(odd, undefined as never, at('2026-01-01T00:00:00Z'))
            .catch((error: unknown) => error);
        expect((said as ForgeError).message).toBe("the app's JWT could not be signed: no");
        const empty = await App.of('')
            .sign(odd, undefined as never, at('2026-01-01T00:00:00Z'))
            .catch((error: unknown) => error);
        expect((empty as ForgeError).kind).toBe('empty');
    });
});

describe('an installation', () => {
    test('is asked of GitHub alone', () => {
        for (const api of [Api.gitlab(), Api.codeberg()]) {
            expect(kindOf(() => api.installation({ id: 1 }))).toBe('unsupported');
            expect(kindOf(() => api.installationToken(1))).toBe('unsupported');
            expect(kindOf(() => api.revokeInstallationToken())).toBe('unsupported');
        }
        expect(kindOf(() => asserted.installation({ id: -1 }))).toBe('bad_name');
        expect(kindOf(() => asserted.installation({ id: 1.5 }))).toBe('bad_name');
        expect(kindOf(() => asserted.installationToken(-1))).toBe('bad_name');
    });

    test('of an owner is asked of the organization, then the user, and again when started again', async () => {
        const flow = asserted.installation({ owner: 'o' });
        expect(flow.start().url.expose()).toBe('https://api.github.com/orgs/o/installation');
        const next = flow.answer({ status: 404, headers: [], body: '{}' });
        expect(next.act === 'send' && next.request.url.expose()).toBe(
            'https://api.github.com/users/o/installation',
        );
        expect(flow.answer({ status: 404, headers: [], body: '{}' })).toEqual({
            act: 'done',
            found: undefined,
        });
        flow.start();
        expect(flow.answer({ status: 404, headers: [], body: '{}' }).act).toBe('send');
        const found = await asserted
            .installation({ owner: 'o' })
            .run(answering([404, '{}'], [200, '{"id":3,"app_id":4}']));
        expect([found?.id(), found?.app(), found?.account(), found?.permissions()]).toEqual([
            3,
            4,
            undefined,
            [],
        ]);
    });

    test('is on an account by its login, or on an enterprise by its slug', async () => {
        const on = (account: object): Promise<Installation | undefined> =>
            asserted
                .installation({ id: 1 })
                .run(answering([200, JSON.stringify({ id: 4, app_id: 2, account })]));
        const enterprise = await on({ id: 42, slug: 'octo-business', name: 'Octo Business' });
        expect(enterprise?.account()).toBeUndefined();
        expect(enterprise?.enterprise()).toEqual({
            id: 42,
            slug: 'octo-business',
            name: 'Octo Business',
        });
        const bare = await on({ slug: 'octo-business' });
        expect(bare?.enterprise()).toEqual({
            id: undefined,
            slug: 'octo-business',
            name: undefined,
        });
        const account = await on({ login: 'acme', slug: 'acme' });
        expect(account?.account()?.login()).toBe('acme');
        expect(account?.enterprise()).toBeUndefined();
        const neither = await on({ id: 42, name: 'Octo Business' }).catch(
            (error: unknown) => (error as ForgeError).kind,
        );
        expect(neither).toBe('malformed');
    });

    test('names its permissions by name, as Rust orders a map', async () => {
        const found = await asserted
            .installation({ id: 1 })
            .run(
                answering([
                    200,
                    '{"id":1,"permissions":{"é":"read","z":"write","ab":"read","a":"read","a":"write"}}',
                ]),
            );
        // A name before one it begins.
        expect(found?.permissions()).toEqual([
            ['a', 'write'],
            ['ab', 'read'],
            ['z', 'write'],
            ['é', 'read'],
        ]);
        for (const body of [
            '{"id":1,"permissions":[]}',
            '{"id":1,"permissions":{"a":null}}',
            '{"id":1,"permissions":null}',
        ]) {
            const refused = await asserted
                .installation({ id: 1 })
                .run(answering([200, body]))
                .catch((error: unknown) => (error as ForgeError).kind);
            expect(refused).toBe('malformed');
        }
    });
});

describe('a token', () => {
    test('is narrowed only as GitHub takes it', () => {
        const narrowing = new Narrowing();
        expect([narrowing.whole(), narrowing.repository('r').whole()]).toEqual([true, false]);
        expect(new Narrowing().repositoryId(1).whole()).toBe(false);
        expect(new Narrowing().permission('a', 'read').whole()).toBe(false);
        const refused = (asked: Narrowing) => kindOf(() => asserted.installationToken(9, asked));
        expect(refused(new Narrowing().repositoryId(-1))).toBe('bad_name');
        expect(refused(new Narrowing().repository('r'.repeat(1025)))).toBe('bad_name');
        expect(refused(new Narrowing().repository('r'.repeat(1024)))).toBeUndefined();
        expect(refused(new Narrowing().repository('.'))).toBe('bad_name');
        expect(refused(new Narrowing().permission('', 'read'))).toBe('bad_name');
        let most = new Narrowing();
        for (let id = 0; id < MOST_TOKEN_REPOSITORIES; id += 1) {
            most = most.repositoryId(id);
        }
        expect(refused(most)).toBeUndefined();
        expect(refused(most.repositoryId(MOST_TOKEN_REPOSITORIES))).toBe('too_many');
        expect(asserted.installationToken(9).start().body).toBeUndefined();
        // GitHub takes a repository's name in either case, so one named twice so is named twice.
        expect(refused(new Narrowing().repository('r').repository('R'))).toBe('too_many');
    });

    test('asks for its permissions in the order they are named, a name that reads as a number too', () => {
        const asked = new Narrowing()
            .repository('Hello-World')
            .repositoryId(1)
            .permission('2', 'read')
            .permission('10', 'write')
            .permission('1', 'read');
        expect(asserted.installationToken(9, asked).start().body).toBe(
            '{"repositories":["Hello-World"],"repository_ids":[1],"permissions":{"2":"read","10":"write","1":"read"}}',
        );
    });

    test('is read with its expiry, shows no token where it is printed, and is revoked with itself', async () => {
        const made = await asserted
            .installationToken(9)
            .run(
                answering([
                    201,
                    '{"token":"t0ken","expires_at":"2026-01-01T01:00:00Z","permissions":{"contents":"read"}}',
                ]),
            );
        expect([made.token().expose(), made.expires().toString(), made.selection()]).toEqual([
            't0ken',
            '2026-01-01T01:00:00Z',
            undefined,
        ]);
        expect(made.repositories()).toBeUndefined();
        expect(JSON.stringify(made)).not.toContain('t0ken');
        expect(inspect(made)).not.toContain('t0ken');
        expect(made.within(new Narrowing())).toBe(true);
        expect(made.within(new Narrowing().permission('contents', 'read'))).toBe(true);
        expect(made.within(new Narrowing().repository('r'))).toBe(false);
        const reaching = await asserted
            .installationToken(9)
            .run(
                answering([
                    201,
                    '{"token":"t","expires_at":"2026-01-01T01:00:00Z","repositories":[{"id":1,"name":"Hello-World","full_name":"o/Hello-World"}]}',
                ]),
            );
        // A name in either case of ASCII's, and no other letter that looks like one.
        for (const [name, within] of [
            ['hello-world', true],
            ['HELLO-WORLD', true],
            ['Hello-World', true],
            ['hello-worlds', false],
            ['\u212Aello-world', false],
        ] as const) {
            expect(reaching.within(new Narrowing().repository(name)), name).toBe(within);
        }
        // Each repository and each permission asked for is there, by name or by id.
        expect(reaching.within(new Narrowing().repositoryId(1))).toBe(true);
        expect(reaching.within(new Narrowing().repositoryId(1).repositoryId(2))).toBe(false);
        expect(reaching.within(new Narrowing().repository('hello-world').repository('x'))).toBe(
            false,
        );
        expect(
            made.within(
                new Narrowing().permission('contents', 'read').permission('issues', 'read'),
            ),
        ).toBe(false);
        expect(inspect(made)).toMatch(/^InstallationToken /);
        const nulled = await asserted
            .installationToken(9)
            .run(
                answering([
                    201,
                    '{"token":"t","expires_at":"2026-01-01T01:00:00Z","permissions":null}',
                ]),
            )
            .catch((error: unknown) => (error as ForgeError).kind);
        expect(nulled).toBe('malformed');
        const revoked = Api.github()
            .token(Token.access(Secret.of('t0ken')))
            .revokeInstallationToken();
        expect(revoked.start().method).toBe('DELETE');
        await expect(revoked.run(answering([204, '']))).resolves.toBeUndefined();
        const refused = await revoked
            .run(answering([401, '{"message":"Bad credentials"}']))
            .catch((error: unknown) => (error as ForgeError).kind);
        expect(refused).toBe('unauthorized');
    });
});
