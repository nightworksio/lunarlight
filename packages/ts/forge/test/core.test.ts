import { describe, expect, test } from 'vitest';

import * as family from '@nightworksio/lunarlight-forge/family';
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
        expect(step).toEqual({ act: 'send', request });
    });
});
