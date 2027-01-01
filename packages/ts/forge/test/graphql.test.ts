import { Stamped, exposedBody } from '@nightworksio/lunarlight-http';
import type { Node } from '@nightworksio/lunarlight-json';
import { describe, expect, test } from 'vitest';

import {
    Api,
    Cursor,
    type Flow,
    ForgeError,
    GRAPHQL_RATE_LIMITED,
    GRAPHQL_RATE_LIMITED_AT,
    type HttpRequest,
    type HttpResponse,
    Limits,
    type Listed,
    MOST_NAME,
    MOST_NUMBER,
    QUEUE_STATES,
    type QueueEntry,
    VISIBILITIES,
    Validators,
} from '../src/index.ts';
import type { OwnedRepository } from '../src/index.ts';
import { connectionIn, data, found, globalNumber, graphedOf } from '../src/graphql.ts';
import type { Graphed } from '../src/listing.ts';
import { members, root, text, textIn } from '../src/read.ts';
import { kindOf, refused } from './thrown.ts';

/** A response of `status`, `headers` and `body`. */
function response(
    status: number,
    body: string,
    headers: readonly (readonly [string, string])[] = [],
): HttpResponse {
    return { status, headers, body };
}

/** What `request` asks: its URL, and its body read as JSON where it sends one. */
function shown(request: HttpRequest): [string, Record<string, Record<string, unknown>>] {
    const body = exposedBody(request);
    const read = typeof body === 'string' ? (JSON.parse(body) as unknown) : {};
    return [request.url.expose(), read as Record<string, Record<string, unknown>>];
}

/**
 * What `flow` finds in `answers`, each as `[status, body]`, and each request it asked, as its
 * method and URL.
 */
function asked<T>(
    flow: Flow<Listed<T> | undefined>,
    answers: readonly (readonly [number, string])[],
): { urls: string[]; found: Listed<T> | undefined } {
    const urls: string[] = [];
    let request = flow.start();
    for (const [status, body] of answers) {
        urls.push(`${request.method} ${request.url.expose()}`);
        const step = flow.answer(response(status, body));
        if (step.act === 'done') {
            return { urls, found: step.found };
        }
        request = step.request;
    }
    throw new Error('the flow asked for more than was answered');
}

/** What `flow` finds in `answers`, which it must find something in. */
function listed<T>(
    flow: Flow<Listed<T> | undefined>,
    answers: readonly (readonly [number, string])[],
): readonly T[] {
    const { found } = asked(flow, answers);
    if (found === undefined) {
        throw new Error('nothing was found');
    }
    expect(found.whole()).toBe(true);
    return found.items();
}

/** The refusal `flow` throws reading `answers`. */
function refusedOver<T>(
    flow: Flow<Listed<T> | undefined>,
    answers: readonly (readonly [number, string])[],
): ForgeError {
    return refused(() => asked(flow, answers));
}

