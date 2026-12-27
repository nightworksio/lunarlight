import { inspect } from 'node:util';

import { SecretText } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import {
    type After,
    Cursor,
    type HttpRequest,
    type HttpResponse,
    ReadBack,
    Stamped,
    Validators,
    httpRequest,
    timestamp,
} from '../src/index.ts';

function at(text: string): bigint {
    const read = timestamp(text);
    if (read === undefined) {
        throw new TypeError(`${text} is no time`);
    }
    return read;
}

/** An answer of `status` with `headers`, whose body the tests never read. */
const answer = (
    status: number,
    headers: readonly (readonly [string, string])[] = [],
): HttpResponse => ({
    status,
    headers,
    body: '',
});

const ok = (): HttpResponse => answer(200);

/** The items a page lists, each dated by one of `times` and named by it. */
const listing = (...times: string[]): Stamped[] => times.map((time) => Stamped.written(time, time));

/** A cursor whose poll read up to `mark`, the item at it named by it, as `listing` names one. */
const marked = (mark: string): Cursor => new Cursor(new Validators(), at(mark), [mark]);

const request = (): HttpRequest =>
    httpRequest({ method: 'GET', url: SecretText.of('https://api.example/items') });

const sent = (asked: HttpRequest): string[][] =>
    asked.headers.map(([name, value]) => [name, value.expose()]);

/** The read `cursor` makes of `pages`, each the items listed and the page after it, up to `most`. */
function readThrough(
    cursor: Cursor,
    most: number,
    pages: readonly (readonly [Stamped[], After<number>])[],
): ReadBack {
    const read = new ReadBack(cursor, most);
    let next: number | undefined = 0;
    while (next !== undefined) {
        const [items, after]: readonly [Stamped[], After<number>] = pages[next] ?? [[], 'end'];
        if (!read.page(ok(), items)) {
            break;
        }
        next = read.onward(after);
    }
    return read;
}

test("an answer's validators are its ETag and its Last-Modified, and ask for what changed", () => {
    const read = Validators.of(
        answer(200, [
            ['ETag', '"1"'],
            ['Last-Modified', 'Tue, 30 Jun 2026 10:52:46 GMT'],
        ]),
    );
    expect(read.etag).toBe('"1"');
    expect(read.lastModified).toBe('Tue, 30 Jun 2026 10:52:46 GMT');
    expect(sent(read.asked(request()))).toEqual([
        ['If-None-Match', '"1"'],
        ['If-Modified-Since', 'Tue, 30 Jun 2026 10:52:46 GMT'],
    ]);
    expect(Validators.of(ok())).toEqual(new Validators());
    expect(sent(new Validators().asked(request()))).toEqual([]);
    expect(sent(new Validators(undefined, 'then').asked(request()))).toEqual([
        ['If-Modified-Since', 'then'],
    ]);
});

test('a validator a request cannot carry back is not kept', () => {
    const read = Validators.of(
        answer(200, [
            ['ETag', '"café"'],
            ['Last-Modified', 'Tue \u0001'],
        ]),
    );
    expect(read).toEqual(new Validators());
    // Given again from what a caller stored, each is held to the same rule, and the one a header
    // can carry is kept beside it.
    const modified = 'Tue, 30 Jun 2026 10:52:46 GMT';
    const stored = new Validators('"café"', modified);
    expect(stored).toEqual(new Validators(undefined, modified));
    expect(stored.etag).toBeUndefined();
    expect(sent(stored.asked(request()))).toEqual([['If-Modified-Since', modified]]);
    const unmodified = new Validators('"1"', 'Tue \u0001');
    expect(unmodified.lastModified).toBeUndefined();
    expect(sent(unmodified.asked(request()))).toEqual([['If-None-Match', '"1"']]);
    expect(sent(new Validators('"a"\r', '\u007f').asked(request()))).toEqual([]);
});

