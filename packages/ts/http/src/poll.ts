// A listing read back by a poll, a page at a time, to where the poll before stopped, as the Rust
// crate's `poll` module reads one.
//
// A poll that reads only the first page of a listing misses whatever was made or changed past it
// since the poll before, and nothing would say so. So a poll keeps a `Cursor` of each listing it
// reads: the validators the server last answered with, when the newest item it listed was made or
// last changed (its mark), and the ids it has seen. The next poll asks for the first page with the
// validators, and an answer that nothing changed ends it. Otherwise it reads the next page while
// the last it read holds nothing the poll before had read, up to the most pages it reads.
//
// An item is one the poll before had read where it was made or last changed before the mark, or at
// the mark itself with an id seen: a service that writes whole seconds stamps two items made in one
// second alike, and the one made after the read would otherwise pass for read. So the cursor keeps
// the id of every item at its mark. An id alone does not say an item was read, since an item keeps
// its id when it changes, so the id decides otherwise only where the item or the cursor has no time
// to compare. Every item a page lists is weighed, not only those the caller keeps: an item the
// caller filters out is never seen, and a page of them would read as one the poll before had not
// reached. The read stops at the most pages it reads, and is cut where it stops there, or at a next
// page the caller does not follow, before it reached what the poll before had read; the cursor
// moves all the same, as one kept as it was would read the same pages at every poll. A later page
// that is no success cuts the read too, and there the cursor stays as it was, since the next poll
// may read what that page held. A cursor that has read nothing yet reads the first page alone, unless
// it reads the listing whole.
//
// A read stopped by an item the poll before had read holds a listing ordered by time, newest first:
// only there does an item read say that those listed after it were read too, and only there does a
// first page that nothing changed on say that nothing changed past it. A listing ordered otherwise
// is read whole (`ReadBack.whole`): a forge's tags, listed by name, where a tag made today sorts
// behind tags read long ago, or a listing held to what changed since the mark, as a request asks
// with a `since` at it, that the server lists by when each item was made. Such a read asks for every
// page up to the most pages, whatever a page holds, and is cut where it stops before the listing's
// end. A read tells the caller which items are fresh to the poll, and makes what the poll found
// `Polled`.

import { counted } from '@nightworksio/lunarlight-shared';
import { SecretText, inspectedAs } from '@nightworksio/lunarlight-secret';

import { type HttpRequest, withHeader } from './flow.ts';
import { unwritable } from './header.ts';
import { type HttpResponse, headerOf, succeeded } from './response.ts';
import { timestamp } from './timestamp.ts';

/**
 * The headers that carry `etag` and `lastModified` back, each with its validator where the header
 * can carry it, as the Rust crate's `conditions` pairs them: the one rule a conditional request and
 * the validators a poll keeps are held to, so a validator kept is one a request sends.
 */
function conditions(
    etag: string | undefined,
    lastModified: string | undefined,
): readonly [Condition, Condition] {
    const carried = (name: string, validator: string | undefined): Condition => [
        name,
        validator === undefined || unwritable(name, validator) !== undefined
            ? undefined
            : validator,
    ];
    return [carried('If-None-Match', etag), carried('If-Modified-Since', lastModified)];
}

/** A header that carries a validator back, and the validator where the header can carry it. */
type Condition = readonly [name: string, validator: string | undefined];

/**
 * What a request asks only for a change since, and what an answer gives to ask that with: its
 * `ETag` and its `Last-Modified`.
 */
export class Validators {
    /** The `ETag`, where there is one. */
    readonly etag: string | undefined;
    /** The `Last-Modified`, where there is one. */
    readonly lastModified: string | undefined;

    /**
     * `etag` and `lastModified`, each where an earlier answer gave it, as the caller kept them, and
     * where a request can carry it back, as {@link Validators.of} keeps them: a cursor made again
     * from what a caller stored asks as the one it was stored from did.
     */
    constructor(etag?: string, lastModified?: string) {
        const [[, kept], [, modified]] = conditions(etag, lastModified);
        this.etag = kept;
        this.lastModified = modified;
    }