describe('a GraphQL answer', () => {
    const login = (node: Node): string => text(members(node), 'login');
    const sent: readonly [string, string] = ['Date', 'Sun, 08 Nov 2026 22:00:00 GMT'];
    const read = (
        forge: 'github' | 'gitlab',
        headers: readonly (readonly [string, string])[],
        body: string,
    ): ForgeError => refused(() => data(forge, response(200, body, headers), login));
    const primary =
        '{"errors": [{"type": "RATE_LIMITED", "message": "API rate limit already exceeded for user ID 1."}]}';

    test('that lists the rate limit is read as it, with the wait the fields name', () => {
        const limited = read(
            'github',
            [sent, ['x-ratelimit-remaining', '0'], ['x-ratelimit-reset', '1794175500']],
            primary,
        );
        expect([limited.kind, limited.status, limited.retryAfter, limited.answered]).toEqual([
            'rate_limited',
            200,
            300_000_000_000n,
            'API rate limit already exceeded for user ID 1.',
        ]);
        // The type alone tells it, with no field to say when it resets.
        const bare = read('gitlab', [], '{"errors": [{"type": "RATE_LIMITED"}]}');
        expect([bare.kind, bare.retryAfter, bare.answered]).toEqual([
            'rate_limited',
            undefined,
            undefined,
        ]);
        // GitHub's secondary limit says so in its message, in any case.
        const secondary = read(
            'github',
            [['retry-after', '60']],
            '{"errors": [{"message": "You have exceeded a secondary Rate Limit."}]}',
        );
        expect([secondary.kind, secondary.retryAfter]).toEqual(['rate_limited', 60_000_000_000n]);
        const worded = '{"errors": [{"message": "secondary rate limit"}]}';
        expect(read('github', [], worded).kind).toBe('rate_limited');
        expect(read('gitlab', [], worded).kind).toBe('declined');
    });

    test('that says no request is left, or to wait, is the rate limit on any forge', () => {
        const other = '{"errors": [{"message": "Field \'x\' doesn\'t exist"}]}';
        for (const header of [
            ['RateLimit-Remaining', '0'],
            ['X-RateLimit-Remaining', '0'],
            ['Retry-After', '1'],
        ] as const) {
            expect(read('gitlab', [header], other).kind, header[0]).toBe('rate_limited');
        }
        for (const header of [
            ['RateLimit-Remaining', '3'],
            ['Retry-After', 'soon'],
        ] as const) {
            expect(read('github', [header], other).kind, header[1]).toBe('declined');
        }
        // A type or a message that is not a text tells nothing.
        const typed = '{"errors": [{"type": ["RATE_LIMITED"], "message": {"rate limit": 1}}]}';
        expect(read('github', [], typed).kind).toBe('declined');
        // With no error listed, what the fields say is no refusal.
        const fine = response(200, '{"data": {"login": "a"}}', [['x-ratelimit-remaining', '0']]);
        expect(data('github', fine, login)).toBe('a');
        // A refusal by its status is read as any answer's is.
        const status = response(403, primary, [['x-ratelimit-remaining', '0']]);
        expect(kindOf(() => data('github', status, login))).toBe('rate_limited');
        expect([GRAPHQL_RATE_LIMITED, GRAPHQL_RATE_LIMITED_AT]).toEqual([
            'RATE_LIMITED',
            ['errors', 'type'],
        ]);
    });
});

describe('a GraphQL error', () => {
    const login = (node: Node): string => text(members(node), 'login');

    test('that names a kind of its own is not the limit the fields say', () => {
        const read = (body: string): string | undefined =>
            kindOf(() =>
                data('github', response(200, body, [['x-ratelimit-remaining', '0']]), login),
            );
        for (const typed of [
            '{"errors": [{"type": "FORBIDDEN", "message": "Resource not accessible"}]}',
            '{"errors": [{"extensions": {"code": "undefinedField"}, "message": "Field \'x\' doesn\'t exist"}]}',
            '{"errors": [{"message": "x"}, {"type": "NOT_FOUND"}]}',
        ]) {
            expect(read(typed), typed).toBe('declined');
        }
        for (const untyped of [
            '{"errors": [{"message": "x"}]}',
            '{"errors": [{"type": "RATE_LIMITED"}, {"type": "FORBIDDEN"}]}',
            '{"errors": [{"extensions": {"code": "RATE_LIMITED"}}]}',
            '{"errors": [{"type": 1, "extensions": {"code": ["X"]}}]}',
            '{"errors": [{"extensions": "X"}]}',
        ]) {
            expect(read(untyped), untyped).toBe('rate_limited');
        }
    });
});

