import { describe, expect, test } from 'vitest';

import {
    type Activity,
    type Alert,
    Api,
    Cursor,
    type HttpRequest,
    type HttpResponse,
    Issue,
    Moment,
    Validators,
    headerIn,
} from '../src/index.ts';
import { kindOf } from './thrown.ts';

const repository = Api.github().repository('acme/app');

function issue(number: number, updated: string): string {
    return JSON.stringify({
        number,
        title: 't',
        html_url: `https://github.com/acme/app/issues/${String(number)}`,
        state: 'open',
        created_at: '2026-01-01T00:00:00Z',
        updated_at: updated,
    });
}

function page(issues: readonly string[], next?: string): HttpResponse {
    return {
        status: 200,
        headers: next === undefined ? [] : [['Link', `<${next}>; rel="next"`]],
        body: `[${issues.join(',')}]`,
    };
}

const SECOND = 'https://api.github.com/repos/acme/app/issues?state=all&page=2';

describe('a listing read back by a poll', () => {
    test('only a listing of items a poll can tell apart is polled', () => {
        const tree = repository.tree('main');
        expect(kindOf(() => tree.readBack(new Cursor(), 1))).toBe('unsupported');
        expect(() => repository.issues('all').readBack(new Cursor(), 0.5)).toThrow(RangeError);
        // A listing narrowed to a time or a reference is polled as it is.
        const since = repository.issues('all').since(new Date(0)).readBack(new Cursor(), 1);
        expect(since.start().url.expose()).toContain('&since=1970-01-01T00:00:00Z');
    });

    test('an item listed on two pages, as it moved while they were read, is found once', () => {
        const before = new Cursor(new Validators(), undefined, ['1']);
        const poll = repository.issues('all').readBack(before, 4);
        poll.start();
        const first = poll.answer(page([issue(3, '2026-01-03T00:00:00Z')], SECOND));
        expect(first.act).toBe('send');
        const second = poll.answer(
            page([
                issue(3, '2026-01-03T00:00:00Z'),
                issue(2, '2026-01-02T00:00:00Z'),
                issue(1, '2026-01-01T00:00:00Z'),
            ]),
        );
        if (second.act !== 'done' || second.found === undefined) {
            throw new Error('the second page holds what was read');
        }
        expect(second.found.items().map((found: Issue) => found.number())).toEqual([3, 2]);
        expect(second.found.cursor().seen).toEqual(['3', '2', '1']);
        // Starting again reads from the first page afresh.
        expect(poll.start().url.expose()).not.toBe(SECOND);
        const again = poll.answer(
            page([
                issue(4, '2026-01-04T00:00:00Z'),
                issue(3, '2026-01-03T00:00:00Z'),
                issue(1, '2026-01-01T00:00:00Z'),
            ]),
        );
        expect(again.act === 'done' && again.found?.items().map((found) => found.number())).toEqual(
            [4, 3],
        );
    });

    test('a next page outside the API is refused, and a full one without a link is asked by number', () => {
        const poll = repository
            .issues('all')
            .readBack(new Cursor(new Validators(), undefined, ['x']), 4);
        poll.start();
        expect(
            kindOf(() =>
                poll.answer(
                    page([issue(3, '2026-01-03T00:00:00Z')], 'https://elsewhere.example/2'),
                ),
            ),
        ).toBe('elsewhere');
        const small = Api.github().limits(Api.github().readWithin().page(1)).repository('acme/app');
        const paged = small.releases().readBack(new Cursor(new Validators(), undefined, ['v0']), 4);
        paged.start();
        const next = paged.answer(
            page([JSON.stringify({ tag_name: 'v2', html_url: 'https://example/v2' })]),
        );
        expect(next.act === 'send' && next.request.url.expose()).toBe(
            'https://api.github.com/repos/acme/app/releases?per_page=1&page=2',
        );
    });

    test('a later page not there is refused, and a page that reaches the cursor follows no link', () => {
        const poll = repository
            .issues('all')
            .readBack(new Cursor(new Validators(), undefined, ['x']), 4);
        poll.start();
        poll.answer(page([issue(3, '2026-01-03T00:00:00Z')], SECOND));
        expect(kindOf(() => poll.answer({ status: 404, headers: [], body: '' }))).toBe('answered');
        expect(kindOf(() => poll.answer({ status: 304, headers: [], body: '' }))).toBe('answered');
        const reached = repository
            .issues('all')
            .readBack(new Cursor(new Validators(), undefined, ['3']), 4);
        reached.start();
        const done = reached.answer(
            page([issue(3, '2026-01-03T00:00:00Z')], 'https://elsewhere.example/2'),
        );
        expect(done.act === 'done' && done.found?.cut()).toBe(false);
    });

    test('a poll of issues asks for what changed since the mark, and reads to the end', () => {
        const mark = Moment.parse('2026-01-02T00:00:00Z')?.epochNanoseconds;
        const before = new Cursor(new Validators(), mark, ['9']);
        const poll = Api.codeberg().repository('acme/app').issues('all').readBack(before, 4);
        expect(poll.start().url.expose()).toBe(
            'https://codeberg.org/api/v1/repos/acme/app/issues?state=all&type=issues&limit=50&since=2026-01-02T00:00:00Z',
        );
        const made = (number: number, updated: string): string =>
            JSON.stringify({
                number,
                title: 't',
                html_url: `https://codeberg.org/acme/app/issues/${String(number)}`,
                state: 'open',
                created_at: '2025-01-01T00:00:00Z',
                updated_at: updated,
            });
        // The issue read at the mark comes before an old one changed since, on a page of its own.
        expect(
            poll.answer(page([made(10, '2026-01-03T00:00:00Z'), made(9, '2026-01-02T00:00:00Z')]))
                .act,
        ).toBe('send');
        expect(poll.answer(page([made(1, '2026-01-04T00:00:00Z')])).act).toBe('send');
        const done = poll.answer(page([]));
        expect(done.act === 'done' && done.found?.items().map((found) => found.number())).toEqual([
            10, 1,
        ]);
        // A listing with no way to ask is asked as it is.
        const pulls = repository.pulls('all').readBack(before, 4);
        expect(pulls.start().url.expose()).not.toContain('since');
        // Nor is one whose cursor has no mark.
        const unmarked = repository.issues('all').readBack(new Cursor(), 4);
        expect(unmarked.start().url.expose()).not.toContain('since');
    });

    test('a Forgejo issue poll asks with no validators', () => {
        const mark = Moment.parse('2026-01-02T00:00:00Z')?.epochNanoseconds;
        const codeberg = Api.codeberg().repository('acme/app');
        const etag = (poll: { start(): HttpRequest }): string | undefined =>
            headerIn(poll.start(), 'If-None-Match')?.expose();
        const before = new Cursor(new Validators('"1"'), mark, ['9']);
        expect(etag(codeberg.issues('all').readBack(before, 4))).toBeUndefined();
        expect(etag(repository.issues('all').readBack(before, 4))).toBe('"1"');
        // A first poll has no mark to ask since, and asks with none all the same: its first page
        // unchanged says nothing of the pages past it.
        const unmarked = new Cursor(new Validators('"1"'));
        expect(etag(codeberg.issues('all').readBack(unmarked, 4))).toBeUndefined();
        expect(etag(repository.issues('all').readBack(unmarked, 4))).toBe('"1"');
        // A listing not held to what changed since the mark is asked with them.
        expect(etag(codeberg.pulls('all').readBack(before, 4))).toBe('"1"');
    });

    test('a first Forgejo issue poll is read whole, and marks the newest change', () => {
        const codeberg = Api.codeberg().repository('acme/app');
        const poll = codeberg.issues('all').readBack(new Cursor(), 4);
        const first =
            'https://codeberg.org/api/v1/repos/acme/app/issues?state=all&type=issues&limit=50';
        expect(poll.start().url.expose()).toBe(first);
        const made = (number: number, updated: string): string =>
            JSON.stringify({
                number,
                title: 't',
                html_url: `https://codeberg.org/acme/app/issues/${String(number)}`,
                state: 'open',
                created_at: '2025-01-01T00:00:00Z',
                updated_at: updated,
            });
        // The first page holds the issues made last; one made before them and changed since is on
        // the second.
        const second = poll.answer(
            page([made(10, '2026-01-03T00:00:00Z'), made(9, '2026-01-02T00:00:00Z')]),
        );
        expect(second.act === 'send' && second.request.url.expose()).toBe(`${first}&page=2`);
        expect(poll.answer(page([made(1, '2026-01-04T00:00:00Z')])).act).toBe('send');
        const done = poll.answer(page([]));
        expect(done.act === 'done' && done.found?.items().map((found) => found.number())).toEqual([
            10, 9, 1,
        ]);
        const cursor = done.act === 'done' ? done.found?.cursor() : undefined;
        expect(cursor?.mark).toBe(Moment.parse('2026-01-04T00:00:00Z')?.epochNanoseconds);
        expect(cursor?.seen).toEqual(['1', '10', '9']);
        // GitHub lists issues by when each last changed, so its first poll reads the first page
        // alone, whatever page it names next.
        const github = repository.issues('all').readBack(new Cursor(), 4);
        github.start();
        const once = github.answer(page([issue(3, '2026-01-03T00:00:00Z')], SECOND));
        expect(once.act).toBe('done');
    });

    test('a read of commits is cut where a commit found names a parent it did not reach', () => {
        const commit = (sha: string, parents: readonly string[]): string =>
            JSON.stringify({
                sha,
                html_url: `https://github.com/acme/app/commit/${sha}`,
                commit: { message: 'm' },
                parents: parents.map((parent) => ({ sha: parent })),
            });
        const polled = (seen: readonly string[], listed: readonly string[]) => {
            const poll = repository
                .commits()
                .readBack(new Cursor(new Validators(), undefined, seen), 4);
            poll.start();
            const done = poll.answer(
                page(listed, 'https://api.github.com/repos/acme/app/commits?page=2'),
            );
            if (done.act !== 'done' || done.found === undefined) {
                throw new Error('the page holds what was read');
            }
            return done.found;
        };
        // A merge of a branch dated before the head read: its commits are listed past the head.
        const merged = polled(['h'], [commit('m', ['h', 'f']), commit('h', ['g'])]);
        expect(merged.items().map((found) => found.sha())).toEqual(['m']);
        expect(merged.cut()).toBe(true);
        // A parent the read listed, or had read before, is reached.
        const reached = polled(
            ['h', 'g'],
            [commit('m', ['h', 'f']), commit('f', ['g']), commit('h', ['g'])],
        );
        expect(reached.cut()).toBe(false);
        expect(polled(['h'], [commit('n', ['h']), commit('h', ['g'])]).cut()).toBe(false);
        // A first read has nothing to reach.
        const first = repository.commits().readBack(new Cursor(), 4);
        first.start();
        const done = first.answer(page([commit('h', ['g'])]));
        expect(done.act === 'done' && done.found?.cut()).toBe(false);
    });

    test('a poll runs through any client', async () => {
        const poll = repository.commits().readBack(new Cursor(), 1);
        const found = await poll.run(() =>
            Promise.resolve({ status: 200, headers: [], body: '[]' }),
        );
        expect(found?.items()).toEqual([]);
        expect(found?.cut()).toBe(false);
        expect(found?.changed()).toBe(true);
    });
});

