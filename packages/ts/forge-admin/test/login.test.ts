// Whose account a token is by its login, read as the Rust crate reads it: these hold each rule here,
// where the shared vectors hold the two to one answer.
import { describe, expect, test } from 'vitest';

import { Api, type HttpRequest, type HttpResponse, Token } from '../../forge/src/index.ts';
import { kindOf } from '../../forge/test/thrown.ts';
import { headerIn } from '../../http/src/index.ts';
import { Secret } from '../../secret/src/index.ts';
import { driven } from '../../tools/flows.ts';
import {
    type Login,
    MOST_DISPLAY_NAME,
    MOST_LOGIN,
    account,
    accountById,
    login,
} from '../src/index.ts';
import { urls } from './answer.ts';

/** An account, as GitHub and Forgejo answer the token's own. */
const HUB =
    '{"id": 583231, "login": "octocat", "name": "The Octocat", "full_name": "Mona Lisa",' +
    ' "email": "public@example.com"}';

/** An account, as GitLab answers the token's own, its address confirmed. */
const LAB =
    '{"id": 7, "username": "ana", "name": "Ana Vidal", "email": "ana@example.com",' +
    ' "confirmed_at": "2024-01-02T03:04:05Z"}';

/** A job, as GitLab answers a job token's own. */
const JOB =
    '{"id": 8, "status": "running", "user": {"id": 7, "username": "ana", "name": "Ana Vidal"}}';

/** The API of GitLab, asked with a job's token. */
function job(): Api {
    return Api.gitlab().token(Token.job(Secret.of('not-a-real-token')));
}

/** What `api` finds in the one answer `body` of `status`, and the request it asked; what it refuses it with is thrown. */
function asked(api: Api, status: number, body: string): [Login, HttpRequest[]] {
    const answer: HttpResponse = { status, headers: [], body };
    const { sent, came } = driven(login(api), [answer].values());
    if (came !== undefined && 'found' in came) {
        return [came.found, sent];
    }
    throw came?.failed instanceof Error ? came.failed : new Error('the flow asks for more');
}

/** A login, as the Rust tests compare one. */
function read(found: Login): [number, string, string | undefined] {
    return [found.id(), found.login(), found.name()];
}