describe('a GraphQL query of one thing', () => {
    const login = (node: Node): string => text(members(node), 'login');
    const errored = (errors: string): HttpResponse => response(200, `{"errors": ${errors}}`);

    test('finds nothing where the forge says it is not there', () => {
        const gone = response(
            200,
            '{"data": null, "errors": [{"type": "NOT_FOUND", "path": ["viewer"], "message": "Could not resolve to a User."}]}',
            [['x-ratelimit-remaining', '0']],
        );
        expect(found('github', gone, login)).toBeUndefined();
        // A write's errors say why it was refused, whatever their type.
        expect(kindOf(() => data('github', gone, login))).toBe('declined');
        for (const errors of [
            '[{"type": "NOT_FOUND", "path": ["viewer", "login"]}]',
            '[{"type": "NOT_FOUND", "path": [0]}]',
            '[{"type": "NOT_FOUND", "path": "viewer"}]',
            '[{"type": "NOT_FOUND"}]',
            '[{"type": "FORBIDDEN", "path": ["viewer"]}]',
            '[{"type": "NOT_FOUND", "path": ["viewer"]}, {"message": "x"}]',
        ]) {
            expect(
                kindOf(() => found('github', errored(errors), login)),
                errors,
            ).toBe('declined');
        }
        expect(found('github', response(200, '{"data": {"login": "a"}}'), login)).toBe('a');
        // What it answers beside an error that says the thing is not there is not read.
        const beside = response(
            200,
            '{"data": {"login": "a"}, "errors": [{"type": "NOT_FOUND", "path": ["viewer"]}]}',
        );
        expect(found('github', beside, login)).toBeUndefined();
    });
});

describe("a GraphQL connection's page", () => {
    const read = (body: string): Graphed<string> => {
        const connection = connectionIn(root(body), textIn);
        return graphedOf(connection, (node) => {
            if (node === '0') {
                throw new ForgeError('missing');
            }
            return [new Stamped(node, undefined), node];
        });
    };

    test('is read with where the next begins', () => {
        const next = read(
            '{"nodes": ["1", "2"], "pageInfo": {"hasNextPage": true, "endCursor": "Mg"}}',
        );
        expect([next.after, next.weighed.length]).toEqual(['Mg', 2]);
        const last = read('{"nodes": [], "pageInfo": {"hasNextPage": false, "endCursor": "x"}}');
        expect([last.after, last.weighed.length]).toEqual([undefined, 0]);
        expect(
            kindOf(() =>
                read('{"nodes": ["1"], "pageInfo": {"hasNextPage": true, "endCursor": null}}'),
            ),
        ).toBe('malformed');
        expect(kindOf(() => read('{"nodes": ["0"], "pageInfo": {"hasNextPage": false}}'))).toBe(
            'missing',
        );
    });

    test("names a GitLab global id's number where it is of its kind", () => {
        const project = 'gid://gitlab/Project/';
        expect(globalNumber('gid://gitlab/Project/42', project)).toBe(42);
        expect(globalNumber('gid://gitlab/Project/9007199254740991', project)).toBe(MOST_NUMBER);
        for (const id of [
            'gid://gitlab/Project/',
            'gid://gitlab/Project/+1',
            'gid://gitlab/Project/1a',
            'gid://gitlab/Group/1',
            '42',
            'gid://gitlab/Project/9007199254740992',
            'gid://gitlab/Project/99999999999999999999',
        ]) {
            expect(
                kindOf(() => globalNumber(id, project)),
                id,
            ).toBe('malformed');
        }
    });
});

/** A page of GitHub's repositories holding `nodes`, ending at `cursor` where there is a next. */
function hubPage(nodes: readonly unknown[], cursor?: string): string {
    return JSON.stringify({
        data: {
            owner: {
                repositories: {
                    nodes,
                    pageInfo: { hasNextPage: cursor !== undefined, endCursor: cursor ?? null },
                },
            },
        },
    });
}

/** A repository as GitHub's GraphQL API describes one. */
function hubNode(id: number, name: string): Record<string, unknown> {
    return {
        databaseId: id,
        name,
        nameWithOwner: `acme/${name}`,
        description: 'The app',
        url: `https://github.com/acme/${name}`,
        visibility: 'PUBLIC',
        isArchived: false,
        isFork: false,
        defaultBranchRef: { name: 'main' },
        repositoryTopics: { nodes: [{ topic: { name: 'rust' } }, { topic: { name: 'web' } }] },
        createdAt: '2026-01-01T00:00:00Z',
        updatedAt: '2026-01-02T00:00:00Z',
    };
}

