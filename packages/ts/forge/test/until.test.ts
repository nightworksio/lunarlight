// A listing read until the caller's rule stops it: what the rule is handed, and how the read ended.
import type { HttpResponse } from '@nightworksio/lunarlight-http';
import { expect, test } from 'vitest';

import { driven } from '../../tools/flows.ts';
import { Api, type Go, Limits, Listing, type Release, Sought, type Until } from '../src/index.ts';
import { items, members, needed, root } from '../src/read.ts';

/** A page of releases, linked to the page numbered `next` where there is one. */
function page(
    tags: readonly string[],
    next?: number,
    base = 'https://api.github.com',
): HttpResponse {
    const link = `<${base}/repos/a/b/releases?page=${String(next)}>; rel="next"`;
    const body = JSON.stringify(
        tags.map((tag) => ({ tag_name: tag, html_url: `https://github.com/a/b/releases/${tag}` })),
    );
    return { status: 200, headers: next === undefined ? [] : [['Link', link]], body };
}

/** The releases of `a/b` on GitHub, within `limits`. */
function releases(limits = new Limits()): Listing<Release> {
    return Api.github().limits(limits).repository('a/b').releases();
}

/** What `read` finds over `pages`: the tags, whole, stopped and cut, and the URLs it asked. */
function over(read: Until<Release>, ...pages: HttpResponse[]): unknown {
    const { came, sent } = driven(read, pages[Symbol.iterator]());
    if (came === undefined) {
        throw new Error('the read asked for more pages than were given');
    }
    if ('failed' in came) {
        throw came.failed;
    }
    const urls = sent.map((request) => request.url.expose());
    const found = came.found;
    if (found === undefined) {
        return [undefined, urls];
    }
    const tags = found.items().map((release) => release.tag());
    return [tags, found.whole(), found.stopped(), found.cut(), urls];
}

const on = (): Go => 'on';
const stop = (): Go => 'stop';

test("the rule is handed each page's items in turn, and stops the read", () => {
    const handed: string[][] = [];
    const read = releases().until(5, (items) => {
        const tags = items.map((release) => release.tag());
        handed.push(tags);
        return tags.includes('v2') ? 'stop' : 'on';
    });
    expect(over(read, page(['v4', 'v3'], 2), page(['v2'], 3), page(['v1']))).toEqual([
        ['v4', 'v3', 'v2'],
        false,
        true,
        false,
        [
            'https://api.github.com/repos/a/b/releases?per_page=100',
            'https://api.github.com/repos/a/b/releases?page=2',
        ],
    ]);
    expect(handed).toEqual([['v4', 'v3'], ['v2']]);
});

test('a rule that goes on reads the listing whole', () => {
    const found = over(releases().until(5, on), page(['v2'], 2), page(['v1'])) as unknown[];
    expect(found.slice(0, 4)).toEqual([['v2', 'v1'], true, false, false]);
});

test('a rule that stops at the last page has read it whole', () => {
    const found = over(releases().until(5, stop), page(['v1'])) as unknown[];
    expect(found.slice(0, 4)).toEqual([['v1'], true, true, false]);
});

test('the read is cut at the most pages before the rule stops it, and not where it stops there', () => {
    const cut = over(releases().until(2, on), page(['v3'], 2), page(['v2'], 3)) as unknown[];
    expect(cut.slice(0, 4)).toEqual([['v3', 'v2'], false, false, true]);
    const stopped = over(releases().until(1, stop), page(['v3'], 2)) as unknown[];
    expect(stopped.slice(0, 4)).toEqual([['v3'], false, true, false]);
});

test('none of most pages reads the first, and a count that is none is refused', () => {
    const found = over(releases().until(0, on), page(['v3'], 2)) as unknown[];
    expect(found.slice(0, 4)).toEqual([['v3'], false, false, true]);
    for (const most of [-1, 1.5, Number.NaN, 2 ** 53]) {
        expect(() => releases().until(most, on)).toThrow(
            new RangeError('the most pages are a whole number of none or more'),
        );
    }
});

test("the API's most items and pages do not bound it", () => {
    const read = releases(new Limits().items(1).pages(1)).until(3, on);
    const found = over(read, page(['v3', 'v2'], 2), page(['v1'])) as unknown[];
    expect(found.slice(0, 4)).toEqual([['v3', 'v2', 'v1'], true, false, false]);
});

test('a next page outside the API cuts the read where the limits stop there', () => {
    const outside = page(['v2'], 2, 'https://elsewhere.example');
    const limits = new Limits().stopOutside();
    const cut = over(releases(limits).until(5, on), outside) as unknown[];
    expect(cut.slice(0, 4)).toEqual([['v2'], false, false, true]);
    const stopped = over(releases(limits).until(5, stop), outside) as unknown[];
    expect(stopped.slice(0, 4)).toEqual([['v2'], false, true, false]);
    expect(() => over(releases().until(5, stop), outside)).toThrow(
        expect.objectContaining({ kind: 'elsewhere' }),
    );
});

test('a repository not there finds nothing, and hands the rule nothing', () => {
    let handed = 0;
    const read = releases().until(5, () => {
        handed++;
        return 'on';
    });
    const found = over(read, { status: 404, headers: [], body: '{}' }) as unknown[];
    expect(found[0]).toBeUndefined();
    expect(handed).toBe(0);
});

test('a read begun again holds nothing of the one before', () => {
    const read = releases().until(5, on);
    read.start();
    expect(read.answer(page(['v1'], 2)).act).toBe('send');
    expect(() => read.answer({ status: 500, headers: [], body: '{}' })).toThrow();
    read.start();
    const again = read.answer(page(['v2']));
    if (again.act !== 'done' || again.found === undefined) {
        throw new Error('the read asks for more');
    }
    expect(again.found.items().map((release) => release.tag())).toEqual(['v2']);
    expect(again.found.whole()).toBe(true);
});

test('the listing it reads is a copy, which the caller may page through at once', () => {
    const listing = releases();
    const read = listing.until(5, on);
    read.start();
    expect(listing.start().url.expose()).toBe(
        'https://api.github.com/repos/a/b/releases?per_page=100',
    );
    expect(read.answer(page(['v1'])).act).toBe('done');
});

test('it keeps the count its first page says, and runs with a function that sends', async () => {
    const counted = new Listing(
        Api.codeberg(),
        'https://codeberg.org/api/v1/x?limit=2',
        (_, body) => {
            const listed = items(needed(members(root(body)), 'items'));
            return [listed.map(() => 'x'), listed.length];
        },
    );
    const answers: HttpResponse[] = [
        { status: 200, headers: [['X-Total-Count', '2']], body: '{"items":[1,2]}' },
        { status: 200, headers: [], body: '{"items":[]}' },
    ];
    let at = 0;
    const found = await counted.until(4, on).run(() => {
        const answer = answers[at++];
        if (answer === undefined) {
            throw new Error('asked for more');
        }
        return Promise.resolve(answer);
    });
    expect(found).toBeInstanceOf(Sought);
    expect([found?.items().length, found?.total(), found?.whole()]).toEqual([2, 2, true]);
});