    /**
     * The validators `response` carries, each where a request can carry it back: a server that
     * answers an `ETag` past ASCII, as RFC 9110's grammar of one lets it, would otherwise make every
     * request asked with it one that no client sends, where without it the request asks for the
     * answer whatever it is.
     */
    static of(response: HttpResponse): Validators {
        return new Validators(headerOf(response, 'etag'), headerOf(response, 'last-modified'));
    }

    /**
     * `request`, asking only for what changed since these, as the Rust crate's `conditional` asks:
     * each a header can carry, and nothing else.
     */
    asked(request: HttpRequest): HttpRequest {
        let asked = request;
        for (const [name, value] of conditions(this.etag, this.lastModified)) {
            if (value !== undefined) {
                asked = withHeader(asked, name, SecretText.of(value));
            }
        }
        return asked;
    }

    /**
     * Whether `response`, the answer to a request {@link asked} with these, says that nothing
     * changed since them: a `304`, where there is one of them to ask with.
     *
     * A server may answer `304` to a request that carried none. It says nothing there: whoever holds
     * nothing would take an empty copy, or an old one, for the answer. So it is no success then, and
     * a caller refuses it as it refuses any other.
     */
    unchanged(response: HttpResponse): boolean {
        const asks = this.etag !== undefined || this.lastModified !== undefined;
        return asks && response.status === 304;
    }
}

/**
 * One item a page of a listing lists, as a poll weighs it: its id, and when it was made or last
 * changed, in nanoseconds since 1970, where the page says.
 *
 * What Node's inspector prints of one is its time, and not its id, as a {@link Cursor} prints no id:
 * a feed's entry with no identifier is told apart by its link, and a private feed's link carries its
 * credential.
 */
export class Stamped {
    /** Its id. */
    readonly id: string;
    /** When it was made or last changed, in nanoseconds since 1970, where the page says. */
    readonly at: bigint | undefined;

    /** The item `id`, made or last changed `at`, in nanoseconds since 1970, where the page says. */
    constructor(id: string, at: bigint | undefined) {
        this.id = id;
        this.at = at;
    }

    /**
     * The item `id`, made or last changed when `at` says, read as an RFC 3339 timestamp, as an API
     * writes one: no time where it names none, so an item whose time cannot be read is weighed by
     * its id.
     */
    static written(id: string, at: string): Stamped {
        return new Stamped(id, timestamp(at));
    }
}

inspectedAs(Stamped, 'Stamped', (stamped) => ({ at: stamped.at }));

/**
 * How far a poll read a listing: the validators the server last answered with, when the newest
 * item it listed was made or last changed, and the ids it has seen, the newest first. One made with
 * nothing has read nothing; a caller keeps one for each listing it polls, by the parts it is made
 * of, and makes it again from them.
 *
 * What Node's inspector prints of one is how many ids it has seen, and not the ids: an id is
 * whatever tells an item apart, which a feed's entry with no identifier is told apart by its link,
 * and a private feed's link carries its credential.
 */
export class Cursor {
    /** The validators the server last answered with. */
    readonly validators: Validators;
    /** When the newest item the poll read was made or last changed, in nanoseconds since 1970. */
    readonly mark: bigint | undefined;
    /** The ids seen, the newest first. */
    readonly seen: readonly string[];

    constructor(
        validators: Validators = new Validators(),
        mark?: bigint,
        seen: readonly string[] = [],
    ) {
        this.validators = validators;
        this.mark = mark;
        this.seen = seen;
    }

    /** `request` for the first page, asking only for what changed since the poll before. */
    asked(request: HttpRequest): HttpRequest {
        return this.validators.asked(request);
    }