test('an item is dated where its time reads and weighed by its id where it does not', () => {
    const dated = Stamped.written('7', '2026-01-03T00:00:00Z');
    expect(dated.id).toBe('7');
    expect(dated.at).toBe(at('2026-01-03T00:00:00Z'));
    expect(Stamped.written('7', 'not a time').at).toBeUndefined();
});

test('a cursor knows an item older than its mark, one at it by its id, and else one whose id it has seen', () => {
    const cursor = new Cursor(new Validators(), at('2026-01-02T00:00:00Z'), ['seen']);
    // An item made in the second of the last one read is told from it by its id.
    expect(cursor.knows(Stamped.written('new', '2026-01-02T00:00:00Z'))).toBe(false);
    expect(cursor.knows(Stamped.written('seen', '2026-01-02T00:00:00Z'))).toBe(true);
    expect(cursor.knows(Stamped.written('new', '2026-01-01T00:00:00Z'))).toBe(true);
    expect(cursor.knows(Stamped.written('seen', '2026-01-03T00:00:00Z'))).toBe(false);
    expect(cursor.knows(new Stamped('seen', undefined))).toBe(true);
    expect(cursor.knows(new Stamped('new', undefined))).toBe(false);
    const unmarked = new Cursor(new Validators(), undefined, ['seen']);
    expect(unmarked.knows(Stamped.written('seen', '2026-01-03T00:00:00Z'))).toBe(true);
    expect(unmarked.knows(Stamped.written('new', '2020-01-01T00:00:00Z'))).toBe(false);
});

test('a cursor reads back where it has a mark or has seen an id', () => {
    expect(new Cursor().readsBack()).toBe(false);
    expect(marked('2026-01-01T00:00:00Z').readsBack()).toBe(true);
    expect(new Cursor(new Validators(), undefined, ['a']).readsBack()).toBe(true);
    const cursor = new Cursor(new Validators('"e"', 'then'), at('2026-01-01T00:00:00Z'), ['a']);
    expect(sent(new ReadBack(cursor, 4).asked(request()))).toEqual([
        ['If-None-Match', '"e"'],
        ['If-Modified-Since', 'then'],
    ]);
});

test('a first poll reads the first page alone and dates it', () => {
    const read = readThrough(new Cursor(), 4, [[listing('2026-01-03T00:00:00Z'), { page: 1 }]]);
    expect(read.pages).toBe(1);
    expect(read.newest).toBe(at('2026-01-03T00:00:00Z'));
    expect(read.cut).toBe(false);
    expect(read.changed).toBe(true);
    const cursor = read.cursor(500);
    expect(cursor.mark).toBe(at('2026-01-03T00:00:00Z'));
    expect(cursor.seen).toEqual(['2026-01-03T00:00:00Z']);
});

test('a poll reads back until a page holds what the poll before had read', () => {
    const read = readThrough(marked('2026-01-01T00:00:00Z'), 4, [
        [listing('2026-01-06T00:00:00Z', '2026-01-05T00:00:00Z'), { page: 1 }],
        [listing('2026-01-04T00:00:00Z', '2026-01-03T00:00:00Z'), { page: 2 }],
        [listing('2026-01-02T00:00:00Z', '2026-01-01T00:00:00Z'), { page: 3 }],
        [listing('2025-12-31T00:00:00Z'), 'end'],
    ]);
    expect(read.pages).toBe(3);
    expect(read.newest).toBe(at('2026-01-06T00:00:00Z'));
    expect(read.cut).toBe(false);
});

test('a poll reading back stops at its most pages and is cut, and reads one where asked for none', () => {
    const pages = [
        [listing('2026-01-05T00:00:00Z'), { page: 1 }],
        [listing('2026-01-04T00:00:00Z'), { page: 2 }],
        [listing('2026-01-03T00:00:00Z'), { page: 3 }],
    ] as const;
    const read = readThrough(marked('2026-01-01T00:00:00Z'), 2, pages);
    expect(read.pages).toBe(2);
    expect(read.cut).toBe(true);
    const one = readThrough(marked('2026-01-01T00:00:00Z'), 0, pages);
    expect(one.pages).toBe(1);
    expect(one.cut).toBe(true);
});