test('a listing without confidential issues asks GitLab, and is as it was elsewhere', () => {
    const gitlab = Api.gitlab().repository('acme/app');
    const asked = gitlab.issues('open').withoutConfidential().since(new Date(0)).start();
    expect(asked.url.expose()).toBe(
        'https://gitlab.com/api/v4/projects/acme%2Fapp/issues?state=opened&order_by=updated_at' +
            '&sort=desc&per_page=100&confidential=false&updated_after=1970-01-01T00:00:00Z',
    );
    for (const api of [Api.github(), Api.codeberg()]) {
        const issues = api.repository('acme/app').issues('all');
        expect(issues.withoutConfidential().start().url.expose()).toBe(issues.start().url.expose());
    }
    expect(kindOf(() => repository.pulls('all').withoutConfidential())).toBe('unsupported');
});

describe('a poll of every item listed', () => {
    const before = (): Cursor =>
        new Cursor(new Validators('"1"'), Moment.parse('2026-01-02T00:00:00Z')?.epochNanoseconds, [
            '2',
        ]);
    const pages = (): HttpResponse[] => [
        page(
            [
                issue(5, '2026-01-05T00:00:00Z'),
                JSON.stringify({
                    ...JSON.parse(issue(6, '2026-01-04T00:00:00Z')),
                    pull_request: {},
                }),
                issue(4, '2026-01-04T00:00:00Z'),
            ],
            SECOND,
        ),
        page([issue(4, '2026-01-04T00:00:00Z'), issue(2, '2026-01-02T00:00:00Z')]),
    ];

    test('hands each back judged, as often as it was listed, and reads as the poll of the fresh', () => {
        const every = repository.issues('all').readBack(before(), 4).every();
        const fresh = repository.issues('all').readBack(before(), 4);
        const asked = [every.start().url.expose()];
        expect(headerIn(fresh.start(), 'If-None-Match')?.expose()).toBe('"1"');
        const [first, second] = pages();
        if (first === undefined || second === undefined) {
            throw new Error('two pages');
        }
        const next = every.answer(first);
        expect(next.act === 'send' && next.request.url.expose()).toBe(SECOND);
        fresh.answer(first);
        const judged = every.answer(second);
        const found = fresh.answer(second);
        if (judged.act !== 'done' || judged.found === undefined) {
            throw new Error('the listing ends');
        }
        if (found.act !== 'done' || found.found === undefined) {
            throw new Error('the listing ends');
        }
        // The pull request is weighed and not handed back; the one read before is not fresh.
        expect(judged.found.items().map((one) => [one.item.number(), one.fresh])).toEqual([
            [5, true],
            [4, true],
            [4, true],
            [2, false],
        ]);
        expect(found.found.items().map((one) => one.number())).toEqual([5, 4]);
        expect(judged.found.cursor()).toEqual(found.found.cursor());
        expect([judged.found.cut(), judged.found.changed()]).toEqual([false, true]);
        expect(asked[0]).toContain('&since=2026-01-02T00:00:00Z');
    });

    test('takes the poll it came from over', () => {
        const poll = repository.issues('all').readBack(before(), 4);
        const every = poll.every();
        const taken = new TypeError('the poll was taken over by every()');
        expect(() => poll.start()).toThrow(taken);
        expect(() => poll.answer({ status: 404, headers: [], body: '{}' })).toThrow(taken);
        expect(() => poll.every()).toThrow(taken);
        every.start();
        expect(every.answer({ status: 404, headers: [], body: '{}' })).toEqual({
            act: 'done',
            found: undefined,
        });
    });

    test('refuses a 304 to a first page that was asked with no validators', () => {
        const forgejo = Api.codeberg().repository('acme/app');
        for (const poll of [
            // A first poll holds none.
            repository.issues('all').readBack(new Cursor(), 4),
            // Forgejo's issues are asked with none, whatever the cursor holds.
            forgejo.issues('all').readBack(before(), 4),
        ]) {
            const asked = poll.start().headers.map(([name]) => name);
            expect(asked).not.toContain('If-None-Match');
            const unasked = { status: 304, headers: [], body: '' };
            expect(kindOf(() => poll.answer(unasked))).toBe('answered');
        }
    });

    test('finds nothing where nothing is there, and runs through any client', async () => {
        const every = repository.issues('all').readBack(before(), 4).every();
        every.start();
        expect(every.answer({ status: 404, headers: [], body: '{}' })).toEqual({
            act: 'done',
            found: undefined,
        });
        every.start();
        const unchanged = every.answer({ status: 304, headers: [], body: '' });
        expect(unchanged.act === 'done' && unchanged.found?.changed()).toBe(false);
        const [first, second] = pages();
        const answers = [first, second];
        const run = await every.run(() => {
            const answer = answers.shift();
            if (answer === undefined) {
                throw new Error('asked for more than was answered');
            }
            return Promise.resolve(answer);
        });
        expect(run?.items().length).toBe(4);
    });

    test('a read of commits is cut by the parents of the fresh alone', () => {
        const commit = (sha: string, parents: readonly string[]): string =>
            JSON.stringify({
                sha,
                html_url: `https://github.com/acme/app/commit/${sha}`,
                commit: { message: 'm' },
                parents: parents.map((parent) => ({ sha: parent })),
            });
        const polled = (listed: readonly string[]) => {
            const poll = repository
                .commits()
                .readBack(new Cursor(new Validators(), undefined, ['h']), 4)
                .every();
            poll.start();
            const done = poll.answer(
                page(listed, 'https://api.github.com/repos/acme/app/commits?page=2'),
            );
            if (done.act !== 'done' || done.found === undefined) {
                throw new Error('the page holds what was read');
            }
            return done.found;
        };
        // The head read before names a parent the read did not reach; it was read.
        const read = polled([commit('n', ['h']), commit('h', ['g'])]);
        expect(read.items().map((one) => [one.item.sha(), one.fresh])).toEqual([
            ['n', true],
            ['h', false],
        ]);
        expect(read.cut()).toBe(false);
        expect(polled([commit('m', ['h', 'f']), commit('h', ['g'])]).cut()).toBe(true);
    });
});