/** A project as GitLab's GraphQL API describes one. */
function labNode(id: string, path: string): Record<string, unknown> {
    return {
        id,
        path,
        fullPath: `group/${path}`,
        description: '',
        webUrl: `https://gitlab.com/group/${path}`,
        visibility: 'internal',
        archived: true,
        forkedFrom: { id: 'gid://gitlab/Project/1' },
        repository: { rootRef: 'trunk' },
        topics: ['ops'],
        createdAt: '2026-01-01T00:00:00Z',
        updatedAt: null,
    };
}

/** A time, as a vector writes one. */
function time(at: { toString(): string } | undefined): string | undefined {
    return at?.toString();
}

describe("an owner's repositories", () => {
    test('are each page asked in one query on GitHub and GitLab', () => {
        const organization = Api.github().organization('acme');
        const [url, body] = shown(organization.repositories().start());
        expect(url).toBe('https://api.github.com/graphql');
        // Its listing says nothing of asking a page again, as the Rust crate's does not.
        expect(organization.repositories().start().repeatable).toBe(false);
        expect(body['variables']).toEqual({
            login: 'acme',
            first: 100,
            after: null,
            order: { field: 'NAME', direction: 'ASC' },
        });
        expect(body['query']).toMatch(
            /^query\(\$login: String!, \$first: Int!, \$after: String, \$order: RepositoryOrder!\)/,
        );
        const user = Api.github().user('octo');
        expect(shown(user.repositories().start())[1]['variables']?.['login']).toBe('octo');
        const group = Api.gitlab().organization('group/sub');
        const [labUrl, labBody] = shown(group.repositories().start());
        expect(labUrl).toBe('https://gitlab.com/api/graphql');
        expect(labBody['variables']).toEqual({
            login: 'group/sub',
            first: 100,
            after: null,
            subgroups: false,
            sort: null,
        });
        const deep = shown(group.repositories().withSubgroups().start())[1];
        expect(deep['variables']?.['subgroups']).toBe(true);
        // GitHub's owners hold no other owner, and its query names no subgroups.
        const flat = shown(organization.repositories().withSubgroups().start())[1];
        expect(flat['variables']).not.toHaveProperty('subgroups');
        const forgejo = Api.codeberg().user('ana');
        expect(shown(forgejo.repositories().withSubgroups().start())[0]).toBe(
            'https://codeberg.org/api/v1/users/ana/repos?limit=50',
        );
        // A variable is asked of a query that names it alone, and never of a REST listing.
        const sorted = group.repositories().varied('sort', 'ACTIVITY_DESC');
        expect(shown(sorted.start())[1]['variables']?.['sort']).toBe('ACTIVITY_DESC');
        expect(
            shown(organization.repositories().varied('sort', 'x').start())[1]['variables'],
        ).not.toHaveProperty('sort');
        const rest = forgejo.repositories();
        expect(rest.varied('order', 'x')).toBe(rest);
        const small = Api.github().limits(new Limits().page(7)).user('octo');
        expect(shown(small.repositories().start())[1]['variables']?.['first']).toBe(7);
    });

    test("are read page by page by GitHub's cursor", () => {
        const second = {
            ...hubNode(2, 'tool'),
            description: null,
            visibility: 'INTERNAL',
            isArchived: true,
            isFork: true,
            defaultBranchRef: null,
            repositoryTopics: { nodes: [] },
        };
        const third = { ...hubNode(3, 'secret'), visibility: 'SECRET', description: '' };
        const organization = Api.github().organization('acme');
        const { urls, found } = asked(organization.repositories(), [
            [200, hubPage([hubNode(1, 'app')], 'MQ')],
            [200, hubPage([second, third])],
        ]);
        expect(urls).toHaveLength(2);
        const [app, tool, secret] = found?.items() ?? [];
        expect([app?.id(), app?.name(), app?.path()]).toEqual([1, 'app', 'acme/app']);
        expect([app?.description(), app?.url(), app?.visibility()]).toEqual([
            'The app',
            'https://github.com/acme/app',
            'public',
        ]);
        expect([app?.archived(), app?.fork(), app?.defaultBranch()]).toEqual([
            false,
            false,
            'main',
        ]);
        expect(app?.topics()).toEqual(['rust', 'web']);
        expect([time(app?.created()), time(app?.updated())]).toEqual([
            '2026-01-01T00:00:00Z',
            '2026-01-02T00:00:00Z',
        ]);
        expect([tool?.visibility(), tool?.archived(), tool?.fork()]).toEqual([
            'internal',
            true,
            true,
        ]);
        expect([tool?.description(), tool?.defaultBranch(), tool?.topics()]).toEqual([
            undefined,
            undefined,
            [],
        ]);
        // A visibility no forge names yet is read as the least open.
        expect([secret?.visibility(), secret?.description()]).toEqual(['private', undefined]);
        const flow = organization.repositories();
        flow.start();
        const step = flow.answer(response(200, hubPage([hubNode(1, 'app')], 'MQ')));
        if (step.act !== 'send') {
            throw new Error('the next page is not asked');
        }
        expect(shown(step.request)[1]['variables']?.['after']).toBe('MQ');
    });

    test("are read from GitLab's projects", () => {
        const bare: Record<string, unknown> = labNode('gid://gitlab/Project/8', 'bare');
        for (const field of [
            'description',
            'visibility',
            'archived',
            'forkedFrom',
            'repository',
            'topics',
            'createdAt',
        ]) {
            bare[field] = null;
        }
        const body = JSON.stringify({
            data: {
                owner: {
                    repositories: {
                        nodes: [labNode('gid://gitlab/Project/7', 'app'), bare],
                        pageInfo: { hasNextPage: false, endCursor: null },
                    },
                },
            },
        });
        const group = Api.gitlab().organization('group');
        const [app, empty] = listed<OwnedRepository>(group.repositories(), [[200, body]]);
        expect([app?.id(), app?.name(), app?.path(), app?.url()]).toEqual([
            7,
            'app',
            'group/app',
            'https://gitlab.com/group/app',
        ]);
        expect([app?.visibility(), app?.archived(), app?.fork(), app?.description()]).toEqual([
            'internal',
            true,
            true,
            undefined,
        ]);
        expect([app?.defaultBranch(), app?.topics(), app?.updated()]).toEqual([
            'trunk',
            ['ops'],
            undefined,
        ]);
        expect([empty?.visibility(), empty?.archived(), empty?.fork()]).toEqual([
            'private',
            false,
            false,
        ]);
        expect([empty?.defaultBranch(), empty?.created(), empty?.topics()]).toEqual([
            undefined,
            undefined,
            [],
        ]);
        const rooted = { ...labNode('gid://gitlab/Project/9', 'empty'), repository: {} };
        const page = body.replace(JSON.stringify(bare), JSON.stringify(rooted));
        const [, unrooted] = listed<OwnedRepository>(group.repositories(), [[200, page]]);
        expect(unrooted?.defaultBranch()).toBeUndefined();
    });

    test('are listed through REST on Forgejo', () => {
        const body = JSON.stringify([
            {
                id: 5,
                name: 'app',
                full_name: 'ana/app',
                description: '',
                html_url: 'https://codeberg.org/ana/app',
                private: false,
                internal: false,
                archived: false,
                fork: true,
                default_branch: 'main',
                topics: ['x'],
                created_at: '2026-01-01T00:00:00Z',
                updated_at: '2026-01-02T00:00:00Z',
            },
            {
                id: 6,
                name: 'inner',
                full_name: 'ana/inner',
                html_url: 'https://codeberg.org/ana/inner',
                private: false,
                internal: true,
                default_branch: '',
                topics: null,
            },
            {
                id: 7,
                name: 'own',
                full_name: 'ana/own',
                html_url: 'https://codeberg.org/ana/own',
                archived: true,
            },
        ]);
        const owner = Api.codeberg().organization('ana');
        const { urls, found } = asked(owner.repositories(), [
            [200, body],
            [200, '[]'],
        ]);
        expect(urls).toEqual([
            'GET https://codeberg.org/api/v1/orgs/ana/repos?limit=50',
            'GET https://codeberg.org/api/v1/orgs/ana/repos?limit=50&page=2',
        ]);
        const [app, inner, own] = found?.items() ?? [];
        expect([app?.id(), app?.path(), app?.description(), app?.visibility()]).toEqual([
            5,
            'ana/app',
            undefined,
            'public',
        ]);
        expect([app?.fork(), app?.archived(), app?.topics()]).toEqual([true, false, ['x']]);
        expect([inner?.visibility(), inner?.defaultBranch(), inner?.topics()]).toEqual([
            'internal',
            undefined,
            [],
        ]);
        expect([own?.visibility(), own?.archived()]).toEqual(['private', true]);
    });

    test('of an owner not there are none, and a page not as described is refused', () => {
        const github = Api.github().organization('acme');
        for (const body of [
            '{"data": {"owner": null}}',
            '{"data": {"owner": {"repositories": null}}}',
            '{"data": null}',
        ]) {
            expect(asked(github.repositories(), [[200, body]]).found, body).toBeUndefined();
        }
        const refusedNode = (
            owner: ReturnType<Api['organization']>,
            node: Record<string, unknown>,
        ): string => {
            const body = JSON.stringify({
                data: {
                    owner: { repositories: { nodes: [node], pageInfo: { hasNextPage: false } } },
                },
            });
            return refusedOver(owner.repositories(), [[200, body]]).kind;
        };
        for (const [field, value] of [
            ['databaseId', null],
            ['databaseId', 9_007_199_254_740_992],
            ['url', null],
            ['isFork', null],
            ['createdAt', 'then'],
        ] as const) {
            expect(refusedNode(github, { ...hubNode(1, 'app'), [field]: value }), field).toBe(
                'malformed',
            );
        }
        const gitlab = Api.gitlab().organization('group');
        for (const [field, value] of [
            ['id', 'gid://gitlab/Group/1'],
            ['webUrl', null],
            ['updatedAt', 'then'],
        ] as const) {
            const node = { ...labNode('gid://gitlab/Project/1', 'app'), [field]: value };
            expect(refusedNode(gitlab, node), field).toBe('malformed');
        }
        const uncursored = hubPage([]).replace('"hasNextPage":false', '"hasNextPage":true');
        expect(refusedOver(github.repositories(), [[200, uncursored]]).kind).toBe('malformed');
        const forgejo = Api.codeberg().user('ana');
        expect(refusedOver(forgejo.repositories(), [[200, '[{"id": 1}]']]).kind).toBe('malformed');
        const limited =
            '{"errors": [{"type": "RATE_LIMITED", "message": "API rate limit exceeded"}]}';
        expect(refusedOver(github.repositories(), [[200, limited]]).kind).toBe('rate_limited');
    });

    test('are no listing a poll reads back', () => {
        const cursor = new Cursor(new Validators(undefined, undefined), undefined, []);
        const github = Api.github().organization('acme');
        expect(kindOf(() => github.repositories().readBack(cursor, 1))).toBe('unsupported');
        const forgejo = Api.codeberg().user('ana');
        expect(kindOf(() => forgejo.repositories().readBack(cursor, 1))).toBe('unsupported');
        expect(VISIBILITIES).toEqual(['public', 'internal', 'private']);
    });
});