test('a next page the caller does not follow cuts the read, and a listing that ends does not', () => {
    const first = listing('2026-01-05T00:00:00Z');
    const unfollowed = readThrough(marked('2026-01-01T00:00:00Z'), 4, [[first, 'unfollowed']]);
    expect(unfollowed.pages).toBe(1);
    expect(unfollowed.cut).toBe(true);
    const ended = readThrough(marked('2026-01-01T00:00:00Z'), 4, [[first, 'end']]);
    expect(ended.pages).toBe(1);
    expect(ended.cut).toBe(false);
});

test('a page that holds what was read names no next page, and a page asked for is asked once', () => {
    const reached = new ReadBack(marked('2026-01-02T00:00:00Z'), 4);
    expect(reached.page(ok(), listing('2026-01-01T00:00:00Z'))).toBe(false);
    expect(reached.onward({ page: 1 })).toBeUndefined();
    expect(reached.cut).toBe(false);
    const read = new ReadBack(marked('2026-01-01T00:00:00Z'), 4);
    expect(read.page(ok(), listing('2026-01-02T00:00:00Z'))).toBe(true);
    expect(read.onward({ page: 1 })).toBe(1);
    expect(read.onward({ page: 2 })).toBeUndefined();
});

test('a later page that is no success cuts the read and keeps the cursor', () => {
    const before = marked('2026-01-01T00:00:00Z');
    const read = new ReadBack(before, 4);
    expect(read.page(answer(200, [['ETag', '"2"']]), listing('2026-01-05T00:00:00Z'))).toBe(true);
    expect(read.page(answer(502), listing('2026-01-09T00:00:00Z'))).toBe(false);
    expect(read.onward({ page: 2 })).toBeUndefined();
    expect(read.pages).toBe(2);
    expect(read.cut).toBe(true);
    expect(read.changed).toBe(true);
    expect(read.newest).toBe(at('2026-01-05T00:00:00Z'));
    // The first page's validators would answer the next poll that nothing changed, and its time
    // would pass for what the failed page held.
    expect(read.cursor(500)).toBe(before);
    const later = new ReadBack(before, 4);
    expect(later.page(ok(), listing('2026-01-05T00:00:00Z'))).toBe(true);
    expect(later.page(answer(304), [])).toBe(false);
    expect(later.changed).toBe(true);
    expect(later.cut).toBe(true);
    expect(later.cursor(500)).toBe(before);
});

test("a new item at the mark's time is read, and the ids at the newest time are kept first", () => {
    const read = new ReadBack(new Cursor(new Validators(), at('2026-01-03T00:00:00Z'), ['a']), 4);
    // Made in the second of `a`, after it was read.
    expect(read.page(ok(), [Stamped.written('b', '2026-01-03T00:00:00Z')])).toBe(true);
    expect(read.onward({ page: 1 })).toBe(1);
    const items = [
        Stamped.written('z', '2026-01-02T00:00:00Z'),
        Stamped.written('a', '2026-01-03T00:00:00Z'),
        new Stamped('u', undefined),
    ];
    expect(read.page(ok(), items)).toBe(false);
    expect(read.cut).toBe(false);
    expect(read.cursor(500).mark).toBe(at('2026-01-03T00:00:00Z'));
    expect(read.cursor(500).seen).toEqual(['b', 'a', 'z', 'u']);
    // Those at the newest time are kept whatever is remembered.
    expect(read.cursor(1).seen).toEqual(['b', 'a']);
    expect(read.cursor(3).seen).toEqual(['b', 'a', 'z']);
    // A newer item starts them over, and an older one after it is not among them.
    const newer = new ReadBack(new Cursor(), 4);
    const listed = [
        Stamped.written('x', '2026-01-03T00:00:00Z'),
        Stamped.written('y', '2026-01-04T00:00:00Z'),
        Stamped.written('w', '2026-01-02T00:00:00Z'),
        Stamped.written('x', '2026-01-04T00:00:00Z'),
    ];
    expect(newer.page(ok(), listed)).toBe(false);
    expect(newer.cursor(0).seen).toEqual(['y', 'x']);
});

