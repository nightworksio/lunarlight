import { describe, expect, test } from 'vitest';

import { Api } from '@nightworksio/lunarlight-forge';
import { exposedBody } from '@nightworksio/lunarlight-http';

import { kindOf } from '../../forge/test/thrown.ts';
import { type Batch, GRAPHQL_MOST_NODES, type Watched, batch } from '../src/index.ts';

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
        expect(kindOf(() => batch(github, [{ project: 9 }]))).toBe('unsupported');
        expect(kindOf(() => batch(gitlab, [{ path: 'acme/app' }]))).toBe('unsupported');
        expect(kindOf(() => batch(Api.codeberg(), [{ path: 'acme/app' }]))).toBe('unsupported');
        expect(kindOf(() => batch(Api.codeberg(), [{ project: 9 }]))).toBe('unsupported');
        expect(kindOf(() => batch(github, []))).toBe('empty');
        expect(kindOf(() => batch(github, [{ path: 'acme' }]))).toBe('bad_repository');
        for (const id of [0, 1.5, Number.MAX_SAFE_INTEGER + 1]) {
            expect(kindOf(() => batch(gitlab, [{ project: id }]))).toBe('bad_name');
        }
        const many = Array.from({ length: 101 }, () => ({ project: 1 }));
        expect(kindOf(() => batch(gitlab, many))).toBe('too_many');
        expect(batch(gitlab, many.slice(1))).toBeDefined();
        const paths = Array.from({ length: GRAPHQL_MOST_NODES + 1 }, () => ({ path: 'a/b' }));
        expect(kindOf(() => batch(github, paths))).toBe('too_many');
    });

    test('asks no more than GitHub answers', () => {
        const batched = batch(Api.github(), [{ path: 'acme/app' }]);
        expect(kindOf(() => batched.releases(101))).toBe('too_many');
        expect(kindOf(() => batched.tags(101))).toBe('too_many');
        expect(() => batched.releases(-1)).toThrow(
            new RangeError('a batch asks a whole number of none or more'),
        );
        expect(batched.releases(0).tags(0)).toBeDefined();
        expect(() => batched.tags(0.5)).toThrow(RangeError);
        expect(batched.releases(100).tags(100)).toBeDefined();
        const many = Array.from({ length: 2500 }, () => ({ path: 'acme/app' }));
        const wide = batch(Api.github(), many).releases(100);
        expect(kindOf(() => wide.tags(100))).toBe('too_many');
        // As many nodes as GitHub answers are asked.
        expect(wide.tags(99)).toBeDefined();
        const gitlab = batch(Api.gitlab(), [{ project: 9 }]);
        expect(kindOf(() => gitlab.tags(1))).toBe('unsupported');
    });

    test('asks GitHub each member under its alias, and GitLab each project by its global id', () => {
        const batched = batch(Api.github(), [{ path: 'acme/app' }, { path: 'acme/lib' }])
            .releases(5)
            .tags(3);
        const [query, variables] = asked(batched);
        expect(query).toContain(
            ' m1: repository(owner: $o1, name: $n1) { databaseId url releases(first: 5,',
        );
        expect(variables).toEqual({ o0: 'acme', n0: 'app', o1: 'acme', n1: 'lib' });
        expect(asked(batched.fields('full'))[0]).toContain('isPrerelease createdAt publishedAt');
        expect(batched.start().repeatable).toBe(true);
        const lab = batch(Api.gitlab(), [{ project: 9 }, { project: 12 }]);
        expect(asked(lab)).toEqual([
            'query($ids: [ID!]) { projects(ids: $ids, first: 2) { nodes { id webUrl } } }',
            { ids: ['gid://gitlab/Project/9', 'gid://gitlab/Project/12'] },
        ]);
        expect(asked(lab.releases(2).fields('full'))[0]).toContain('createdAt releasedAt');
    });

    test('reads GitHub s answer at each alias, a tag of no commit left out', () => {
        const batched = batch(Api.github(), [{ path: 'acme/app' }, { path: 'acme/gone' }]).tags(5);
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
        const [watched, gone] = answered(batched, body);
        expect(gone).toBeUndefined();
        expect(watched?.url()).toBeUndefined();
        expect(watched?.releases()).toEqual([]);
        expect(watched?.tags().map((one) => [one.name(), one.object(), one.created()])).toEqual([
            ['v2', TAG_SHA, undefined],
        ]);
        expect(kindOf(() => answered(batched, '{"data": null}'))).toBe('malformed');
        expect(
            kindOf(() => answered(batched, '{"errors": [{"type": "NOT_FOUND", "path": ["m0"]}]}')),
        ).toBe('malformed');
        expect(kindOf(() => answered(batched, '{"data": {"m0": null}}'))).toBe('malformed');
        expect(kindOf(() => answered(batched, '{}', 401))).toBe('unauthorized');
        // A key written twice is refused wherever it is, read or not.
        const twice = `${body.slice(0, -1)}, "extensions": {"a": 1, "a": 2}}`;
        expect(kindOf(() => answered(batched, twice))).toBe('malformed');
    });

    test('reads GitLab s answer by each project s id', () => {
        const batched = batch(Api.gitlab(), [{ project: 9 }, { project: 12 }]);
        const body = JSON.stringify({
            data: { projects: { nodes: [{ id: 'gid://gitlab/Project/9', releases: null }] } },
        });
        const [watched, gone] = answered(batched, body);
        expect([watched?.id(), watched?.url(), watched?.releases(), gone]).toEqual([
            9,
            undefined,
            [],
            undefined,
        ]);
        expect(kindOf(() => answered(batched, '{"data": null}'))).toBe('malformed');
    });

    test('runs its one request', async () => {
        const batched = batch(Api.gitlab(), [{ project: 9 }]);
        const found = await batched.run(() =>
            Promise.resolve({
                status: 200,
                headers: [],
                body: '{"data": {"projects": {"nodes": []}}}',
            }),
        );
        expect(found).toEqual([undefined]);
    });
});
