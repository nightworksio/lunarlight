import { type HttpRequest } from './flow.ts';
import { type HttpResponse } from './response.ts';
/**
 * What a request asks only for a change since, and what an answer gives to ask that with: its
 * `ETag` and its `Last-Modified`.
 */
export declare class Validators {
    /** The `ETag`, where there is one. */
    readonly etag: string | undefined;
    /** The `Last-Modified`, where there is one. */
    readonly lastModified: string | undefined;
    /**
     * `etag` and `lastModified`, each where an earlier answer gave it, as the caller kept them, and
     * where a request can carry it back, as {@link Validators.of} keeps them: a cursor made again
     * from what a caller stored asks as the one it was stored from did.
     */
    constructor(etag?: string, lastModified?: string);
    /**
     * The validators `response` carries, each where a request can carry it back: a server that
     * answers an `ETag` past ASCII, as RFC 9110's grammar of one lets it, would otherwise make every
     * request asked with it one that no client sends, where without it the request asks for the
     * answer whatever it is.
     */
    static of(response: HttpResponse): Validators;
    /**
     * `request`, asking only for what changed since these, as the Rust crate's `conditional` asks:
     * each a header can carry, and nothing else.
     */
    asked(request: HttpRequest): HttpRequest;
}
/**
 * One item a page of a listing lists, as a poll weighs it: its id, and when it was made or last
 * changed, in nanoseconds since 1970, where the page says.
 *
 * What Node's inspector prints of one is its time, and not its id, as a {@link Cursor} prints no id:
 * a feed's entry with no identifier is told apart by its link, and a private feed's link carries its
 * credential.
 */
export declare class Stamped {
    /** Its id. */
    readonly id: string;
    /** When it was made or last changed, in nanoseconds since 1970, where the page says. */
    readonly at: bigint | undefined;
    /** The item `id`, made or last changed `at`, in nanoseconds since 1970, where the page says. */
    constructor(id: string, at: bigint | undefined);
    /**
     * The item `id`, made or last changed when `at` says, read as an RFC 3339 timestamp, as an API
     * writes one: no time where it names none, so an item whose time cannot be read is weighed by
     * its id.
     */
    static written(id: string, at: string): Stamped;
}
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
export declare class Cursor {
    /** The validators the server last answered with. */
    readonly validators: Validators;
    /** When the newest item the poll read was made or last changed, in nanoseconds since 1970. */
    readonly mark: bigint | undefined;
    /** The ids seen, the newest first. */
    readonly seen: readonly string[];
    constructor(validators?: Validators, mark?: bigint, seen?: readonly string[]);
    /** `request` for the first page, asking only for what changed since the poll before. */
    asked(request: HttpRequest): HttpRequest;
    /**
     * Whether the poll before had read `item`: it was made or last changed before the mark, or at
     * the mark with an id seen, as an item made in the second of the last one read is stamped alike
     * where a service writes whole seconds; or, where the item or the cursor has no time to compare,
     * its id is one seen.
     *
     * An item changed after the mark is new whatever its id, as a poll answers what changed: a caller
     * that announces an item once for each of its states keeps its own record of what it announced.
     */
    knows(item: Stamped): boolean;
    /** Whether a poll reads past the first page: not where the cursor has read nothing to reach. */
    readsBack(): boolean;
}
/**
 * The page after one a listing read, as that page names it: one the caller asks for by `page`, one
 * it does not follow, as it leads somewhere the caller does not ask, or none, as the listing ends.
 */
export type After<T> = {
    readonly page: T;
} | 'unfollowed' | 'end';
/**
 * What a poll of a listing found: the items the flow that read it hands back, the cursor the next
 * poll reads with, and how the read went, as a {@link ReadBack} makes it.
 */
