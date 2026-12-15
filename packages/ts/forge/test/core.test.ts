import { describe, expect, test } from 'vitest';

import * as family from '@nightworksio/lunarlight-forge/family';
import { Stamped, exposedBody } from '@nightworksio/lunarlight-http';
import { JsonObject } from '@nightworksio/lunarlight-json';

import { driven } from '../../tools/flows.ts';
import { connectionIn, graphedOf } from '../src/graphql.ts';
import {
    Api,
    type Batch,
    Cursor,
    Dating,
    type ForgeError,
    type Get,
    type HttpRequest,
    type HttpResponse,
    GRAPHQL_MOST_FIRST,
    type Answered,
    Limits,
    type Relisted,
    type Release,
    Validators,
    type Watched,
    graphqlFirst,
    GRAPHQL_MOST_NODES,
} from '../src/index.ts';
import { root, textIn } from '../src/read.ts';
import { kindOf, refused } from './thrown.ts';

/** A page of releases tagged `tags`, answered with the ETag `etag`. */
function released(etag: string, ...tags: string[]): HttpResponse {
    const body = tags.map((tag) => ({ tag_name: tag, html_url: `https://example/${tag}` }));
    return { status: 200, headers: [['ETag', etag]], body: JSON.stringify(body) };
}

const UNCHANGED: HttpResponse = { status: 304, headers: [], body: '' };

/**
 * What the relisting of `limits`' releases by `known` finds over `answers`: `unchanged`, or the
 * tags it lists, whether they are whole, and the ETag of each page.
 */
function relisted(
    limits: Limits,
    known: readonly string[],
    answers: readonly HttpResponse[],
): unknown {
    const releases = Api.github().limits(limits).repository('a/b').releases();
    const validators = known.map((etag) => new Validators(etag));
    const ran = driven(releases.relisted(validators), answers[Symbol.iterator]());
    if (ran.came === undefined || 'failed' in ran.came) {
        if (ran.came === undefined) {
            throw new Error('it asked for more than was answered');
        }
        throw ran.came.failed as Error;
    }
    const found: Relisted<Release> | undefined = ran.came.found;
    if (found === undefined || found === 'unchanged') {
        return found;
    }
    const tags = found.listed.items().map((one) => one.tag());
    return [tags, found.listed.whole(), found.validators.map((one) => one.etag)];
}

describe('a listing asked again by its validators', () => {
    test('its limits stop it, and the pages they read unchanged are unchanged', () => {
        const two = new Limits().page(2);
        expect(relisted(two.pages(1), ['"1"'], [released('"2"', 'v2', 'v1')])).toEqual([
            ['v2', 'v1'],
            false,
            ['"2"'],
        ]);
        expect(relisted(two.pages(1), ['"1"'], [UNCHANGED])).toBe('unchanged');
        expect(relisted(two.items(1), [], [released('"2"', 'v2', 'v1')])).toEqual([
            ['v2'],
            false,
            ['"2"'],
        ]);
    });

    test('a page asked whatever it holds that did not change is refused', () => {
        const two = new Limits().page(2);
        expect(kindOf(() => relisted(two, ['"1"'], [released('"2"', 'v2', 'v1'), UNCHANGED]))).toBe(
            'answered',
        );
    });

    test('a GraphQL listing is not relisted, and starting again starts afresh', () => {
        const owned = Api.github().organization('acme').repositories();
        expect(kindOf(() => owned.relisted([]))).toBe('unsupported');
        const relisting = Api.github()
            .repository('a/b')
            .releases()
            .relisted([new Validators('"1"')]);
        relisting.start();
        expect(relisting.start().url.expose()).toBe(
            'https://api.github.com/repos/a/b/releases?per_page=100',
        );
    });

    test('a tree GitHub cut short is not whole', () => {
        const tree = Api.github().repository('a/b').tree('main');
        const ran = driven(
            tree.relisted([]),
            [
                {
                    status: 200,
                    headers: [],
                    body: JSON.stringify({ sha: 's', truncated: true, tree: [] }),
                } satisfies HttpResponse,
            ][Symbol.iterator](),
        );
        const came = ran.came as { readonly found: Relisted<unknown> };
        expect(came.found !== 'unchanged' && came.found.listed.whole()).toBe(false);
    });
});