/** The nanoseconds since 1970 of `at`. */
function nanos(at: string): bigint | undefined {
    return Moment.parse(at)?.epochNanoseconds;
}

describe("an owner's activity and a repository's alerts read back by a poll", () => {
    test('an activity is found by its id, though GitHub listed it late', () => {
        const event = (id: number, at: string): string =>
            JSON.stringify({ id: String(id), type: 'PushEvent', created_at: at });
        const before = new Cursor(new Validators('"1"'), undefined, ['10', '9']);
        const listing = Api.github().organization('acme').activity();
        const poll = listing.readBack(before, 4);
        const first = poll.start();
        expect(first.url.expose()).toBe('https://api.github.com/orgs/acme/events?per_page=100');
        expect(headerIn(first, 'If-None-Match')?.expose()).toBe('"1"');
        // Event 11 was made before the events read around it, and is found by its id all the same.
        const listed = [
            event(12, '2026-01-05T00:00:00Z'),
            event(10, '2026-01-04T00:00:00Z'),
            event(11, '2026-01-01T00:00:00Z'),
            event(9, '2026-01-03T00:00:00Z'),
        ];
        const step = poll.answer({
            status: 200,
            headers: [['ETag', '"2"']],
            body: `[${listed.join(',')}]`,
        });
        if (step.act !== 'done' || step.found === undefined) {
            throw new Error('the read stops at a page with an event read before');
        }
        expect(step.found.items().map((found: Activity) => found.id())).toEqual([12, 11]);
        expect(step.found.cursor().mark).toBeUndefined();
        expect(step.found.cursor().seen).toEqual(['12', '10', '11', '9']);
        // The poll pages through a listing of its own: the caller's is not moved.
        expect(listing.start().url.expose()).toBe(first.url.expose());
    });

    test("GitHub is asked for a tool's alerts by when each last changed", () => {
        const alert = (number: number, updated: string): string =>
            JSON.stringify({
                number,
                state: 'open',
                html_url: `https://github.com/acme/app/security/code-scanning/${String(number)}`,
                created_at: '2026-01-01T00:00:00Z',
                updated_at: updated,
            });
        const before = new Cursor(new Validators('"1"'), nanos('2026-01-03T00:00:00Z'), ['3']);
        const listing = repository.alerts('all', 'code_scanning');
        const poll = listing.readBack(before, 4);
        const first = poll.start();
        expect(first.url.expose()).toBe(
            'https://api.github.com/repos/acme/app/code-scanning/alerts?per_page=100&sort=updated&direction=desc',
        );
        expect(headerIn(first, 'If-None-Match')).toBeDefined();
        // A listing read whole asks in the order GitHub lists alerts unless asked.
        expect(listing.start().url.expose()).not.toContain('sort=');
        const listed = [
            alert(5, '2026-01-05T00:00:00Z'),
            alert(3, '2026-01-03T00:00:00Z'),
            alert(2, '2026-01-02T00:00:00Z'),
        ];
        const step = poll.answer({ status: 200, headers: [], body: `[${listed.join(',')}]` });
        if (step.act !== 'done' || step.found === undefined) {
            throw new Error('the read stops at an alert read before');
        }
        expect(step.found.items().map((found: Alert) => found.number())).toEqual([5]);
        expect(step.found.cursor().mark).toBe(nanos('2026-01-05T00:00:00Z'));
        expect(step.found.cursor().seen).toEqual(['5', '3', '2']);
    });

    test("GitLab's vulnerabilities are read whole by their cursors, with no validators", () => {
        const node = (number: number, updated: string): unknown => ({
            id: `gid://gitlab/Vulnerability/${String(number)}`,
            state: 'DETECTED',
            detectedAt: '2026-01-01T00:00:00Z',
            updatedAt: updated,
            webUrl: `https://gitlab.com/acme/app/-/security/vulnerabilities/${String(number)}`,
        });
        const answer = (nodes: readonly unknown[], next?: string): HttpResponse => ({
            status: 200,
            headers: [],
            body: JSON.stringify({
                data: {
                    project: {
                        vulnerabilities: {
                            nodes,
                            pageInfo: { hasNextPage: next !== undefined, endCursor: next ?? null },
                        },
                    },
                },
            }),
        });
        const after = (asked: HttpRequest): unknown => {
            const body = typeof asked.body === 'string' ? asked.body : '{}';
            return (JSON.parse(body) as { variables?: { after?: unknown } }).variables?.after;
        };
        const gitlab = Api.gitlab().repository('acme/app');
        const before = new Cursor(new Validators('"1"'), nanos('2026-01-03T00:00:00Z'), ['3']);
        const poll = gitlab.alerts('all').readBack(before, 4);
        const first = poll.start();
        expect([first.method, first.url.expose()]).toEqual([
            'POST',
            'https://gitlab.com/api/graphql',
        ]);
        expect(headerIn(first, 'If-None-Match')).toBeUndefined();
        expect(after(first)).toBeNull();
        // Vulnerability 1 was detected long ago and changed since: GitLab lists it past those the
        // poll before had read, and the read whole finds it.
        const next = poll.answer(
            answer([node(5, '2026-01-05T00:00:00Z'), node(3, '2026-01-03T00:00:00Z')], 'a'),
        );
        if (next.act !== 'send') {
            throw new Error('a read whole reads on past what was read');
        }
        expect(after(next.request)).toBe('a');
        const step = poll.answer(
            answer([node(2, '2026-01-02T00:00:00Z'), node(1, '2026-01-04T00:00:00Z')]),
        );
        if (step.act !== 'done' || step.found === undefined) {
            throw new Error('the listing ends');
        }
        expect(step.found.items().map((found: Alert) => found.number())).toEqual([5, 1]);
        expect(step.found.cut()).toBe(false);
        expect(step.found.cursor().mark).toBe(nanos('2026-01-05T00:00:00Z'));
        // A project GitLab names no vulnerabilities of finds nothing.
        const unlisted = gitlab.alerts('all').readBack(new Cursor(), 4);
        unlisted.start();
        const none = unlisted.answer({
            status: 200,
            headers: [],
            body: '{"data": {"project": null}}',
        });
        expect(none).toEqual({ act: 'done', found: undefined });
    });
});