test('a number that is no count is refused, as the Rust crate cannot be given one', () => {
    for (const count of [-1, 0.5, Number.NaN, Number.POSITIVE_INFINITY]) {
        expect(() => new ReadBack(new Cursor(), count)).toThrow(
            new RangeError(`the most pages is a count, not ${String(count)}`),
        );
        expect(() => new ReadBack(new Cursor(), 4).cursor(count)).toThrow(
            new RangeError(`the number of ids remembered is a count, not ${String(count)}`),
        );
    }
    expect(new ReadBack(new Cursor(), 0).cursor(0).seen).toEqual([]);
});

test('a first page that answers that nothing changed, or is no listing, keeps the cursor', () => {
    const before = new Cursor(new Validators('"e"'), at('2026-01-01T00:00:00Z'), ['a']);
    const unchanged = new ReadBack(before, 4);
    expect(unchanged.page(answer(304, [['ETag', '"f"']]), [])).toBe(false);
    expect(unchanged.changed).toBe(false);
    expect(unchanged.pages).toBe(1);
    expect(unchanged.newest).toBeUndefined();
    expect(unchanged.cursor(500)).toEqual(before);
    const refused = new ReadBack(before, 4);
    expect(refused.page(answer(500, [['ETag', '"f"']]), [])).toBe(false);
    expect(refused.changed).toBe(true);
    expect(refused.page(ok(), listing('2026-01-05T00:00:00Z'))).toBe(true);
    expect(refused.cursor(500)).toEqual(before);
});

test('an advanced cursor keeps the ids newest first, once each, with the first page’s validators', () => {
    const before = new Cursor(new Validators('old'), at('2026-01-01T00:00:00Z'), ['b', 'a']);
    const read = new ReadBack(before, 4);
    const first = answer(200, [
        ['ETag', 'new'],
        ['Last-Modified', 'then'],
    ]);
    const items = [
        Stamped.written('d', '2026-01-04T00:00:00Z'),
        Stamped.written('c', '2026-01-03T00:00:00Z'),
    ];
    expect(read.page(first, items)).toBe(true);
    expect(read.onward({ page: 'second' })).toBe('second');
    const second = [
        Stamped.written('c', '2026-01-03T00:00:00Z'),
        Stamped.written('b', '2026-01-01T00:00:00Z'),
    ];
    expect(read.page(answer(200, [['ETag', 'later']]), second)).toBe(false);
    const cursor = read.cursor(500);
    expect(cursor.validators).toEqual(new Validators('new', 'then'));
    expect(cursor.mark).toBe(at('2026-01-04T00:00:00Z'));
    expect(cursor.seen).toEqual(['d', 'c', 'b', 'a']);
    expect(read.cursor(3).seen).toEqual(['d', 'c', 'b']);
});

test('a listing whose items say no time keeps its mark and reads back by its ids', () => {
    const before = new Cursor(new Validators(), at('2026-01-01T00:00:00Z'), ['v1']);
    const read = new ReadBack(before, 4);
    expect(read.page(ok(), [new Stamped('v3', undefined)])).toBe(true);
    expect(read.onward({ page: 1 })).toBe(1);
    expect(read.page(ok(), [new Stamped('v2', undefined), new Stamped('v1', undefined)])).toBe(
        false,
    );
    const cursor = read.cursor(500);
    expect(cursor.mark).toBe(at('2026-01-01T00:00:00Z'));
    expect(cursor.seen).toEqual(['v3', 'v2', 'v1']);
});

