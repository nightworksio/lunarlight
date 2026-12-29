// When a page is full and a listing whole: by the size its own URL asks for, and by the count the
// forge gives beside its pages.
import type { HttpResponse } from '@nightworksio/lunarlight-http';
import { expect, test } from 'vitest';

import { driven } from '../../tools/flows.ts';
import { Api, Limits, Listing } from '../src/index.ts';
import { items, members, needed, root } from '../src/read.ts';

/** A page that lists `count` items beside `said`, with `headers`. */
function page(count: number, said: object = {}, headers: [string, string][] = []): HttpResponse {
    const listed = Array.from({ length: count }, (_, at) => at);
    return { status: 200, headers, body: JSON.stringify({ ...said, items: listed }) };
}

/** The listing of `query` below `api`, of what a page holds as its `items`. */
function listing(query: string, api = Api.github()): Listing<string> {
    return new Listing(api, `${api.base()}/x${query}`, (_, body) => {
        const listed = items(needed(members(root(body)), 'items'));
        return [listed.map(() => 'x'), listed.length];
    });
}

/** How many `read` finds over `pages`, whether that is whole, and the total, or where it asks on. */
function over(read: Listing<string>, ...pages: HttpResponse[]): unknown {
    const { came, sent } = driven(read, pages[Symbol.iterator]());
    if (came === undefined) {
        return sent.at(-1)?.url.expose();
    }
    if ('failed' in came || came.found === undefined) {
        throw new Error('the listing is there');
    }
    return [came.found.items().length, came.found.whole(), came.found.total()];
}

test('a full page is told by the size the listing asked for', () => {
    // Fewer than the limits ask of a page, and as many as this one asks.
    const second = 'https://api.github.com/x?q=a&per_page=2&s=b&page=2';
    expect(over(listing('?q=a&per_page=2&s=b'), page(2))).toBe(second);
    expect(over(listing('?per_page=3'), page(2))).toEqual([2, true, undefined]);
    // One that names no size may be cut at any.
    expect(over(listing('?q=a'), page(1))).toBe('https://api.github.com/x?q=a&page=2');
    expect(over(listing('?q=a'), page(0))).toEqual([0, true, undefined]);
    const forgejo = listing('?limit=9', Api.codeberg());
    expect(over(forgejo, page(1))).toBe('https://codeberg.org/api/v1/x?limit=9&page=2');
    const sizes = ['?per_page=30', '?limit=30', ''].map((query) => listing(query).pageSize());
    expect(sizes).toEqual([30, 100, 100]);
    expect([forgejo.pageSize(), forgejo.full(0), forgejo.full(1)]).toEqual([9, false, true]);
});

test('a listing is whole where the forge counts no more than its pages listed', () => {
    const counted = (total: unknown) =>
        over(listing('?per_page=2'), page(2, { total_count: total }), page(1, { total_count: 9 }));
    expect(counted(3)).toEqual([3, true, 3]);
    expect(counted(4)).toEqual([3, false, 4]);
    expect(counted(2)).toEqual([3, true, 2]);
    for (const unread of [null, '3', -1, 2 ** 53]) {
        expect(counted(unread)).toEqual([3, true, undefined]);
    }
});

test('a listing read again counts its items from the first', () => {
    const read = listing('?per_page=2');
    expect(over(read, page(1, { total_count: 2 }))).toEqual([1, false, 2]);
    expect(over(read, page(1, { total_count: 2 }))).toEqual([1, false, 2]);
});

test("a listing paged by number is counted by its forge's own header", () => {
    const by = (api: Api, name: string) =>
        over(listing('?per_page=9&limit=9', api), page(0, {}, [[name, '4']]));
    expect(by(Api.gitlab(), 'X-Total')).toEqual([0, false, 4]);
    expect(by(Api.codeberg(), 'X-Total-Count')).toEqual([0, false, 4]);
    for (const [api, name] of [
        [Api.github(), 'X-Total'],
        [Api.github(), 'X-Total-Count'],
        [Api.gitlab(), 'X-Total-Count'],
        [Api.codeberg(), 'X-Total'],
    ] as const) {
        expect(by(api, name)).toEqual([0, true, undefined]);
    }
});

test('a listing the forge ends at a number is not whole where its pages reach it', () => {
    const ending = listing('?per_page=9').endingAt(3);
    expect(over(ending, page(2))).toEqual([2, true, undefined]);
    expect(over(ending, page(3))).toEqual([3, false, undefined]);
    // Whatever is asked of it besides.
    expect(over(ending.asking('a', 'b'), page(3))).toEqual([3, false, undefined]);
});

test('a listing asked again is whole by the count and all its pages', () => {
    const api = Api.github().limits(new Limits().page(1));
    const again = (total: number) => {
        const pages = [page(1, { total_count: total }), page(1), page(0)];
        const relisting = listing('?per_page=1', api).relisted([]);
        const { came } = driven(relisting, pages[Symbol.iterator]());
        if (came === undefined || 'failed' in came || typeof came.found !== 'object') {
            throw new Error('the listing is there');
        }
        return [came.found.listed.items().length, came.found.listed.whole()];
    };
    expect([again(2), again(3)]).toEqual([
        [2, true],
        [2, false],
    ]);
});

test('a page of more items than the most is taken one past the most, and is not whole', () => {
    const api = Api.github().limits(new Limits().items(2));
    // Far more than the engine takes as the arguments of one call.
    expect(over(listing('?per_page=500000', api), page(200_000))).toEqual([2, false, undefined]);
    expect(over(listing('?per_page=9', api), page(2))).toEqual([2, true, undefined]);
    const second = listing('?per_page=1', api);
    expect(over(second, page(1), page(1), page(1))).toEqual([2, false, undefined]);
});