export declare class Polled<T> {
    #private;
    /** @internal */
    constructor(items: readonly T[], cursor: Cursor, cut: boolean, changed: boolean);
    /**
     * The items, as the flow that made it chose them: those the poll before had not read, each
     * once, or every item the pages listed, as that flow says.
     */
    items(): readonly T[];
    /** The cursor the next poll reads with, which the caller keeps by its parts. */
    cursor(): Cursor;
    /**
     * Whether the read stopped before it reached what the poll before had read, as
     * {@link ReadBack.cut} says: items made or changed between the two were not read, and the next
     * poll does not read them either, unless a later page was no success, which keeps the cursor.
     */
    cut(): boolean;
    /** Whether the listing changed since the poll before: not where its first page answered that nothing did. */
    changed(): boolean;
}
/**
 * The read of a listing by one poll, a page at a time, held as values. The caller asks for the first
 * page as {@link asked} writes it, and hands each answer to {@link page} with every item it lists.
 * Where that says to read on, the caller names the page after it to {@link onward}, which hands back
 * what to ask for next or nothing where the read stops. Once it stops, {@link cursor} is the cursor
 * the next poll reads with.
 */
export declare class ReadBack {
    #private;
    /**
     * The read of a listing after the poll that left `before`, reading at most `mostPages`: one
     * where it is none.
     *
     * @throws {RangeError} where `mostPages` is no count
     */
    constructor(before: Cursor, mostPages: number);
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
     * that never asks with them. A caller whose listing's first page does say whether anything
     * changed, as a listing held to what changed since the mark says where it is ordered by time,
     * asks for it with the cursor's own {@link Cursor.asked}, and an answer that nothing changed ends
     * the read, as it ends any.
     *
     * @throws {RangeError} where `mostPages` is no count
     */
    static whole(before: Cursor, mostPages: number): ReadBack;
    /**
     * `request` for the first page, asking only for what changed since the poll before, or as it is
     * where the read is whole.
     */
    asked(request: HttpRequest): HttpRequest;
    /**
     * Weighs the page `response` answered, which lists `items`, and says whether to read the page
     * after it: where the poll before read something, while no item the page lists is one it had
     * read, or, where the read is whole, whatever the page lists. A first page that answers that
     * nothing changed ends the read, the cursor kept as it was. A page that is no success ends it
     * too, its items passed over; a later one cuts it, as what lies past it is left unread.
     */
    page(response: HttpResponse, items: readonly Stamped[]): boolean;
    /**
     * Whether `item`, which a page this read weighed lists, is fresh to this poll: one the poll
     * before had not read, and the first time this read is asked of it. An item that moved from one
     * page to the next while they were read is listed twice, and is fresh once.
     */
    fresh(item: Stamped): boolean;
    /** Whether a page this read weighed listed an item of the id `id`. */
    listed(id: string): boolean;
    /**
     * Cuts the read, where the caller finds that nothing proves it reached what the poll before had
     * read, though a page held an item it had: a commit found that names a parent the read neither
     * listed nor had read before, as a merge of commits dated before the head read names one, where a
     * forge lists commits by their dates.
     */
    cutShort(): void;
    /**
     * What to ask for after the page last weighed, where the read goes on: `after`'s page while fewer
     * than the most pages are read. Nothing where the last page said not to read on, where the
     * listing ends, or where the read is cut, at the most pages or at a page the caller does not
     * follow.
     */
    onward<T>(after: After<T>): T | undefined;
    /** How many pages were weighed. */
    get pages(): number;
    /** Whether the listing changed since the poll before: its first page is no answer that nothing did. */
    get changed(): boolean;
    /**
     * Whether it stopped before it reached what the poll before had read: at the most pages it
     * reads, or at a next page the caller does not follow, while the last page it read held nothing
     * the poll before had read, or before the listing's end where it is whole; at a later page that
     * was no success; or where the caller cut it short.
     */
    get cut(): boolean;
    /** When the newest item the pages read list was made or last changed, where one says. */
    get newest(): bigint | undefined;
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
    cursor(remembered: number): Cursor;
    /**
     * What the poll found: `items`, the next cursor, remembering the newest `remembered` ids as
     * {@link cursor} does, and how the read went.
     *
     * @throws {RangeError} where `remembered` is no count
     */
    polled<T>(items: readonly T[], remembered: number): Polled<T>;
}