describe('how many a listing holds', () => {
    /** How many GitLab says the releases it lists hold, by the `X-Total` it answers with. */
    function counted(total: string): number | undefined {
        const releases = Api.gitlab().repository('a/b').releases();
        releases.start();
        const step = releases.answer({ status: 200, headers: [['X-Total', total]], body: '[]' });
        if (step.act !== 'done' || step.found === undefined) {
            throw new Error('an empty page ends the listing');
        }
        return step.found.total();
    }

    test("is GitLab's X-Total, where it is a number written in digits alone", () => {
        expect(counted('42')).toBe(42);
        expect(counted('9007199254740991')).toBe(Number.MAX_SAFE_INTEGER);
        for (const unread of ['', '+1', '1e3', '4 4', '9007199254740992']) {
            expect(counted(unread)).toBeUndefined();
        }
    });

    test("is a GraphQL connection's totalCount, where its query asks for it", () => {
        const total = (body: string): number | undefined =>
            graphedOf(connectionIn(root(body), textIn), (node) => [
                new Stamped(node, undefined),
                node,
            ]).total;
        const page = '"nodes": [], "pageInfo": {"hasNextPage": false}';
        expect(total(`{${page}}`)).toBeUndefined();
        expect(total(`{${page}, "totalCount": null}`)).toBeUndefined();
        expect(total(`{${page}, "totalCount": 7}`)).toBe(7);
    });
});

test('an act on what is not there keeps what the forge said', () => {
    const said = (body: string): readonly [unknown, unknown, unknown] => {
        const rerun = Api.github().repository('a/b').rerunJob(5);
        rerun.start();
        try {
            rerun.answer({ status: 404, headers: [], body });
        } catch (error) {
            const refused = error as ForgeError;
            return [refused.kind, refused.status, refused.said];
        }
        throw new Error('a 404 is refused');
    };
    expect(said('{"message":"Not Found"}')).toEqual(['missing', 404, 'Not Found']);
    expect(said('{}')).toEqual(['missing', 404, undefined]);
    expect(said('not json')).toEqual(['missing', 404, undefined]);
});

describe("the family packages' entry", () => {
    test('asks below a repository or an owner as the core does', () => {
        const api = Api.github().limits(new Limits().page(30));
        const repository = api.repository('a/b');
        const owner = api.organization('acme');
        const shown = (asked: HttpRequest): readonly [string, string, unknown] => [
            asked.method,
            asked.url.expose(),
            asked.body,
        ];
        const at = 'https://api.github.com/repos/a/b';
        expect(shown(family.get(repository, '/x'))).toEqual(['GET', `${at}/x`, undefined]);
        expect(shown(family.send(repository, '/x', { b: 1, a: [true] }))).toEqual([
            'POST',
            `${at}/x`,
            '{"a":[true],"b":1}',
        ]);
        expect(shown(family.put(owner, '/y', {}))).toEqual([
            'PUT',
            'https://api.github.com/orgs/acme/y',
            '{}',
        ]);
        expect(shown(family.patch(repository, '/x', { a: null }))).toEqual([
            'PATCH',
            `${at}/x`,
            '{"a":null}',
        ]);
        expect(shown(family.remove(repository, '/x'))).toEqual(['DELETE', `${at}/x`, undefined]);
        const act = family.act(repository, '/z');
        expect(shown(act.start())).toEqual(['POST', `${at}/z`, undefined]);
        expect(act.answer({ status: 204, headers: [], body: '' })).toEqual({
            act: 'done',
            found: undefined,
        });
        expect(family.pageSize(api)).toBe(30);
        expect(family.pageSize(Api.codeberg())).toBe(50);
    });
});