    /**
     * Whether the poll before had read `item`: it was made or last changed before the mark, or at
     * the mark with an id seen, as an item made in the second of the last one read is stamped alike
     * where a service writes whole seconds; or, where the item or the cursor has no time to compare,
     * its id is one seen.
     *
     * An item changed after the mark is new whatever its id, as a poll answers what changed: a caller
     * that announces an item once for each of its states keeps its own record of what it announced.
     */
    knows(item: Stamped): boolean {
        if (item.at !== undefined && this.mark !== undefined) {
            if (item.at < this.mark) {
                return true;
            }
            if (item.at > this.mark) {
                return false;
            }
        }
        return this.seen.includes(item.id);
    }

    /** Whether a poll reads past the first page: not where the cursor has read nothing to reach. */
    readsBack(): boolean {
        return this.mark !== undefined || this.seen.length > 0;
    }
}

inspectedAs(Cursor, 'Cursor', (cursor) => ({
    validators: cursor.validators,
    mark: cursor.mark,
    seen: cursor.seen.length,
}));

/**
 * The page after one a listing read, as that page names it: one the caller asks for by `page`, one
 * it does not follow, as it leads somewhere the caller does not ask, or none, as the listing ends.
 */
export type After<T> = { readonly page: T } | 'unfollowed' | 'end';

/** What the first page of a read answered: not read yet, nothing changed, no success, or the listing. */
type First = 'unread' | 'unchanged' | 'refused' | 'listed';

/**
 * Where a read stops reading on, short of the most pages: at a page that holds an item the poll
 * before had read, or at the listing's end whatever the cursor read, as the read is whole.
 */
type Until = 'reached' | 'end';

/**
 * What a poll of a listing found: the items the flow that read it hands back, the cursor the next
 * poll reads with, and how the read went, as a {@link ReadBack} makes it.
 */
export class Polled<T> {
    readonly #items: readonly T[];
    readonly #cursor: Cursor;
    readonly #cut: boolean;
    readonly #changed: boolean;

    /** @internal */
    constructor(items: readonly T[], cursor: Cursor, cut: boolean, changed: boolean) {
        this.#items = items;
        this.#cursor = cursor;
        this.#cut = cut;
        this.#changed = changed;
    }

    /**
     * The items, as the flow that made it chose them: those the poll before had not read, each
     * once, or every item the pages listed, as that flow says.
     */
    items(): readonly T[] {
        return this.#items;
    }

    /** The cursor the next poll reads with, which the caller keeps by its parts. */
    cursor(): Cursor {
        return this.#cursor;
    }

    /**
     * Whether the read stopped before it reached what the poll before had read, as
     * {@link ReadBack.cut} says: items made or changed between the two were not read, and the next
     * poll does not read them either, unless a later page was no success, which keeps the cursor.
     */
    cut(): boolean {
        return this.#cut;
    }

    /** Whether the listing changed since the poll before: not where its first page answered that nothing did. */
    changed(): boolean {
        return this.#changed;
    }
}

/**
 * The read of a listing by one poll, a page at a time, held as values. The caller asks for the first
 * page as {@link asked} writes it, and hands each answer to {@link page} with every item it lists.
 * Where that says to read on, the caller names the page after it to {@link onward}, which hands back
 * what to ask for next or nothing where the read stops. Once it stops, {@link cursor} is the cursor
 * the next poll reads with.
 */
export class ReadBack {
    readonly #before: Cursor;
    /** What the first page is asked only for a change since: none where the read is whole. */
    #asked: Validators;
    readonly #most: number;
    #pages = 0;
    #first: First = 'unread';
    #validators = new Validators();
    #newest: bigint | undefined;
    /** The ids of the items stamped with the newest time, which the next cursor keeps whatever it remembers. */
    #atNewest: string[] = [];
    /** The ids listed, in the order the pages listed them, each once. */
    readonly #ids = new Set<string>();
    /** The ids of the items found fresh to this poll. */
    readonly #found = new Set<string>();
    #onward = false;
    /** Where it stops reading on. */
    #until: Until = 'reached';
    #cut = false;
    /** Whether a later page was no success, which leaves what lies past it unread. */
    #failed = false;