/** A page of GitHub's merge queue holding `nodes`, ending at `cursor` where there is a next. */
function queuePage(nodes: readonly unknown[], cursor?: string): string {
    const entries = {
        nodes,
        pageInfo: { hasNextPage: cursor !== undefined, endCursor: cursor ?? null },
    };
    return JSON.stringify({ data: { repository: { mergeQueue: { entries } } } });
}

/** An entry of GitHub's merge queue, of the pull request `number`. */
function entry(position: number, number: number, state: string): Record<string, unknown> {
    return {
        position,
        state,
        enqueuedAt: '2026-03-01T10:00:00Z',
        estimatedTimeToMerge: 600,
        enqueuer: { login: 'ana', type: 'User' },
        headCommit: { oid: '0123456789abcdef0123456789abcdef01234567' },
        pullRequest: { number, url: `https://github.com/a/b/pull/${String(number)}` },
    };
}

describe("a branch's merge queue", () => {
    test("is asked of GitHub's GraphQL API", () => {
        const repository = Api.github().repository('a/b');
        const [url, body] = shown(repository.queue('release/1').start());
        expect(url).toBe('https://api.github.com/graphql');
        expect(body['variables']).toEqual({
            owner: 'a',
            name: 'b',
            branch: 'release/1',
            first: 100,
            after: null,
        });
        expect(body['query']).toMatch(/mergeQueue\(branch: \$branch\)/);
        const small = Api.github().limits(new Limits().page(5)).repository('a/b');
        expect(shown(small.queue('main').start())[1]['variables']?.['first']).toBe(5);
    });

    test("is read page by page by GitHub's cursor", () => {
        const bot = {
            ...entry(2, 8, 'MERGEABLE'),
            enqueuer: { login: 'merger[bot]', type: 'Bot' },
            estimatedTimeToMerge: null,
            headCommit: null,
        };
        const unseen = { ...entry(3, 9, 'LOCKED'), pullRequest: null };
        const repository = Api.github().repository('a/b');
        const { urls, found } = asked(repository.queue('main'), [
            [200, queuePage([entry(1, 7, 'AWAITING_CHECKS')], 'MQ')],
            [200, queuePage([bot, unseen])],
        ]);
        expect(urls).toHaveLength(2);
        expect(found?.whole()).toBe(true);
        // The entry of no pull request the token may see is passed over.
        const items: readonly QueueEntry[] = found?.items() ?? [];
        expect(items).toHaveLength(2);
        const [checking, mergeable] = items;
        expect([checking?.number(), checking?.state(), checking?.said()]).toEqual([
            7,
            'checking',
            'AWAITING_CHECKS',
        ]);
        expect([checking?.position(), time(checking?.queued()), checking?.estimate()]).toEqual([
            1,
            '2026-03-01T10:00:00Z',
            600,
        ]);
        expect([checking?.by()?.login(), checking?.by()?.bot()]).toEqual(['ana', false]);
        expect([checking?.head(), checking?.url()]).toEqual([
            '0123456789abcdef0123456789abcdef01234567',
            'https://github.com/a/b/pull/7',
        ]);
        expect([mergeable?.state(), mergeable?.by()?.bot()]).toEqual(['mergeable', true]);
        expect([mergeable?.estimate(), mergeable?.head()]).toEqual([undefined, undefined]);
    });

    test('of a branch with none is none, and an entry not as described is refused', () => {
        const repository = Api.github().repository('a/b');
        for (const body of [
            '{"data": {"repository": null}}',
            '{"data": {"repository": {"mergeQueue": null}}}',
            '{"data": {"repository": {"mergeQueue": {"entries": null}}}}',
        ]) {
            expect(asked(repository.queue('main'), [[200, body]]).found, body).toBeUndefined();
        }
        for (const [field, value] of [
            ['enqueuedAt', 'then'],
            ['position', null],
            ['estimatedTimeToMerge', -1],
            ['state', 1],
        ] as const) {
            const page = queuePage([{ ...entry(1, 7, 'QUEUED'), [field]: value }]);
            expect(refusedOver(repository.queue('main'), [[200, page]]).kind, field).toBe(
                'malformed',
            );
        }
        // A time not written as one is refused where the pull request is not seen as well.
        const unseen = { ...entry(1, 7, 'QUEUED'), pullRequest: null, enqueuedAt: 'then' };
        expect(refusedOver(repository.queue('main'), [[200, queuePage([unseen])]]).kind).toBe(
            'malformed',
        );
        const limited =
            '{"errors": [{"type": "RATE_LIMITED", "message": "API rate limit exceeded"}]}';
        expect(refusedOver(repository.queue('main'), [[200, limited]]).kind).toBe('rate_limited');
    });

    test("is GitLab's merge train, and Forgejo has none", () => {
        const project = Api.gitlab().repository('g/p');
        const body = JSON.stringify([
            {
                id: 110,
                merge_request: { iid: 59, web_url: 'https://gitlab.com/g/p/-/merge_requests/59' },
                user: { username: 'root' },
                status: 'fresh',
                created_at: '2026-02-06T08:39:14.883Z',
                target_branch: 'release/1',
                duration: 70,
            },
            {
                id: 111,
                merge_request: { iid: 60 },
                user: null,
                status: 'idle',
                created_at: '2026-02-06T08:40:00Z',
            },
            {
                id: 112,
                merge_request: { iid: 61 },
                status: 'merging',
                created_at: '2026-02-06T08:41:00Z',
            },
        ]);
        const { urls, found } = asked(project.queue('release/1'), [[200, body]]);
        expect(urls).toEqual([
            'GET https://gitlab.com/api/v4/projects/g%2Fp/merge_trains/release%2F1?scope=active&sort=asc&per_page=100',
        ]);
        const [fresh, idle, merging] = found?.items() ?? [];
        expect([fresh?.number(), fresh?.state(), fresh?.said(), fresh?.position()]).toEqual([
            59,
            'checking',
            'fresh',
            undefined,
        ]);
        expect([time(fresh?.queued()), fresh?.by()?.login(), fresh?.url()]).toEqual([
            '2026-02-06T08:39:14.883Z',
            'root',
            'https://gitlab.com/g/p/-/merge_requests/59',
        ]);
        expect([fresh?.estimate(), fresh?.head()]).toEqual([undefined, undefined]);
        expect([idle?.state(), idle?.by(), idle?.url()]).toEqual(['queued', undefined, undefined]);
        expect(merging?.state()).toBe('merging');
        expect(asked(project.queue('main'), [[404, '{}']]).found).toBeUndefined();
        const unread = '[{"merge_request": {"iid": 1}, "status": "idle", "created_at": "then"}]';
        expect(refusedOver(project.queue('main'), [[200, unread]]).kind).toBe('malformed');
        const unnumbered = '[{"status": "idle", "created_at": "2026-02-06T08:41:00Z"}]';
        expect(refusedOver(project.queue('main'), [[200, unnumbered]]).kind).toBe('malformed');
        expect(shown(Api.gitlab().project(7).queue('main').start())[0]).toBe(
            'https://gitlab.com/api/v4/projects/7/merge_trains/main?scope=active&sort=asc&per_page=100',
        );
        const forgejo = Api.codeberg().repository('a/b');
        expect(kindOf(() => forgejo.queue('main'))).toBe('unsupported');
        expect(kindOf(() => forgejo.queue(''))).toBe('unsupported');
        for (const branch of ['', '..', 'b'.repeat(MOST_NAME + 1)]) {
            expect(
                kindOf(() => project.queue(branch)),
                branch,
            ).toBe('bad_name');
        }
    });

    test("reads each forge's word into one state", () => {
        const hub = (said: string): string | undefined => {
            const page = queuePage([entry(1, 7, said)]);
            return listed<QueueEntry>(Api.github().repository('a/b').queue('main'), [
                [200, page],
            ])[0]?.state();
        };
        const lab = (said: string): string | undefined => {
            const page = JSON.stringify([
                { merge_request: { iid: 1 }, status: said, created_at: '2026-02-06T08:41:00Z' },
            ]);
            return listed<QueueEntry>(Api.gitlab().repository('g/p').queue('main'), [
                [200, page],
            ])[0]?.state();
        };
        for (const [said, state] of [
            ['QUEUED', 'queued'],
            ['AWAITING_CHECKS', 'checking'],
            ['MERGEABLE', 'mergeable'],
            ['UNMERGEABLE', 'unmergeable'],
            ['LOCKED', 'merging'],
            ['PAUSED', 'other'],
            ['queued', 'other'],
            ['constructor', 'other'],
        ]) {
            expect(hub(said ?? ''), said).toBe(state);
        }
        for (const [said, state] of [
            ['idle', 'queued'],
            ['stale', 'queued'],
            ['fresh', 'checking'],
            ['merging', 'merging'],
            ['merged', 'merged'],
            ['skip_merged', 'merged'],
            ['QUEUED', 'other'],
        ]) {
            expect(lab(said ?? ''), said).toBe(state);
        }
        expect(QUEUE_STATES).toEqual([
            'queued',
            'checking',
            'mergeable',
            'unmergeable',
            'merging',
            'merged',
            'other',
        ]);
    });
});
