import { describe, expect, test } from 'vitest';

import { Api } from '@nightworksio/lunarlight-forge';
import { exposedBody } from '@nightworksio/lunarlight-http';

import { kindOf } from '../../forge/test/thrown.ts';
import {
    type Batch,
    type Found,
    MOST_GRAPHQL_NODES,
    Unresolved,
    Watched,
    batch,
} from '../src/index.ts';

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
    const answered = (batch: Batch, body: string, status = 200): Found[] => {
        batch.start();
        const step = batch.answer({ status, headers: [], body });
        if (step.act !== 'done') {
            throw new Error('the batch asks for more');
        }
        return step.found;
    };

    /** The repository `found` is. */
    const watchedIn = (found: Found): Watched => {
        if (!(found instanceof Watched)) {
            throw new TypeError('the member was not read');
        }
        return found;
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
        const paths = Array.from({ length: MOST_GRAPHQL_NODES + 1 }, () => ({ path: 'a/b' }));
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

    test('reads GitHub s answer at each alias, a tag of nothing left out', () => {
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
                            { name: 'odd', target: { __typename: 'Note', oid: SHA } },
                            { name: 'key', target: { __typename: 'Blob', oid: SHA } },
                        ],
                    },
                },
                m1: null,
            },
        });
        const [first, gone] = answered(batched, body);
        const watched = watchedIn(first);
        expect(gone).toBeUndefined();
        expect(watched.url()).toBeUndefined();
        expect(watched.releases()).toEqual([]);
        expect(watched.tags().map((one) => [one.name(), one.object(), one.created()])).toEqual([
            ['v2', TAG_SHA, undefined],
            ['key', undefined, undefined],
        ]);
        expect(watched.tags().map((one) => one.target())).toEqual([
            { kind: 'commit', id: SHA },
            { kind: 'blob', id: SHA },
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

    describe('beside an error GitHub lists', () => {
        const batched = batch(Api.github(), [{ path: 'acme/app' }, { path: 'acme/closed' }]);
        const forbidden = { type: 'FORBIDDEN', path: ['m1'], message: 'no' };
        const gone = { type: 'NOT_FOUND', path: ['m1'] };
        /** Each member told by its id, `undefined` where it is not there, or its error's kind. */
        const told = (second: unknown, ...errors: unknown[]) => {
            const data = { m0: { databaseId: 1, url: null }, m1: second };
            return answered(batched, JSON.stringify({ data, errors })).map((found) =>
                found instanceof Unresolved ? found.kind() : found?.id(),
            );
        };

        test('of one member reads the others', () => {
            expect(told(null, forbidden)).toEqual([1, 'FORBIDDEN']);
            const below = { type: 'NOT_FOUND', path: ['m1', 'refs', 'nodes', 0] };
            expect(told({ refs: 1 }, below)).toEqual([1, 'NOT_FOUND']);
            const first = { type: 'FORBIDDEN', path: ['m0'] };
            expect(told(null, gone, first)).toEqual(['FORBIDDEN', undefined]);
            const later = { type: 'SERVICE_UNAVAILABLE', path: ['m1'] };
            expect(told(null, gone, forbidden, later)).toEqual([1, 'FORBIDDEN']);
        });

        test('needs no more of the member that is refused', () => {
            const left = JSON.stringify({ data: { m0: null }, errors: [forbidden] });
            const [there, refused] = answered(batched, left);
            expect(there).toBeUndefined();
            expect(refused instanceof Unresolved && refused.message()).toBe('no');
            const other = JSON.stringify({ data: { m1: null }, errors: [forbidden] });
            expect(kindOf(() => answered(batched, other))).toBe('malformed');
        });

        test.each([
            ['the query', []],
            ['an index', [0]],
            ['an alias not asked', ['m2']],
            ['an alias written otherwise', ['m01']],
            ['a field of the query', ['viewer']],
        ])('of %s refuses the batch', (_, path) => {
            expect(kindOf(() => told(null, forbidden, { type: 'INTERNAL', path }))).toBe(
                'declined',
            );
        });

        test('refuses the batch where it says no more, or is the rate limit s', () => {
            expect(kindOf(() => told(null, 1))).toBe('malformed');
            const limited = { type: 'RATE_LIMITED', path: ['m0'] };
            expect(kindOf(() => told(null, forbidden, limited))).toBe('rate_limited');
            const none = JSON.stringify({ data: null, errors: [forbidden] });
            expect(kindOf(() => answered(batched, none))).toBe('declined');
            // A number no double holds is refused wherever it is.
            const large = '{"data": {"m0": null, "m1": null, "x": 1e999}}';
            expect(kindOf(() => answered(batched, large))).toBe('malformed');
        });
    });

    test('reads GitLab s answer by each project s id', () => {
        const batched = batch(Api.gitlab(), [{ project: 9 }, { project: 12 }]);
        const body = JSON.stringify({
            data: { projects: { nodes: [{ id: 'gid://gitlab/Project/9', releases: null }] } },
        });
        const [first, gone] = answered(batched, body);
        const watched = watchedIn(first);
        expect([watched.id(), watched.url(), watched.releases(), gone]).toEqual([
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