test('an answer too long names the limit that held', () => {
    const tooLong = (mostBytes?: number): ForgeError => {
        const issue = Api.github().repository('a/b').issue(7);
        issue.start();
        try {
            issue.answer({
                status: 200,
                headers: [],
                body: null,
                ...(mostBytes === undefined ? {} : { mostBytes }),
            });
        } catch (error) {
            return error as ForgeError;
        }
        throw new Error('an answer with no body is refused');
    };
    const named = tooLong(4096);
    expect([named.kind, named.mostBytes]).toEqual(['too_long', 4096]);
    expect(named.message).toBe("the forge's answer is longer than is read, which is 4096 bytes");
    expect(tooLong(1).message).toMatch(/, which is 1 byte$/u);
    expect([tooLong().mostBytes, tooLong().message]).toEqual([
        undefined,
        "the forge's answer is longer than is read",
    ]);
});

describe("a caller's GraphQL query", () => {
    /** What GitHub's API answers the query `body`, with `headers`. */
    const asked = (body: string, headers: [string, string][] = []): Answered => {
        const query = Api.github().graphql('{ viewer { login } }', {});
        query.start();
        const step = query.answer({ status: 200, headers, body });
        if (step.act !== 'done') {
            throw new Error('a query is answered in one answer');
        }
        return step.found;
    };

    test('is a repeatable POST, and a mutation is not', () => {
        const api = Api.github();
        const query = api.graphql('query($n: Int) { a }', { n: 1 }).start();
        expect([query.url.expose(), query.repeatable, query.body]).toEqual([
            'https://api.github.com/graphql',
            true,
            '{"query":"query($n: Int) { a }","variables":{"n":1}}',
        ]);
        expect(api.graphqlMutation('mutation { a }', {}).start().repeatable).toBeUndefined();
    });

    test('keeps its data beside the errors it came with', () => {
        const answered = asked(
            JSON.stringify({
                data: { a: 1, b: null, c: [1.5, 'x'] },
                errors: [
                    { message: 'no b', type: 'FORBIDDEN', path: ['b', 0, 'c'] },
                    { message: { y: 1, x: [2] }, extensions: { code: 'E' } },
                    { message: '  ', path: null },
                    { message: null },
                ],
            }),
        );
        const shown = answered.errors().map((one) => [one.message(), one.kind(), one.path()]);
        expect(shown).toEqual([
            ['no b', 'FORBIDDEN', ['b', 0, 'c']],
            ['{"x":[2],"y":1}', 'E', []],
            [undefined, undefined, []],
            [undefined, undefined, []],
        ]);
        const data = answered.data();
        expect(data instanceof JsonObject ? data.members().map(([name]) => name) : data).toEqual([
            'a',
            'b',
            'c',
        ]);
        expect(answered.rateLimit()).toBeUndefined();
        expect(asked('{"data": [1]}').rateLimit()).toBeUndefined();
        expect(asked('{"data": {"rateLimit": null}}').rateLimit()).toBeUndefined();
    });

    test('is refused by its errors where it answers no data', () => {
        const declined = refused(() =>
            asked('{"data": null, "errors": [{"message": "a"}, {"message": "b"}]}'),
        );
        expect([declined.kind, declined.said]).toEqual(['declined', 'a; b']);
        expect(
            kindOf(() => asked('{"errors": [{"message": "slow"}]}', [['Retry-After', '30']])),
        ).toBe('rate_limited');
        const typed = refused(() =>
            asked('{"data": {"a": 1}, "errors": [{"type": "RATE_LIMITED", "message": "out"}]}'),
        );
        expect([typed.kind, typed.said]).toEqual(['rate_limited', 'out']);
    });

    test('is malformed where the answer is no GraphQL answer', () => {
        for (const body of [
            '{}',
            '{"data": null}',
            '{"data": {"a": 1, "a": 2}}',
            '{"data": {"a": [1e400]}}',
            '{"data": {}, "errors": [1]}',
            '{"data": {}, "errors": null}',
            '{"data": {}, "errors": [{"path": "a"}]}',
            '{"data": {}, "errors": [{"path": [-1]}]}',
            '{"data": {}, "errors": [{"path": [true]}]}',
            '{"data": {}, "errors": [{"path": [9007199254740992]}]}',
            '[]',
            'not json',
        ]) {
            expect(kindOf(() => asked(body))).toBe('malformed');
        }
    });

    test('reads the rate limit where it asked it', () => {
        const limit = asked(
            '{"data": {"rateLimit": {"limit": 5000, "remaining": 4990, "used": 10, "resetAt": "2026-12-15T10:00:00Z", "cost": 1}}}',
        ).rateLimit();
        expect([limit?.limit(), limit?.remaining(), limit?.used(), limit?.cost()]).toEqual([
            5000, 4990, 10, 1,
        ]);
        expect(limit?.reset().toString()).toBe('2026-12-15T10:00:00Z');
        const bare = asked(
            '{"data": {"rateLimit": {"limit": 1, "remaining": 0, "resetAt": "2026-12-15T10:00:00Z"}}}',
        ).rateLimit();
        expect([bare?.used(), bare?.cost()]).toEqual([undefined, undefined]);
        for (const node of [
            '1',
            '{"limit": 1, "remaining": 0}',
            '{"limit": 1, "remaining": 0, "resetAt": "soon"}',
        ]) {
            expect(kindOf(() => asked(`{"data": {"rateLimit": ${node}}}`))).toBe('malformed');
        }
        expect([0, 1, 50, 100, 101].map(graphqlFirst)).toEqual([1, 1, 50, 100, GRAPHQL_MOST_FIRST]);
        expect(() => graphqlFirst(-1)).toThrow(RangeError);
        expect(() => graphqlFirst(1.5)).toThrow(RangeError);
    });

    test("is asked at an endpoint of the API's origin alone", async () => {
        const api = Api.at('github', 'https://ghes.example/api/v3').graphqlAt(
            'https://ghes.example/graphql-proxy?x=1',
        );
        const query = api.identified('me').graphql('{ a }', {});
        expect(query.start().url.expose()).toBe('https://ghes.example/graphql-proxy?x=1');
        const answered = await query.run(() =>
            Promise.resolve({ status: 200, headers: [], body: '{"data": {"a": 1}}' }),
        );
        expect(answered.errors()).toEqual([]);
        const elsewhere = refused(() => Api.github().graphqlAt('https://evil.example/graphql'));
        expect([elsewhere.kind, elsewhere.origin]).toEqual(['bad_url', 'https://evil.example']);
        expect(kindOf(() => Api.github().graphqlAt('not a url'))).toBe('bad_url');
        expect(kindOf(() => Api.github().graphqlAt('http://api.github.com/graphql'))).toBe(
            'bad_url',
        );
    });
});