describe("a GitHub package's versions", () => {
    const first = 'https://api.github.com/orgs/acme/packages/container/app/versions?per_page=100';
    const versions = () => Api.github().organization('acme').packageVersions('container', 'app');
    const before = () =>
        new Cursor(new Validators('"1"'), Moment.parse('2026-01-02T00:00:00Z')?.epochNanoseconds, [
            '2',
        ]);
    const listed = (...ids: number[]) =>
        page(
            ids.map((id) =>
                JSON.stringify({
                    id,
                    name: `v${String(id)}`,
                    created_at: `2026-01-0${String(id)}T00:00:00Z`,
                }),
            ),
            `${first}&page=2`,
        );

    test('are read to the last poll where the caller says they are the newest first', () => {
        const poll = versions().newestFirst().readBack(before(), 4);
        const asked = poll.start();
        expect(headerIn(asked, 'If-None-Match')?.expose()).toBe('"1"');
        const step = poll.answer(listed(3, 2));
        const found = step.act === 'done' ? step.found : undefined;
        expect(found?.items().map((one) => one.id())).toEqual([3]);
        expect(found?.cut()).toBe(false);
    });

    test('are read whole, with no validators, where no order is said', () => {
        const list = versions();
        list.newestFirst();
        const poll = list.readBack(before(), 4);
        expect(headerIn(poll.start(), 'If-None-Match')).toBeUndefined();
        const step = poll.answer(listed(3, 2));
        expect(step.act === 'send' && step.request.url.expose()).toBe(`${first}&page=2`);
    });
});