    /**
     * The read of a listing after the poll that left `before`, reading at most `mostPages`: one
     * where it is none.
     *
     * @throws {RangeError} where `mostPages` is no count
     */
    constructor(before: Cursor, mostPages: number) {
        this.#before = before;
        this.#asked = before.validators;
        this.#most = Math.max(counted(mostPages, 'the most pages'), 1);
    }

    /**
     * The read of a listing in whatever order it is listed, after the poll that left `before`: every
     * page, up to `mostPages`, the first among them and one where it is none, whatever a page holds.
     *
     * Where a listing is not ordered by time, newest first, an item the poll before had read says
     * nothing of those listed after it, and a first page that nothing changed on says nothing of the
     * pages after it. So the read goes on to the listing's end, and is cut where the most pages stop
     * it before, and {@link asked} writes the first request with no validators. A listing held to
     * what changed since the mark that is ordered by time after all costs at most a page more so, and
     * an item at the mark's time listed past one at it that was read is found. A first poll reads
     * every page it may as well: the next poll finds what is fresh on each by the ids this one read
     * there, and would otherwise find every item past the first page fresh.
     *
     * The next cursor keeps the first page's validators all the same, as they are harmless to a read
     * that never asks with them, and one that is {@link conditional} does.
     *
     * @throws {RangeError} where `mostPages` is no count
     */
    static whole(before: Cursor, mostPages: number): ReadBack {
        const read = new ReadBack(before, mostPages);
        read.#until = 'end';
        read.#asked = new Validators();
        return read;
    }

    /**
     * This read, asking for the first page only where it changed since the poll before, as a read
     * that is not whole asks: for a listing read whole whose first page says all the same whether
     * anything changed, as one held to what changed since the mark says where it is ordered by time.
     */
    conditional(): this {
        this.#asked = this.#before.validators;
        return this;
    }

    /**
     * `request` for the first page, asking only for what changed since the poll before, or as it is
     * where the read is whole and not {@link conditional}.
     */
    asked(request: HttpRequest): HttpRequest {
        return this.#asked.asked(request);
    }

    /**
     * Whether `response`, the answer to the request for the first page, says that nothing changed
     * since the poll before, as {@link Validators.unchanged} says of those the page was asked with:
     * not where it was asked with none, nor of a later page.
     */
    unchanged(response: HttpResponse): boolean {
        return this.#first === 'unread' && this.#asked.unchanged(response);
    }

    /**
     * Weighs the page `response` answered, which lists `items`, and says whether to read the page
     * after it: where the poll before read something, while no item the page lists is one it had
     * read, or, where the read is whole, whatever the page lists. A first page that answers that
     * nothing changed, as {@link unchanged} says, ends the read, the cursor kept as it was. A page that is no success ends it
     * too, its items passed over; a later one cuts it, as what lies past it is left unread.
     */
    page(response: HttpResponse, items: readonly Stamped[]): boolean {
        const first = this.#first === 'unread';
        const unchanged = this.unchanged(response);
        this.#pages += 1;
        this.#onward = false;
        if (unchanged) {
            this.#first = 'unchanged';
            return false;
        }
        if (!succeeded(response)) {
            if (first) {
                this.#first = 'refused';
            } else {
                this.#failed = true;
                this.#cut = true;
            }
            return false;
        }
        if (first) {
            this.#first = 'listed';
            this.#validators = Validators.of(response);
        }
        for (const { id, at } of items) {
            this.#date(id, at);
            // An item that moved from one page to the next while they were read is listed twice,
            // and kept once.
            this.#ids.add(id);
        }
        this.#onward =
            this.#until === 'end' ||
            (this.#before.readsBack() && !items.some((item) => this.#before.knows(item)));
        return this.#onward;
    }

    /**
     * Whether `item`, which a page this read weighed lists, is fresh to this poll: one the poll
     * before had not read, and the first time this read is asked of it. An item that moved from one
     * page to the next while they were read is listed twice, and is fresh once.
     */
    fresh(item: Stamped): boolean {
        if (this.#before.knows(item) || this.#found.has(item.id)) {
            return false;
        }
        this.#found.add(item.id);
        return true;
    }

    /** Whether a page this read weighed listed an item of the id `id`. */
    listed(id: string): boolean {
        return this.#ids.has(id);
    }

    /**
     * Cuts the read, where the caller finds that nothing proves it reached what the poll before had
     * read, though a page held an item it had: a commit found that names a parent the read neither
     * listed nor had read before, as a merge of commits dated before the head read names one, where a
     * forge lists commits by their dates.
     */
    cutShort(): void {
        this.#cut = true;
    }

    /** Keeps `at` where it is the newest time read, and `id` where it is stamped with the newest time. */
    #date(id: string, at: bigint | undefined): void {
        if (at === undefined) {
            return;
        }
        if (this.#newest === undefined || at > this.#newest) {
            this.#newest = at;
            this.#atNewest = [];
        }
        if (at === this.#newest) {
            this.#atNewest.push(id);
        }
    }