describe("a caller's GraphQL connection", () => {
    /** The page of `nodes` of the connection at `repository.issues`, a next one after `after`. */
    const issues = (nodes: string, after?: string): HttpResponse => {
        const info =
            after === undefined
                ? '{"hasNextPage": false, "endCursor": null}'
                : `{"hasNextPage": true, "endCursor": "${after}"}`;
        const body = `{"data": {"repository": {"issues": {"nodes": ${nodes}, "pageInfo": ${info}, "totalCount": 3}}}}`;
        return { status: 200, headers: [], body };
    };
    const at = ['repository', 'issues'];

    test('is read page by page by its cursor', () => {
        const api = Api.github().limits(new Limits().page(2));
        const listing = api.connection('q', { a: 1 }, at);
        const first = listing.start();
        expect([first.repeatable, first.body]).toEqual([
            true,
            '{"query":"q","variables":{"a":1,"after":null,"first":2}}',
        ]);
        const second = listing.answer(issues('[{"n": 1}, {"n": 2}]', 'Mg'));
        expect(second.act === 'send' ? second.request.body : undefined).toBe(
            '{"query":"q","variables":{"a":1,"after":"Mg","first":2}}',
        );
        const last = listing.answer(issues('[{"n": 3}]'));
        const found = last.act === 'done' ? last.found : undefined;
        expect(
            found
                ?.items()
                .map((node) => (node instanceof JsonObject ? node.members().length : node)),
        ).toEqual([1, 1, 1]);
        expect([found?.whole(), found?.total()]).toEqual([true, 3]);
    });

    test('not there is nothing first and missing later', () => {
        const api = Api.github();
        const gone = api.connection('q', {}, at);
        gone.start();
        expect(
            gone.answer({ status: 200, headers: [], body: '{"data": {"repository": null}}' }),
        ).toEqual({
            act: 'done',
            found: undefined,
        });
        const hidden = api.connection('q', {}, at);
        hidden.start();
        const notFound =
            '{"data": {"repository": null}, "errors": [{"type": "NOT_FOUND", "path": ["repository"], "message": "gone"}]}';
        expect(hidden.answer({ status: 200, headers: [], body: notFound })).toEqual({
            act: 'done',
            found: undefined,
        });
        const odd = api.connection('q', {}, at);
        odd.start();
        expect(
            odd.answer({ status: 200, headers: [], body: '{"data": {"repository": 7}}' }),
        ).toEqual({
            act: 'done',
            found: undefined,
        });
        const later = api.connection('q', {}, at);
        later.start();
        later.answer(issues('[]', 'x'));
        expect(
            kindOf(() =>
                later.answer({ status: 200, headers: [], body: '{"data": {"repository": {}}}' }),
            ),
        ).toBe('missing');
    });

    test('what is no connection is refused', () => {
        const api = Api.github();
        expect(
            kindOf(() => api.connection('q', [] as unknown as Record<string, never>, ['a'])),
        ).toBe('bad_name');
        expect(kindOf(() => api.connection('q', {}, []))).toBe('bad_name');
        expect(kindOf(() => api.connection('q', {}, ['a', '']))).toBe('bad_name');
        for (const body of [
            '{"data": {"a": 1}}',
            '{"data": {"a": {"nodes": []}}}',
            '{"data": {"a": {"nodes": [], "pageInfo": {"hasNextPage": true, "endCursor": null}}}}',
            '{"data": {"a": {"nodes": [], "nodes": []}}}',
            '{"data": {"a": {"nodes": [1e400], "pageInfo": {"hasNextPage": false}}}}',
        ]) {
            const listing = api.connection('q', {}, ['a']);
            listing.start();
            expect(kindOf(() => listing.answer({ status: 200, headers: [], body }))).toBe(
                'malformed',
            );
        }
        const declined = api.connection('q', {}, ['a']);
        declined.start();
        expect(
            kindOf(() =>
                declined.answer({
                    status: 200,
                    headers: [],
                    body: '{"data": null, "errors": [{"message": "no"}]}',
                }),
            ),
        ).toBe('declined');
    });
});

