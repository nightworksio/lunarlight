// Whose account a token is, read as the Rust crate reads it: these hold each rule here, where the
// shared vectors hold the two to one answer.
import { inspect } from 'node:util';

import { assert, describe, expect, test } from 'vitest';

import {
    Api,
    FORGES,
    type HttpRequest,
    type HttpResponse,
    Limits,
    MOST_NUMBER,
    Token,
} from '../../forge/src/index.ts';
import { kindOf, refused } from '../../forge/test/thrown.ts';
import { headerIn, misdirected } from '../../http/src/index.ts';
import { partsOf } from '../../http/test/parts.ts';
import { Secret } from '../../secret/src/index.ts';
import { driven } from '../../tools/flows.ts';
import {
    FORGEJO_IDENTITY_SCOPES,
    GITHUB_IDENTITY_SCOPES,
    GITLAB_IDENTITY_SCOPES,
    type Identity,
    MOST_DISPLAY_NAME,
    MOST_EMAIL,
    MOST_EMAILS,
    MOST_LOGIN,
    identity,
    identityScopes,
} from '../src/index.ts';

/**
 * An account, as GitHub and Forgejo answer the token's own, each with the name the other writes
 * beside its own, and with what GitLab writes of an address, which neither is read for.
 */
const HUB =
    '{"id": 583231, "login": "octocat", "name": "The Octocat", "full_name": "Mona Lisa",' +
    ' "username": 7, "email": 7, "confirmed_at": 7}';

/** The one address of an account, primary and verified. */
const ONE = '[{"email": "octocat@example.com", "primary": true, "verified": true}]';

/** Every forge that lists an account's addresses apart from the account. */
const HUBS: readonly Api[] = [Api.github(), Api.codeberg()];

/** Every forge. */
const ALL: readonly Api[] = [...HUBS, Api.gitlab()];

/** An answer of `status` that says `body`. */
function said(status: number, body: string): HttpResponse {
    return { status, headers: [], body };
}

/**
 * What `api` finds in `answers`, handed over in turn, and each request it asked for; what it
 * refuses them with is thrown.
 */
function asked(api: Api, answers: HttpResponse[]): [Identity, HttpRequest[]] {
    const { sent, came } = driven(identity(api), answers.values());
    if (came !== undefined && 'found' in came) {
        return [came.found, sent];
    }
    if (came?.failed instanceof Error) {
        throw came.failed;
    }
    throw new Error('the flow asks for more');
}

/** What an account is read as: its number, login, name and address. */
function read(found: Identity): unknown[] {
    return [found.id(), found.login(), found.name(), found.email()];
}

/** The address `api` reads for an account whose addresses are `listed`. */
function listed(api: Api, addresses: string): string | undefined {
    return asked(api, [said(200, HUB), said(200, addresses)])[0].email();
}

/** What `api` reads of the account `body` alone: GitLab's whole answer, and the others' first. */
function accounted(api: Api, body: string): unknown[] {
    return read(asked(api, [said(200, body), said(200, '[]')])[0]);
}

/** The key `api`'s forge names an account's login by. */
function loginKey(api: Api): string {
    return api.forge() === 'gitlab' ? 'username' : 'login';
}

/** The key `api`'s forge names the name an account shows by. */
function nameKey(api: Api): string {
    return api.forge() === 'forgejo' ? 'full_name' : 'name';
}

/** A list of `count` addresses, none of them primary. */
function many(count: number): string {
    const one = '{"email": "a@example.com", "primary": false, "verified": true}';
    return `[${Array.from({ length: count }, () => one).join(',')}]`;
}

/** Where each of `requests` is sent. */
function urls(requests: readonly HttpRequest[]): string[] {
    return requests.map((request) => `${request.method} ${request.url.expose()}`);
}

