import { describe, expect, test } from 'vitest';

import * as ask from '@nightworksio/lunarlight-forge/family/ask';
import { pageSize } from '@nightworksio/lunarlight-forge/family/listing';
import { Stamped } from '@nightworksio/lunarlight-http';

import { driven } from '../../tools/flows.ts';
import { connectionIn, graphedOf } from '../src/graphql.ts';
import {
    Api,
    Cursor,
    Dating,
    type ForgeError,
    type Get,
    type HttpRequest,
    type HttpResponse,
    Limits,
    type Relisted,
    type Release,
    Validators,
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

    test('a listing the forge counts more of than its pages list is not whole', () => {
        const counted = { ...released('"2"', 'v1'), headers: [['X-Total', '7']] } as const;
        const gitlab = Api.gitlab().repository('a/b').releases();
        const body = '[{"tag_name":"v1","_links":{"self":"https://gitlab.com/a/b/-/releases/v1"}}]';
        const { came } = driven(gitlab.relisted([]), [{ ...counted, body }][Symbol.iterator]());
        if (came === undefined || 'failed' in came || typeof came.found !== 'object') {
            throw new Error('a short page ends the listing');
        }
        const { listed } = came.found;
        expect([listed.items().length, listed.whole(), listed.total()]).toEqual([1, false, 7]);
    });

    test('a page asked whatever it holds that did not change is refused', () => {
        const two = new Limits().page(2);
        expect(kindOf(() => relisted(two, ['"1"'], [released('"2"', 'v2', 'v1'), UNCHANGED]))).toBe(
            'answered',
        );
    });

    test('a page asked whatever it holds is read, whatever the validators name', () => {
        const two = new Limits().page(2);
        // The second page is asked whatever it holds once the first changed, and past the
        // validators once none changed.
        expect(
            kindOf(() => relisted(two, ['"1"', '"2"'], [released('"3"', 'v2', 'v1'), UNCHANGED])),
        ).toBe('answered');
        expect(kindOf(() => relisted(two, ['"1"'], [UNCHANGED, UNCHANGED]))).toBe('answered');
    });

    test('the pages the validators name are asked past the limits, and only then unchanged', () => {
        const releases = Api.github().limits(new Limits().pages(1)).repository('a/b').releases();
        const known = [new Validators('"1"'), new Validators('"2"')];
        const ran = driven(releases.relisted(known), [UNCHANGED, UNCHANGED][Symbol.iterator]());
        expect([ran.sent.length, ran.came]).toEqual([2, { found: 'unchanged' }]);
    });

    test('a listing that ended with the pages named asks for none past them', () => {
        const releases = Api.github().limits(new Limits().page(2)).repository('a/b').releases();
        const known = [new Validators('"1"'), new Validators('"2"')];
        const ran = driven(
            releases.relisted(known).ended(),
            [UNCHANGED, UNCHANGED][Symbol.iterator](),
        );
        expect([ran.sent.length, ran.came]).toEqual([2, { found: 'unchanged' }]);
        const whole = driven(
            releases.relisted([]).ended(),
            [released('"1"', 'v1')][Symbol.iterator](),
        );
        expect(whole.came).not.toEqual({ found: 'unchanged' });
    });

    test('the pages before the one that changed are read again, the first first', () => {
        const releases = Api.github().limits(new Limits().page(2)).repository('a/b').releases();
        const known = [new Validators('"1"'), new Validators('"2"')];
        const ran = driven(
            releases.relisted(known),
            [
                UNCHANGED,
                released('"5"', 'v4', 'v3'),
                released('"6"', 'v2', 'v1'),
                released('"7"', 'v0'),
            ][Symbol.iterator](),
        );
        expect(ran.sent.map((request) => request.url.expose())).toEqual([
            'https://api.github.com/repos/a/b/releases?per_page=2',
            'https://api.github.com/repos/a/b/releases?per_page=2&page=2',
            'https://api.github.com/repos/a/b/releases?per_page=2',
            'https://api.github.com/repos/a/b/releases?per_page=2&page=3',
        ]);
        const found = (ran.came as { readonly found: Relisted<Release> }).found;
        expect(
            found === 'unchanged'
                ? found
                : [
                      found.listed.items().map((one) => one.tag()),
                      found.listed.whole(),
                      found.validators.map((one) => one.etag),
                  ],
        ).toEqual([['v2', 'v1', 'v4', 'v3', 'v0'], true, ['"6"', '"5"', '"7"']]);
    });

    test('a third page that changed has the two before it read again, each once', () => {
        const releases = Api.github().limits(new Limits().page(2)).repository('a/b').releases();
        const known = ['"1"', '"2"', '"3"'].map((etag) => new Validators(etag));
        const ran = driven(
            releases.relisted(known),
            [
                UNCHANGED,
                UNCHANGED,
                released('"7"', 'v2', 'v1'),
                released('"5"', 'v6', 'v5'),
                released('"6"', 'v4', 'v3'),
                released('"8"', 'v0'),
            ][Symbol.iterator](),
        );
        expect(ran.sent.map((request) => request.url.expose().split('?')[1])).toEqual([
            'per_page=2',
            'per_page=2&page=2',
            'per_page=2&page=3',
            'per_page=2',
            'per_page=2&page=2',
            'per_page=2&page=4',
        ]);
        const found = (ran.came as { readonly found: Relisted<Release> }).found;
        expect(
            found === 'unchanged' ? found : found.listed.items().map((one) => one.tag()),
        ).toEqual(['v6', 'v5', 'v4', 'v3', 'v2', 'v1', 'v0']);
    });

    test('a page that is not full, or is the last, ends it whole within its items', () => {
        const three = new Limits().page(3);
        const both = released('"2"', 'v2', 'v1');
        expect(relisted(three, [], [both])).toEqual([['v2', 'v1'], true, ['"2"']]);
        expect(relisted(three.items(2), [], [both])).toEqual([['v2', 'v1'], true, ['"2"']]);
        expect(relisted(three.items(1), [], [both])).toEqual([['v2'], false, ['"2"']]);
        // A full page at the most items ends it, not whole, as the next may list more.
        const two = new Limits().page(2);
        expect(relisted(two.items(2), [], [both])).toEqual([['v2', 'v1'], false, ['"2"']]);
        const tree = Api.github().limits(two).repository('a/b').tree('main');
        const entries = [
            { path: 'a', mode: '100644', type: 'blob', sha: '1' },
            { path: 'b', mode: '100644', type: 'blob', sha: '2' },
        ];
        const ran = driven(
            tree.relisted([]),
            [
                {
                    status: 200,
                    headers: [],
                    body: JSON.stringify({ sha: 's', truncated: false, tree: entries }),
                } satisfies HttpResponse,
            ][Symbol.iterator](),
        );
        const came = ran.came as { readonly found: Relisted<unknown> };
        expect(came.found !== 'unchanged' && came.found.listed.whole()).toBe(true);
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

    test('a tree Forgejo pages is relisted to the page at which its pages list all it holds', () => {
        // Each page is `truncated` and counts the whole tree; the last is full in the second case,
        // and no page past it is asked for in either.
        const cases: [number, string[]][] = [
            [3, ['c']],
            [4, ['c', 'd']],
        ];
        for (const [total, last] of cases) {
            const page = (etag: string, paths: string[]): HttpResponse => {
                const tree = paths.map((path) => ({
                    path,
                    mode: '100644',
                    type: 'blob',
                    sha: '1',
                }));
                const body = JSON.stringify({
                    sha: 't',
                    truncated: true,
                    total_count: total,
                    tree,
                });
                return { status: 200, headers: [['ETag', etag]], body };
            };
            const tree = Api.codeberg().repository('a/b').tree('main');
            const ran = driven(
                tree.relisted([new Validators('"1"')]),
                [page('"2"', ['a', 'b']), page('"3"', last)][Symbol.iterator](),
            );
            expect(ran.sent).toHaveLength(2);
            const came = ran.came as { readonly found: Relisted<unknown> } | undefined;
            const found = came?.found;
            expect(found !== undefined && found !== 'unchanged' && found.listed.whole()).toBe(true);
            expect(
                found !== undefined && found !== 'unchanged' ? found.listed.items().length : 0,
            ).toBe(2 + last.length);
        }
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

describe('a tree that is not there', () => {
    /** A page of a tree that says there are more. */
    const more: HttpResponse = {
        status: 200,
        headers: [],
        body: JSON.stringify({
            sha: 's',
            truncated: true,
            tree: [{ path: 'a', mode: '100644', type: 'blob', sha: '1' }],
        }),
    };

    /** What the tree of `api`'s repository comes to over `answers`: what it finds, or a refusal. */
    function came(api: Api, again: boolean, ...answers: HttpResponse[]): unknown {
        const tree = api.repository('a/b').tree('main');
        const given = answers[Symbol.iterator]();
        const ran = again ? driven(tree.relisted([]), given) : driven(tree, given);
        return ran.came;
    }

    /** An answer of `status` that says nothing. */
    function answer(status: number): HttpResponse {
        return { status, headers: [], body: '{}' };
    }

    test.each([
        ['github', Api.github(), [404, 422], [400, 409]],
        ['forgejo', Api.codeberg(), [404, 400], [409, 422]],
        ['gitlab', Api.gitlab(), [404], [400, 422]],
    ] as const)('is nothing by the statuses of %s', (_, api, none, refusals) => {
        for (const status of none) {
            expect(came(api, false, answer(status))).toStrictEqual({ found: undefined });
            expect(came(api, true, answer(status))).toStrictEqual({ found: undefined });
        }
        for (const status of refusals) {
            expect(came(api, false, answer(status))).toHaveProperty('failed');
        }
    });

    test('is told by the first page alone', () => {
        expect(came(Api.codeberg(), false, more, answer(400))).toHaveProperty('failed');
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
        const removal = Api.github().repository('a/b').deleteVariable('X');
        removal.start();
        try {
            removal.answer({ status: 404, headers: [], body });
        } catch (error) {
            const refused = error as ForgeError;
            return [refused.kind, refused.status, refused.answered];
        }
        throw new Error('a 404 is refused');
    };
    expect(said('{"message":"Not Found"}')).toEqual(['missing', 404, 'Not Found']);
    expect(said('{}')).toEqual(['missing', 404, undefined]);
    expect(said('not json')).toEqual(['missing', 404, undefined]);
});

describe("the family packages' entries", () => {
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
        expect(shown(ask.get(repository, '/x'))).toEqual(['GET', `${at}/x`, undefined]);
        expect(shown(ask.send(repository, '/x', { b: 1, a: [true] }))).toEqual([
            'POST',
            `${at}/x`,
            '{"a":[true],"b":1}',
        ]);
        expect(shown(ask.put(owner, '/y', {}))).toEqual([
            'PUT',
            'https://api.github.com/orgs/acme/y',
            '{}',
        ]);
        expect(shown(ask.patch(repository, '/x', { a: null }))).toEqual([
            'PATCH',
            `${at}/x`,
            '{"a":null}',
        ]);
        expect(shown(ask.remove(repository, '/x'))).toEqual(['DELETE', `${at}/x`, undefined]);
        expect(pageSize(api)).toBe(30);
        expect(pageSize(Api.codeberg())).toBe(50);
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

test("a GraphQL API is put at an endpoint of the API's origin alone", () => {
    const api = Api.at('github', 'https://ghes.example/api/v3').graphqlAt(
        'https://ghes.example/graphql-proxy?x=1',
    );
    expect(api.graphqlEndpoint()).toBe('https://ghes.example/graphql-proxy?x=1');
    expect(Api.github().graphqlEndpoint()).toBeUndefined();
    const elsewhere = refused(() => Api.github().graphqlAt('https://evil.example/graphql'));
    expect([elsewhere.kind, elsewhere.origin]).toEqual(['bad_url', 'https://evil.example']);
    expect(kindOf(() => Api.github().graphqlAt('not a url'))).toBe('bad_url');
    expect(kindOf(() => Api.github().graphqlAt('http://api.github.com/graphql'))).toBe('bad_url');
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
        expect(step.act === 'send' && step.request).toBe(request);
    });
});