describe("a poll of a repository's tags", () => {
    test("GitHub's, read whole by name, remember every name the read may list", () => {
        const api = Api.github().limits(new Limits().page(2));
        const poll = api.repository('a/b').tags().readBack(new Cursor(), 2);
        const tag = (name: string) => ({ name, commit: { sha: 'c' } });
        const next = '<https://api.github.com/repos/a/b/tags?page=2>; rel="next"';
        const answers: HttpResponse[] = [
            {
                status: 200,
                headers: [['Link', next]],
                body: JSON.stringify([tag('v1'), tag('v2')]),
            },
            { status: 200, headers: [], body: JSON.stringify([tag('v3'), tag('v4')]) },
        ];
        const ran = driven(poll, answers[Symbol.iterator]());
        const came = ran.came;
        if (came === undefined || 'failed' in came || came.found === undefined) {
            throw new Error('the poll found nothing');
        }
        expect(came.found.cursor().seen).toEqual(['v1', 'v2', 'v3', 'v4']);
    });
});

describe('a batch of repositories', () => {
    const SHA = '0123456789abcdef0123456789abcdef01234567';
    const TAG_SHA = '7a90000000000000000000000000000000000002';
    /** The query and variables `batch` asks. */
    const asked = (batch: Batch): [string, unknown] => {
        const body = JSON.parse(String(exposedBody(batch.start()))) as {
            query: string;
            variables: unknown;
        };
        return [body.query, body.variables];
    };
    /** What `batch` finds in an answer of `status` with `body`. */
    const answered = (batch: Batch, body: string, status = 200): (Watched | undefined)[] => {
        batch.start();
        const step = batch.answer({ status, headers: [], body });
        if (step.act !== 'done') {
            throw new Error('the batch asks for more');
        }
        return step.found;
    };

    test('names each member as its forge s batch does', () => {
        const github = Api.github();
        const gitlab = Api.gitlab();
        expect(kindOf(() => github.batch([{ project: 9 }]))).toBe('unsupported');
        expect(kindOf(() => gitlab.batch([{ path: 'acme/app' }]))).toBe('unsupported');
        expect(kindOf(() => Api.codeberg().batch([{ path: 'acme/app' }]))).toBe('unsupported');
        expect(kindOf(() => github.batch([]))).toBe('empty');
        expect(kindOf(() => github.batch([{ path: 'acme' }]))).toBe('bad_repository');
        for (const id of [0, 1.5, Number.MAX_SAFE_INTEGER + 1]) {
            expect(kindOf(() => gitlab.batch([{ project: id }]))).toBe('bad_name');
        }
        const many = Array.from({ length: 101 }, () => ({ project: 1 }));
        expect(kindOf(() => gitlab.batch(many))).toBe('too_many');
        expect(gitlab.batch(many.slice(1))).toBeDefined();
        const paths = Array.from({ length: GRAPHQL_MOST_NODES + 1 }, () => ({ path: 'a/b' }));
        expect(kindOf(() => github.batch(paths))).toBe('too_many');
    });

    test('asks no more than GitHub answers', () => {
        const batch = Api.github().batch([{ path: 'acme/app' }]);
        expect(kindOf(() => batch.releases(101))).toBe('too_many');
        expect(kindOf(() => batch.tags(101))).toBe('too_many');
        expect(() => batch.releases(-1)).toThrow(RangeError);
        expect(() => batch.tags(0.5)).toThrow(RangeError);
        expect(batch.releases(100).tags(100)).toBeDefined();
        const many = Array.from({ length: 2500 }, () => ({ path: 'acme/app' }));
        const wide = Api.github().batch(many).releases(100);
        expect(kindOf(() => wide.tags(100))).toBe('too_many');
        const gitlab = Api.gitlab().batch([{ project: 9 }]);
        expect(kindOf(() => gitlab.tags(1))).toBe('unsupported');
    });

    test('asks GitHub each member under its alias, and GitLab each project by its global id', () => {
        const batch = Api.github()
            .batch([{ path: 'acme/app' }, { path: 'acme/lib' }])
            .releases(5)
            .tags(3);
        const [query, variables] = asked(batch);
        expect(query).toContain(
            ' m1: repository(owner: $o1, name: $n1) { databaseId url releases(first: 5,',
        );
        expect(variables).toEqual({ o0: 'acme', n0: 'app', o1: 'acme', n1: 'lib' });
        expect(asked(batch.fields('full'))[0]).toContain('isPrerelease createdAt publishedAt');
        expect(batch.start().repeatable).toBe(true);
        const lab = Api.gitlab().batch([{ project: 9 }, { project: 12 }]);
        expect(asked(lab)).toEqual([
            'query($ids: [ID!]) { projects(ids: $ids, first: 2) { nodes { id webUrl } } }',
            { ids: ['gid://gitlab/Project/9', 'gid://gitlab/Project/12'] },
        ]);
        expect(asked(lab.releases(2).fields('full'))[0]).toContain('createdAt releasedAt');
    });

    test('reads GitHub s answer at each alias, a tag of no commit left out', () => {
        const batch = Api.github()
            .batch([{ path: 'acme/app' }, { path: 'acme/gone' }])
            .tags(5);
        const body = JSON.stringify({
            data: {
                m0: {
                    databaseId: 1,
                    url: null,
                    releases: null,
                    refs: {
                        nodes: [
                            { name: 'bare', target: null },
                            {
                                name: 'v2',
                                target: {
                                    __typename: 'Tag',
                                    oid: TAG_SHA,
                                    tagger: null,
                                    target: { __typename: 'Commit', oid: SHA },
                                },
                            },
                            {
                                name: 'deep',
                                target: { __typename: 'Tag', oid: TAG_SHA, target: null },
                            },
                        ],
                    },
                },
                m1: null,
            },
        });
        const [watched, gone] = answered(batch, body);
        expect(gone).toBeUndefined();
        expect(watched?.url()).toBeUndefined();
        expect(watched?.releases()).toEqual([]);
        expect(watched?.tags().map((one) => [one.name(), one.object(), one.created()])).toEqual([
            ['v2', TAG_SHA, undefined],
        ]);
        expect(kindOf(() => answered(batch, '{"data": null}'))).toBe('malformed');
        expect(
            kindOf(() => answered(batch, '{"errors": [{"type": "NOT_FOUND", "path": ["m0"]}]}')),
        ).toBe('malformed');
        expect(kindOf(() => answered(batch, '{"data": {"m0": null}}'))).toBe('malformed');
        expect(kindOf(() => answered(batch, '{}', 401))).toBe('unauthorized');
    });

    test('reads GitLab s answer by each project s id', () => {
        const batch = Api.gitlab().batch([{ project: 9 }, { project: 12 }]);
        const body = JSON.stringify({
            data: { projects: { nodes: [{ id: 'gid://gitlab/Project/9', releases: null }] } },
        });
        const [watched, gone] = answered(batch, body);
        expect([watched?.id(), watched?.url(), watched?.releases(), gone]).toEqual([
            9,
            undefined,
            [],
            undefined,
        ]);
        expect(kindOf(() => answered(batch, '{"data": null}'))).toBe('malformed');
    });

    test('runs its one request', async () => {
        const batch = Api.gitlab().batch([{ project: 9 }]);
        const found = await batch.run(() =>
            Promise.resolve({
                status: 200,
                headers: [],
                body: '{"data": {"projects": {"nodes": []}}}',
            }),
        );
        expect(found).toEqual([undefined]);
    });
});

describe('a relisting and a dated read', () => {
    test('each run their requests', async () => {
        const repository = Api.github().limits(new Limits().pages(1)).repository('a/b');
        const relisted = await repository
            .releases()
            .relisted([new Validators('"1"')])
            .run(() => Promise.resolve(UNCHANGED));
        expect(relisted).toBe('unchanged');
        const dated = await repository
            .release('v1')
            .dated()
            .run(() => Promise.resolve({ status: 404, headers: [], body: '{}' }));
        expect(dated).toBeUndefined();
    });

    test('a dated read asks again where its read does', () => {
        const get = Api.github().repository('a/b').release('v1');
        const request = get.start();
        const asking = {
            start: () => request,
            answer: () => ({ act: 'send', request }),
        } as unknown as Get<Release>;
        const step = new Dating(asking).answer({ status: 200, headers: [], body: '{}' });
        expect(step).toEqual({ act: 'send', request });
    });
});