test('a mark follows the newest item read, even where it is older than the last', () => {
    const read = new ReadBack(marked('2026-01-05T00:00:00Z'), 4);
    expect(read.page(ok(), listing('2026-01-03T00:00:00Z', '2026-01-02T00:00:00Z'))).toBe(false);
    expect(read.cursor(500).mark).toBe(at('2026-01-03T00:00:00Z'));
});

test('the newest item is found wherever a page lists it, and nothing is asked before a page', () => {
    const read = new ReadBack(marked('2026-01-01T00:00:00Z'), 4);
    expect(read.onward({ page: 1 })).toBeUndefined();
    expect(read.page(ok(), listing('2026-01-03T00:00:00Z', '2026-01-05T00:00:00Z'))).toBe(true);
    expect(read.newest).toBe(at('2026-01-05T00:00:00Z'));
});

test('what the inspector prints of a cursor, a stamped item and a read shows no id', () => {
    const link = 'https://notes.example/post?token=hush';
    const cursor = new Cursor(new Validators('"v1"'), 5n, [link, 'b']);
    expect(inspect(cursor, { breakLength: Infinity })).toBe(
        'Cursor { validators: Validators { etag: \'"v1"\', lastModified: undefined }, mark: 5n, seen: 2 }',
    );
    const read = new ReadBack(cursor, 4);
    const stamped = new Stamped(link, 5n);
    expect(inspect(stamped)).toBe('Stamped { at: 5n }');
    expect(inspect([stamped, new Stamped(link, undefined)], { depth: 9 })).not.toContain('hush');
    read.page(ok(), [Stamped.written(link, '2026-01-02T00:00:00Z')]);
    expect(inspect(read, { depth: 9 })).not.toContain('hush');
});

test('an item is fresh where the poll before had not read it, and once', () => {
    const read = new ReadBack(marked('2026-01-02T00:00:00Z'), 4);
    const fresh = Stamped.written('n', '2026-01-03T00:00:00Z');
    const old = Stamped.written('o', '2026-01-01T00:00:00Z');
    read.page(ok(), [fresh, old]);
    expect([read.fresh(fresh), read.fresh(fresh), read.fresh(old)]).toEqual([true, false, false]);
    expect([read.listed('n'), read.listed('o'), read.listed('x')]).toEqual([true, true, false]);
});

test('a whole read of dated items reads past a page that holds what was read, and is cut at the most pages', () => {
    const first = listing('2026-01-02T00:00:00Z');
    const second = listing('2026-01-03T00:00:00Z');
    const stops = new ReadBack(marked('2026-01-02T00:00:00Z'), 4);
    expect(stops.page(ok(), first)).toBe(false);
    const read = ReadBack.whole(marked('2026-01-02T00:00:00Z'), 4);
    expect(read.page(ok(), first)).toBe(true);
    expect(read.onward({ page: 1 })).toBe(1);
    expect(read.page(ok(), second)).toBe(true);
    expect(read.onward('end')).toBeUndefined();
    expect(read.cut).toBe(false);
    const most = ReadBack.whole(marked('2026-01-02T00:00:00Z'), 1);
    expect(most.page(ok(), first)).toBe(true);
    expect(most.onward({ page: 1 })).toBeUndefined();
    expect(most.cut).toBe(true);
});

test('a whole read reads past an id seen and asks with no validators', () => {
    const before = new Cursor(new Validators('"1"', 'then'), undefined, ['v1']);
    const read = ReadBack.whole(before, 2);
    expect(sent(read.asked(request()))).toEqual([]);
    // Tags listed by name: the one made since sorts behind one seen.
    const first = [new Stamped('v1', undefined)];
    const second = [new Stamped('v2', undefined)];
    expect(
        read.page(
            answer(200, [
                ['ETag', '"2"'],
                ['Last-Modified', 'now'],
            ]),
            first,
        ),
    ).toBe(true);
    expect(read.fresh(new Stamped('v1', undefined))).toBe(false);
    expect(read.onward({ page: 1 })).toBe(1);
    expect(read.page(ok(), second)).toBe(true);
    expect(read.fresh(new Stamped('v2', undefined))).toBe(true);
    // The listing goes on past the most pages, so the read is cut.
    expect(read.onward({ page: 2 })).toBeUndefined();
    expect(read.cut).toBe(true);
    const next = read.cursor(500);
    expect([next.validators.etag, next.validators.lastModified]).toEqual(['"2"', 'now']);
    expect(next.seen).toEqual(['v1', 'v2']);
    // A first poll reads on all the same, and is not cut at the end.
    const firstPoll = ReadBack.whole(new Cursor(), 4);
    expect(firstPoll.page(ok(), first)).toBe(true);
    expect(firstPoll.onward('end')).toBeUndefined();
    expect(firstPoll.cut).toBe(false);
    expect(() => ReadBack.whole(before, -1)).toThrow(RangeError);
});

