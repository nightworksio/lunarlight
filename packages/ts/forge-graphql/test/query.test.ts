import { describe, expect, test } from 'vitest';

import { Api, type HttpResponse, Limits } from '@nightworksio/lunarlight-forge';
import { JsonObject } from '@nightworksio/lunarlight-json';

import { kindOf, refused } from '../../forge/test/thrown.ts';
import {
    type Answered,
    GRAPHQL_MOST_FIRST,
    connection,
    graphql,
    graphqlFirst,
    graphqlMutation,
} from '../src/index.ts';

describe("a caller's GraphQL query", () => {
    /** What GitHub's API answers the query `body`, with `headers`. */
    const asked = (body: string, headers: [string, string][] = []): Answered => {
        const query = graphql(Api.github(), '{ viewer { login } }', {});
        query.start();
        const step = query.answer({ status: 200, headers, body });
        if (step.act !== 'done') {
            throw new Error('a query is answered in one answer');
        }
        return step.found;
    };

    test('is a repeatable POST, and a mutation is not', () => {
        const api = Api.github();
        const query = graphql(api, 'query($n: Int) { a }', { n: 1 }).start();
        expect([query.url.expose(), query.repeatable, query.body]).toEqual([
            'https://api.github.com/graphql',
            true,
            '{"query":"query($n: Int) { a }","variables":{"n":1}}',
        ]);
        expect(graphqlMutation(api, 'mutation { a }', {}).start().repeatable).toBe(false);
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
        expect([declined.kind, declined.answered]).toEqual(['declined', 'a; b']);
        // An error that says nothing adds nothing to what is said.
        const unsaid = refused(() =>
            asked('{"data": null, "errors": [{"type": "X"}, {"message": "b"}]}'),
        );
        expect(unsaid.answered).toBe('b');
        expect(
            kindOf(() => asked('{"errors": [{"message": "slow"}]}', [['Retry-After', '30']])),
        ).toBe('rate_limited');
        const typed = refused(() =>
            asked('{"data": {"a": 1}, "errors": [{"type": "RATE_LIMITED", "message": "out"}]}'),
        );
        expect([typed.kind, typed.answered]).toEqual(['rate_limited', 'out']);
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
        expect(() => graphqlFirst(-1)).toThrow(
            new RangeError('a number of items is a whole number of none or more'),
        );
        expect(() => graphqlFirst(1.5)).toThrow(RangeError);
    });

    test("is asked at an endpoint of the API's origin alone", async () => {
        const api = Api.at('github', 'https://ghes.example/api/v3').graphqlAt(
            'https://ghes.example/graphql-proxy?x=1',
        );
        const query = graphql(api.identified('me'), '{ a }', {});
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
        const listing = connection(api, 'q', { a: 1 }, at);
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
        const gone = connection(api, 'q', {}, at);
        gone.start();
        expect(
            gone.answer({ status: 200, headers: [], body: '{"data": {"repository": null}}' }),
        ).toEqual({
            act: 'done',
            found: undefined,
        });
        const hidden = connection(api, 'q', {}, at);
        hidden.start();
        const notFound =
            '{"data": {"repository": null}, "errors": [{"type": "NOT_FOUND", "path": ["repository"], "message": "gone"}]}';
        expect(hidden.answer({ status: 200, headers: [], body: notFound })).toEqual({
            act: 'done',
            found: undefined,
        });
        const empty = connection(api, 'q', {}, at);
        empty.start();
        expect(
            empty.answer({
                status: 200,
                headers: [],
                body: '{"data": {"repository": {"issues": null}}}',
            }),
        ).toEqual({ act: 'done', found: undefined });
        const odd = connection(api, 'q', {}, at);
        odd.start();
        expect(
            odd.answer({ status: 200, headers: [], body: '{"data": {"repository": 7}}' }),
        ).toEqual({
            act: 'done',
            found: undefined,
        });
        const later = connection(api, 'q', {}, at);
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
            kindOf(() => connection(api, 'q', [] as unknown as Record<string, never>, ['a'])),
        ).toBe('bad_name');
        expect(kindOf(() => connection(api, 'q', {}, []))).toBe('bad_name');
        expect(kindOf(() => connection(api, 'q', {}, ['a', '']))).toBe('bad_name');
        for (const body of [
            '{"data": {"a": 1}}',
            '{"data": {"a": {"nodes": []}}}',
            '{"data": {"a": {"nodes": [], "pageInfo": {"hasNextPage": true, "endCursor": null}}}}',
            '{"data": {"a": {"nodes": [], "nodes": []}}}',
            '{"data": {"a": {"nodes": [1e400], "pageInfo": {"hasNextPage": false}}}}',
        ]) {
            const listing = connection(api, 'q', {}, ['a']);
            listing.start();
            expect(kindOf(() => listing.answer({ status: 200, headers: [], body }))).toBe(
                'malformed',
            );
        }
        const declined = connection(api, 'q', {}, ['a']);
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