describe('whose account a token is', () => {
    test("is asked of each forge its own way, and read into the forge's own names", () => {
        const [hub, first] = asked(Api.github(), [said(200, HUB), said(200, ONE)]);
        expect(urls(first)).toEqual([
            'GET https://api.github.com/user',
            'GET https://api.github.com/user/emails?per_page=100',
        ]);
        expect(read(hub)).toEqual([583231, 'octocat', 'The Octocat', 'octocat@example.com']);
        const [forgejo, sent] = asked(Api.codeberg(), [said(200, HUB), said(200, ONE)]);
        expect(urls(sent)).toEqual([
            'GET https://codeberg.org/api/v1/user',
            'GET https://codeberg.org/api/v1/user/emails',
        ]);
        expect(read(forgejo)).toEqual([583231, 'octocat', 'Mona Lisa', 'octocat@example.com']);
        const lab =
            '{"id": 7, "username": "ana", "name": "Ana", "email": "ana@example.com",' +
            ' "confirmed_at": "2012-05-23T09:05:22Z", "login": 7, "full_name": 7}';
        const [gitlab, one] = asked(Api.at('gitlab', 'https://git.example/api/v4'), [
            said(200, lab),
        ]);
        expect(urls(one)).toEqual(['GET https://git.example/api/v4/user']);
        expect(read(gitlab)).toEqual([7, 'ana', 'Ana', 'ana@example.com']);
    });

    test('is found by any HTTP client, as every flow is run', async () => {
        const answers = [said(200, HUB), said(200, ONE)];
        const found = await identity(Api.github()).run(() =>
            Promise.resolve(answers.shift() ?? said(500, '')),
        );
        expect(found.email()).toBe('octocat@example.com');
        expect(answers).toEqual([]);
    });

    test('names the scopes its token needs', () => {
        expect(GITHUB_IDENTITY_SCOPES).toEqual(['read:user', 'user:email']);
        expect(GITLAB_IDENTITY_SCOPES).toEqual(['read_user']);
        expect(FORGEJO_IDENTITY_SCOPES).toEqual(['read:user']);
        const scopes = FORGES.map((forge) => identityScopes(forge));
        expect(scopes).toEqual([
            GITHUB_IDENTITY_SCOPES,
            GITLAB_IDENTITY_SCOPES,
            FORGEJO_IDENTITY_SCOPES,
        ]);
    });
});

describe("an account's name", () => {
    test('is read where the account gave one', () => {
        for (const api of ALL) {
            const shown = (written: string): unknown =>
                accounted(
                    api,
                    `{"id": 1, "${loginKey(api)}": "a", "${nameKey(api)}": ${written}}`,
                )[2];
            expect(shown('"Ana"')).toBe('Ana');
            expect(shown('""')).toBeUndefined();
            expect(shown('null')).toBeUndefined();
            expect(kindOf(() => shown('7'))).toBe('malformed');
            expect(accounted(api, `{"id": 1, "${loginKey(api)}": "a"}`)).toEqual([
                1,
                'a',
                undefined,
                undefined,
            ]);
        }
    });
});

describe("an account's number", () => {
    test('is a whole number of none or more, no larger than every language reads', () => {
        for (const api of ALL) {
            const numbered = (written: string): unknown =>
                accounted(api, `{"id": ${written}, "${loginKey(api)}": "a"}`)[0];
            expect(numbered('0')).toBe(0);
            expect(numbered(String(MOST_NUMBER))).toBe(MOST_NUMBER);
            for (const written of ['-1', '1.5', '"7"', 'null', 'true', '[7]', '9007199254740992']) {
                expect(kindOf(() => numbered(written))).toBe('malformed');
            }
            expect(kindOf(() => accounted(api, `{"${loginKey(api)}": "a"}`))).toBe('malformed');
        }
    });
});

describe("an account's login and name", () => {
    test('are read as long as their caps, counted in bytes', () => {
        for (const api of ALL) {
            const of = (login: string, shown: string): unknown[] =>
                accounted(
                    api,
                    `{"id": 1, "${loginKey(api)}": "${login}", "${nameKey(api)}": "${shown}"}`,
                );
            const longest = 'a'.repeat(MOST_LOGIN);
            const widest = 'b'.repeat(MOST_DISPLAY_NAME);
            expect(of(longest, widest)).toEqual([1, longest, widest, undefined]);
            expect(kindOf(() => of(`${longest}a`, 'b'))).toBe('too_long');
            expect(kindOf(() => of('a', `${widest}b`))).toBe('too_long');
            // 512 characters of two bytes each are read, and one more is not.
            const accented = '\u00e9'.repeat(MOST_DISPLAY_NAME / 2);
            expect(of('a', accented)).toEqual([1, 'a', accented, undefined]);
            expect(kindOf(() => of('a', `${accented}\u00e9`))).toBe('too_long');
            for (const body of [
                `{"id": 1, "${loginKey(api)}": 7}`,
                `{"id": 1, "${loginKey(api)}": null}`,
                '{"id": 1}',
                '[{"id": 1}]',
                'not json',
            ]) {
                expect(kindOf(() => accounted(api, body))).toBe('malformed');
            }
        }
    });
});