test('a whole read that is conditional ends where nothing changed', () => {
    const before = new Cursor(new Validators('"1"', 'then'), undefined, ['v1']);
    const unchanged = ReadBack.whole(before, 4).conditional();
    expect(sent(unchanged.asked(request()))).toEqual(sent(before.asked(request())));
    expect(unchanged.page(answer(304), [])).toBe(false);
    expect(unchanged.changed).toBe(false);
    expect(unchanged.cursor(500)).toBe(before);
    // It is whole all the same.
    const read = ReadBack.whole(before, 4).conditional();
    expect(read.page(ok(), [new Stamped('v1', undefined)])).toBe(true);
});

test('an answer that nothing changed which nobody asked for is a refusal', () => {
    const unasked = answer(304, [['ETag', '"f"']]);
    expect(new Validators().unchanged(unasked)).toBe(false);
    for (const held of [new Validators('"e"'), new Validators(undefined, 'then')]) {
        expect(held.unchanged(unasked)).toBe(true);
        expect(held.unchanged(ok())).toBe(false);
    }
    // One holds no validators, and one asks with none.
    const nothing = marked('2026-01-01T00:00:00Z');
    const held = new Cursor(new Validators('"e"'), undefined, ['a']);
    for (const [before, read] of [
        [nothing, new ReadBack(nothing, 4)],
        [held, ReadBack.whole(held, 4)],
    ] as const) {
        expect(read.unchanged(unasked)).toBe(false);
        expect(read.page(unasked, [])).toBe(false);
        expect([read.changed, read.cut]).toEqual([true, false]);
        expect(read.cursor(500)).toBe(before);
    }
});

test('a later page that answers that nothing changed is a refusal, whatever the read holds', () => {
    const before = new Cursor(new Validators('"e"'), at('2026-01-01T00:00:00Z'), ['a']);
    const read = new ReadBack(before, 4);
    const unchanged = answer(304);
    expect(read.unchanged(unchanged)).toBe(true);
    expect(read.page(ok(), listing('2026-01-05T00:00:00Z'))).toBe(true);
    // It was asked for with no validators, as only the first page is asked with them.
    expect(read.unchanged(unchanged)).toBe(false);
    expect(read.page(unchanged, [])).toBe(false);
    expect([read.changed, read.cut]).toEqual([true, true]);
    expect(read.cursor(500)).toBe(before);
});

test('what a poll found is its items, its next cursor and how the read went', () => {
    const read = new ReadBack(marked('2026-01-02T00:00:00Z'), 4);
    read.page(answer(200, [['ETag', '"2"']]), listing('2026-01-03T00:00:00Z'));
    const polled = read.polled([3], 500);
    expect(polled.items()).toEqual([3]);
    expect(polled.cursor()).toEqual(read.cursor(500));
    expect([polled.changed(), polled.cut()]).toEqual([true, false]);
    read.cutShort();
    expect(read.cut).toBe(true);
    expect(read.polled([], 500).cut()).toBe(true);
    const unchanged = new ReadBack(new Cursor(new Validators('"1"')), 4);
    unchanged.page(answer(304), []);
    expect(unchanged.polled([], 500).changed()).toBe(false);
});