describe("a token's login", () => {
    test('is read in one request with no addresses', () => {
        for (const [api, name] of [
            [Api.github(), 'The Octocat'],
            [Api.codeberg(), 'Mona Lisa'],
        ] as const) {
            const [found, sent] = asked(api, 200, HUB);
            expect(urls(sent)).toEqual([`GET ${api.base()}/user`]);
            expect(read(found)).toEqual([583_231, 'octocat', name]);
        }
        const [found, sent] = asked(Api.gitlab(), 200, LAB);
        expect(urls(sent)).toEqual(['GET https://gitlab.com/api/v4/user']);
        expect(read(found)).toEqual([7, 'ana', 'Ana Vidal']);
    });

    test("of a GitLab job's token is asked for its job", () => {
        const [found, sent] = asked(job(), 200, JOB);
        expect(urls(sent)).toEqual(['GET https://gitlab.com/api/v4/job']);
        expect(read(found)).toEqual([7, 'ana', 'Ana Vidal']);
        expect(headerIn(login(job()).start(), 'JOB-TOKEN')).toBeDefined();
        const hub = Api.github().token(Token.job(Secret.of('not-a-real-token')));
        expect(urls(asked(hub, 200, HUB)[1])).toEqual(['GET https://api.github.com/user']);
    });

    test('is refused where it is none', () => {
        const long = 'a'.repeat(MOST_LOGIN + 1);
        const named = 'a'.repeat(MOST_DISPLAY_NAME + 1);
        for (const [api, status, body, refused] of [
            [Api.codeberg(), 403, '{}', 'forbidden'],
            [job(), 403, '{}', 'forbidden'],
            [Api.github(), 200, `{"id": 1, "login": "${long}"}`, 'too_long'],
            [Api.github(), 200, `{"id": 1, "login": "a", "name": "${named}"}`, 'too_long'],
            [Api.github(), 200, '{"id": -1, "login": "a"}', 'malformed'],
            [job(), 200, '{"id": 8}', 'malformed'],
            [job(), 200, `{"user": {"id": 1, "username": "${long}"}}`, 'too_long'],
            [job(), 200, `{"user": {"id": 1, "username": "a", "name": "${named}"}}`, 'too_long'],
        ] as const) {
            expect(
                kindOf(() => asked(api, status, body)),
                body.slice(0, 40),
            ).toBe(refused);
        }
        expect(read(asked(job(), 200, '{"user": {"id": 1, "username": "a"}}')[0])).toEqual([
            1,
            'a',
            undefined,
        ]);
    });

    test("of an installation is asked of GitHub's GraphQL API once", async () => {
        const over = (...answers: (readonly [number, string])[]): [string[], Promise<Login>] => {
            const sent: string[] = [];
            const found = login(Api.github()).run((request) => {
                const [status, body] = answers[sent.length] ?? [500, ''];
                sent.push(`${request.method} ${request.url.expose()}`);
                return { status, headers: [], body };
            });
            return [sent, found];
        };
        const first = [403, '{"message":"Resource not accessible by integration"}'] as const;
        const [sent, found] = over(first, [
            200,
            '{"data":{"viewer":{"login":"github-actions[bot]","databaseId":41898282}}}',
        ]);
        expect(read(await found)).toEqual([41_898_282, 'github-actions[bot]', undefined]);
        expect(sent).toEqual([
            'GET https://api.github.com/user',
            'POST https://api.github.com/graphql',
        ]);
        for (const second of [
            [200, '{"data":null,"errors":[{"type":"FORBIDDEN","message":"no"}]}'],
            [403, '{}'],
            [200, '{"data":null}'],
        ] as const) {
            await expect(over(first, second)[1]).rejects.toMatchObject({
                kind: 'forbidden',
                answered: 'Resource not accessible by integration',
            });
        }
        const long = 'a'.repeat(MOST_LOGIN + 1);
        for (const [second, kind] of [
            [[200, '{"data":null,"errors":[{"type":"RATE_LIMITED"}]}'], 'rate_limited'],
            [[500, '{}'], 'answered'],
            [[200, `{"data":{"viewer":{"login":"${long}","databaseId":1}}}`], 'too_long'],
            [[200, '{"data":{"viewer":{"login":"a","databaseId":null}}}'], 'malformed'],
        ] as const) {
            await expect(over(first, second)[1]).rejects.toMatchObject({ kind });
        }
        const [once, limited] = over([403, '{"message":"exceeded a secondary rate limit"}']);
        await expect(limited).rejects.toMatchObject({ kind: 'rate_limited' });
        expect(once).toHaveLength(1);
    });

    test('is found by any HTTP client, as every flow is run', async () => {
        const answers: HttpResponse[] = [{ status: 200, headers: [], body: HUB }];
        const found = await login(Api.github()).run(() =>
            Promise.resolve(answers.shift() ?? { status: 500, headers: [], body: '' }),
        );
        expect(read(found)).toEqual([583_231, 'octocat', 'The Octocat']);
        expect(answers).toEqual([]);
    });
});

describe('an account asked for', () => {
    const answered = (status: number, body: string) => () =>
        Promise.resolve({ status, headers: [], body });

    test('is the one asked for among those a search lists, and never another', async () => {
        const others = '[{"id": 1, "username": "root"}, {"id": 7, "username": "ANA"}]';
        const gitlab = Api.gitlab();
        expect((await account(gitlab, 'ana').run(answered(200, others)))?.id()).toBe(7);
        expect(await account(gitlab, 'eve').run(answered(200, others))).toBeUndefined();
        const all = '{"data": [{"id": 1, "login": "root"}, {"id": 7, "login": "ana"}]}';
        const forgejo = Api.codeberg();
        expect((await accountById(forgejo, 7).run(answered(200, all)))?.login()).toBe('ana');
        expect(await accountById(forgejo, 2).run(answered(200, all))).toBeUndefined();
    });

    test('is nothing where there is none, and refused as the forge refuses it', async () => {
        for (const api of [Api.github(), Api.gitlab(), Api.codeberg()]) {
            expect(await account(api, 'ana').run(answered(404, '{}'))).toBeUndefined();
            expect(await accountById(api, 7).run(answered(404, '{}'))).toBeUndefined();
            await expect(account(api, 'ana').run(answered(403, '{}'))).rejects.toMatchObject({
                kind: 'forbidden',
            });
            for (const bad of ['', '..', 'a/b', 'a b']) {
                expect(kindOf(() => account(api, bad))).toBe('bad_name');
            }
            expect(kindOf(() => accountById(api, -1))).toBe('bad_name');
        }
    });
});