describe('an address', () => {
    test('is taken only where it is both primary and verified', () => {
        for (const api of HUBS) {
            expect(listed(api, ONE)).toBe('octocat@example.com');
            expect(listed(api, '[]')).toBeUndefined();
            // The primary address is the one taken, wherever it is listed, and no other address
            // stands in for it.
            expect(
                listed(
                    api,
                    '[{"email": "old@example.com", "primary": false, "verified": true},' +
                        ' {"email": "octocat@example.com", "primary": true, "verified": true},' +
                        ' {"email": "", "primary": false, "verified": false}]',
                ),
            ).toBe('octocat@example.com');
            expect(
                listed(
                    api,
                    '[{"email": "new@example.com", "primary": true, "verified": false},' +
                        ' {"email": "old@example.com", "primary": false, "verified": true}]',
                ),
            ).toBeUndefined();
            expect(
                listed(api, '[{"email": "old@example.com", "primary": false, "verified": true}]'),
            ).toBeUndefined();
            // An address that is not taken is not held to what one is.
            expect(
                listed(api, '[{"email": "a b", "primary": true, "verified": false}]'),
            ).toBeUndefined();
            // No account has two primary addresses, verified or not.
            for (const second of ['true', 'false']) {
                const twice =
                    '[{"email": "a@example.com", "primary": true, "verified": true},' +
                    ` {"email": "b@example.com", "primary": true, "verified": ${second}}]`;
                expect(kindOf(() => listed(api, twice))).toBe('malformed');
            }
        }
    });

    test('that is taken is one a header carries', () => {
        for (const api of HUBS) {
            const of = (address: string): string | undefined =>
                listed(api, `[{"email": "${address}", "primary": true, "verified": true}]`);
            const longest = `${'a'.repeat(MOST_EMAIL - 12)}@example.com`;
            expect(of(longest)).toBe(longest);
            expect(kindOf(() => of(`a${longest}`))).toBe('too_long');
            expect(of('\u00e9@example.com')).toBe('\u00e9@example.com');
            for (const written of [
                '',
                'a b@example.com',
                String.raw`a@example.com\r\nBcc:b@example.com`,
                String.raw`a\u0000@example.com`,
                String.raw`a\u001f@example.com`,
                String.raw`a\u007f@example.com`,
                String.raw`a\u0085@example.com`,
                String.raw`a\u009f@example.com`,
            ]) {
                expect(kindOf(() => of(written))).toBe('malformed');
            }
            // The first past the controls, and the first past a space, are any other character.
            expect(of(String.raw`a\u00a0@example.com`)).toBe('a\u00a0@example.com');
            expect(of('a!@example.com')).toBe('a!@example.com');
        }
    });

    test('is one of a list read as far as its cap', () => {
        for (const api of HUBS) {
            expect(listed(api, many(MOST_EMAILS))).toBeUndefined();
            expect(kindOf(() => listed(api, many(MOST_EMAILS + 1)))).toBe('too_long');
            for (const body of [
                '{"email": "a@example.com", "primary": true, "verified": true}',
                '[["a@example.com", true, true]]',
                '[{"email": 7, "primary": false, "verified": false}]',
                '[{"email": null, "primary": false, "verified": false}]',
                '[{"primary": false, "verified": false}]',
                '[{"email": "a@example.com", "primary": "true", "verified": true}]',
                '[{"email": "a@example.com", "primary": 1, "verified": true}]',
                '[{"email": "a@example.com", "primary": null, "verified": true}]',
                '[{"email": "a@example.com", "verified": true}]',
                '[{"email": "a@example.com", "primary": true, "verified": "true"}]',
                '[{"email": "a@example.com", "primary": true, "verified": null}]',
                '[{"email": "a@example.com", "primary": true}]',
                '[{"email": "a@example.com", "primary": true, "primary": true, "verified": true}]',
                'null',
                'not json',
            ]) {
                expect(kindOf(() => listed(api, body))).toBe('malformed');
            }
        }
    });

    test("of GitLab's is taken where it says when it was confirmed", () => {
        const of = (rest: string): unknown =>
            accounted(Api.gitlab(), `{"id": 1, "username": "a"${rest}}`)[3];
        const at = '"confirmed_at": "2012-05-23T09:05:22.148+02:00"';
        expect(of(`, "email": "ana@example.com", ${at}`)).toBe('ana@example.com');
        expect(of(', "email": "ana@example.com"')).toBeUndefined();
        expect(of(', "email": "ana@example.com", "confirmed_at": null')).toBeUndefined();
        expect(of(`, ${at}`)).toBeUndefined();
        expect(of(`, "email": null, ${at}`)).toBeUndefined();
        expect(of('')).toBeUndefined();
        // An address that is not taken is not held to what one is.
        expect(of(', "email": "a b"')).toBeUndefined();
        const long = 'a'.repeat(MOST_EMAIL + 1);
        expect(of(`, "email": "${long}"`)).toBeUndefined();
        expect(kindOf(() => of(`, "email": "${long}", ${at}`))).toBe('too_long');
        for (const rest of [
            `, "email": "", ${at}`,
            `, "email": "a b@example.com", ${at}`,
            String.raw`, "email": "a\u0007@example.com", ` + at,
            `, "email": 7, ${at}`,
            ', "email": 7',
            ', "email": "ana@example.com", "confirmed_at": "yesterday"',
            ', "email": "ana@example.com", "confirmed_at": ""',
            ', "email": "ana@example.com", "confirmed_at": true',
            ', "confirmed_at": "yesterday"',
        ]) {
            expect(kindOf(() => of(rest))).toBe('malformed');
        }
    });
});