    /**
     * What to ask for after the page last weighed, where the read goes on: `after`'s page while fewer
     * than the most pages are read. Nothing where the last page said not to read on, where the
     * listing ends, or where the read is cut, at the most pages or at a page the caller does not
     * follow.
     */
    onward<T>(after: After<T>): T | undefined {
        if (!this.#onward) {
            return undefined;
        }
        this.#onward = false;
        if (after === 'end') {
            return undefined;
        }
        if (after !== 'unfollowed' && this.#pages < this.#most) {
            return after.page;
        }
        this.#cut = true;
        return undefined;
    }

    /** How many pages were weighed. */
    get pages(): number {
        return this.#pages;
    }

    /** Whether the listing changed since the poll before: its first page is no answer that nothing did. */
    get changed(): boolean {
        return this.#first !== 'unchanged';
    }

    /**
     * Whether it stopped before it reached what the poll before had read: at the most pages it
     * reads, or at a next page the caller does not follow, while the last page it read held nothing
     * the poll before had read, or before the listing's end where it is whole; at a later page that
     * was no success; or where the caller cut it short.
     */
    get cut(): boolean {
        return this.#cut;
    }

    /** When the newest item the pages read list was made or last changed, where one says. */
    get newest(): bigint | undefined {
        return this.#newest;
    }

    /**
     * The cursor the next poll reads with, remembering the newest `remembered` ids, enough to cover
     * any one poll: the validators of the first page, the newest item's time, or the mark before
     * where no item said one, and the ids of the items at that time, then each id listed, in the
     * order the pages listed them, then those seen before, each once. The ids at the newest time are
     * kept even past `remembered`, since an item made later in that time is told from them by its id
     * alone. A read whole of a listing whose items have no time tells what is fresh by the ids alone,
     * so there `remembered` must cover the most pages times the items a page lists: an id dropped
     * past it is found again.
     *
     * Where the listing did not change, or its first page was no listing, the cursor as it was. So
     * too where a later page was no success: the items on it and past it are unread, and the next
     * poll reaches them only by a cursor that does not pass them. The first page's validators would
     * answer that nothing changed, the newest time would say they were read, and the ids read would
     * stop the next read at the pages this one read, before the one that failed. The next poll reads
     * those pages again, and gets on as far as the service lets it.
     *
     * @throws {RangeError} where `remembered` is no count
     */
    cursor(remembered: number): Cursor {
        counted(remembered, 'the number of ids remembered');
        if (this.#first !== 'listed' || this.#failed) {
            return this.#before;
        }
        const atNewest = new Set(this.#atNewest);
        const seen = new Set([...atNewest, ...this.#ids, ...this.#before.seen]);
        return new Cursor(
            this.#validators,
            this.#newest ?? this.#before.mark,
            [...seen].slice(0, Math.max(remembered, atNewest.size)),
        );
    }

    /**
     * What the poll found: `items`, the next cursor, remembering the newest `remembered` ids as
     * {@link cursor} does, and how the read went.
     *
     * @throws {RangeError} where `remembered` is no count
     */
    polled<T>(items: readonly T[], remembered: number): Polled<T> {
        return new Polled(items, this.cursor(remembered), this.#cut, this.changed);
    }
}
