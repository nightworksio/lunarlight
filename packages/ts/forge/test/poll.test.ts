import { describe, expect, test } from 'vitest';

import { Api, Cursor, type HttpResponse, Issue, Validators } from '../src/index.ts';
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
    test('only a listing of issues, pull requests, commits or releases is polled', () => {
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