describe('a refusal', () => {
    test("is the forge's at either request, and shows nothing that reads as a credential", () => {
        const body = '{"message": "Bad credentials: password=hunter2"}';
        for (const [status, kind] of [
            [401, 'unauthorized'],
            [403, 'forbidden'],
            [404, 'answered'],
            [500, 'answered'],
        ] as const) {
            for (const api of ALL) {
                const error = refused(() => asked(api, [said(status, body)]));
                expect([error.kind, error.status]).toEqual([kind, status]);
                expect(`${error.said ?? ''} ${error.message}`).not.toContain('hunter2');
            }
            for (const api of HUBS) {
                const error = refused(() => asked(api, [said(200, HUB), said(status, body)]));
                expect([error.kind, error.status]).toEqual([kind, status]);
                expect(error.message).not.toContain('hunter2');
            }
        }
    });

    test('of an answer longer than is read names the limit that held', () => {
        for (const api of ALL) {
            const within = api.limits(new Limits().answer(9));
            expect(identity(within).start().mostBytes).toBe(9);
            const cut: HttpResponse = { status: 200, headers: [], body: null, mostBytes: 9 };
            const error = refused(() => asked(within, [cut]));
            expect([error.kind, error.mostBytes]).toEqual(['too_long', 9]);
        }
        for (const api of HUBS) {
            const within = api.limits(new Limits().answer(200));
            const cut: HttpResponse = { status: 200, headers: [], body: null, mostBytes: 200 };
            const error = refused(() => asked(within, [said(200, HUB), cut]));
            expect([error.kind, error.mostBytes]).toEqual(['too_long', 200]);
            const flow = identity(within);
            flow.start();
            const step = flow.answer(said(200, HUB));
            expect(step.act === 'send' ? step.request.mostBytes : undefined).toBe(200);
        }
    });
});

describe('the flow', () => {
    test('started again asks for the account again', () => {
        for (const api of HUBS) {
            const flow = identity(api);
            const first = flow.start();
            const step = flow.answer(said(200, HUB));
            expect(step.act).toBe('send');
            expect(flow.start()).toBe(first);
            const again = flow.answer(said(200, HUB));
            assert(again.act === 'send' && step.act === 'send');
            expect(partsOf(again.request)).toEqual(partsOf(step.request));
            const done = flow.answer(said(200, ONE));
            expect(done.act === 'done' ? done.found.email() : undefined).toBe(
                'octocat@example.com',
            );
        }
    });

    test('carries a token bound to its hosts with each request, and nowhere else', () => {
        const token = (): Token =>
            Token.access(
                Secret.named('USER_TOKEN', 't0ken').onlyTo(['api.github.com', 'codeberg.org']),
            );
        const carried = ['Bearer t0ken', 'token t0ken'];
        for (const [at, api] of HUBS.entries()) {
            const held = api.token(token());
            expect(inspect(identity(held), { depth: 9 })).not.toContain('t0ken');
            const [, sent] = asked(held, [said(200, HUB), said(200, ONE)]);
            expect(sent.map((request) => headerIn(request, 'Authorization')?.expose())).toEqual([
                carried[at],
                carried[at],
            ]);
            expect(sent.map((request) => misdirected(request))).toEqual([undefined, undefined]);
            expect(JSON.stringify(sent)).not.toContain('t0ken');
        }
        for (const forge of FORGES) {
            const elsewhere = Api.at(forge, 'https://git.evil.example/api').token(token());
            const flow = identity(elsewhere);
            const requests = [flow.start()];
            if (forge !== 'gitlab') {
                const step = flow.answer(said(200, HUB));
                requests.push(...(step.act === 'send' ? [step.request] : []));
            }
            expect(requests).toHaveLength(forge === 'gitlab' ? 1 : 2);
            expect(
                requests.map((request) => {
                    const held = misdirected(request);
                    return [held?.secretName, held?.host];
                }),
            ).toEqual(requests.map(() => ['USER_TOKEN', 'git.evil.example']));
        }
        expect(headerIn(identity(Api.gitlab()).start(), 'Authorization')).toBeUndefined();
    });
});
