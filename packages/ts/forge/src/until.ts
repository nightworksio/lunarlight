// A listing read page by page until the caller's own rule says it has what it looks for.
//
// A poll of one repository's packages on Forgejo, which lists them by their owner alone, reads the
// owner's listing: a `Poll` stops at the first page that holds an item the poll before had read,
// whichever repository it is of, so in a busy owner's listing it stops before a quiet repository's
// versions. Only the caller knows when it has read far enough: a page of its repository's own, and
// one older than what it read before. So the listing hands each page's items to the caller's rule,
// which answers `on` or `stop`.

import {
    type Flow,
    type HttpRequest,
    type HttpResponse,
    type Send,
    type Step,
    run,
} from '@nightworksio/lunarlight-http';
import { append } from '@nightworksio/lunarlight-shared';

import type { Listing } from './listing.ts';

/** What a caller's rule answers of a page a listing handed it: read the next page, or no more. */
export type Go = 'on' | 'stop';

/**
 * What a listing read until the caller's rule stopped it found: every item of the pages it read, in
 * the order the forge listed them, and how the read ended.
 */
export class Sought<T> {
    readonly #items: readonly T[];
    readonly #whole: boolean;
    readonly #stopped: boolean;
    readonly #total: number | undefined;

    /** @internal */
    constructor(items: readonly T[], whole: boolean, stopped: boolean, total?: number) {
        this.#items = items;
        this.#whole = whole;
        this.#stopped = stopped;
        this.#total = total;
    }

    /** The items. */
    items(): readonly T[] {
        return this.#items;
    }

    /**
     * Whether they are every item the forge lists, as `Listed.whole` says: the pages read reached the
     * listing's end, and the forge counts no more than they listed. It may be so where the rule
     * stopped the read too, at the last page.
     */
    whole(): boolean {
        return this.#whole;
    }

    /** Whether the caller's rule stopped the read. */
    stopped(): boolean {
        return this.#stopped;
    }

    /**
     * Whether the read ended before the rule stopped it and before the listing's end, as
     * `Polled.cut` says of a poll: at the most pages it reads, or where the forge listed only part of
     * it and lists no more, or its next page is outside the API and the limits stop there. What the
     * caller looks for may lie past it, and nothing read says whether.
     */
    cut(): boolean {
        return !this.#whole && !this.#stopped;
    }

    /** How many items the forge said the listing holds, as its first page said, as `Listed.total`. */
    total(): number | undefined {
        return this.#total;
    }
}

/**
 * The flow of a listing read until the caller's rule stops it, as {@link Listing.until} makes it:
 * the items of every page read, or nothing where the forge has no such repository or owner, or
 * shows none to the token.
 *
 * Each page is read as a listing reads one, and its items, those the listing asks for, are handed to
 * the rule, a page that lists none of them too, as GitHub's issues leave out its pull requests. The
 * rule sees every page before the next is asked for, so it may keep what it likes of each as it
 * goes. A page the forge refuses, or one that names a next page that cannot be read, is refused as
 * the listing refuses it, whatever the rule answered of the page.
 */
export class Until<T> implements Flow<Sought<T> | undefined> {
    readonly #listing: Listing<T>;
    readonly #rule: (items: readonly T[]) => Go;
    readonly #most: number;
    #pages = 0;
    #found: T[] = [];

    /**
     * @internal
     * @throws {RangeError} where `mostPages` is no whole number of none or more
     */
    constructor(listing: Listing<T>, mostPages: number, rule: (items: readonly T[]) => Go) {
        if (!Number.isSafeInteger(mostPages) || mostPages < 0) {
            throw new RangeError('the most pages are a whole number of none or more');
        }
        this.#listing = listing;
        this.#most = mostPages;
        this.#rule = rule;
    }

    start(): HttpRequest {
        this.#pages = 1;
        this.#found = [];
        return this.#listing.start();
    }

    /** @throws {ForgeError} as a listing's `answer` says */
    answer(response: HttpResponse): Step<Sought<T> | undefined> {
        const page = this.#listing.read(response, false);
        if (page === undefined) {
            return { act: 'done', found: undefined };
        }
        const stopped = this.#rule(page.items) === 'stop';
        append(this.#found, page.items);
        const next = this.#listing.after(response, page.end, page.listed);
        if (next === 'end' || next === 'unfollowed') {
            return this.#done(next === 'end', stopped);
        }
        if (stopped || this.#pages >= this.#most) {
            return this.#done(false, stopped);
        }
        this.#pages++;
        return { act: 'send', request: this.#listing.follow(next.page) };
    }

    run(send: Send): Promise<Sought<T> | undefined> {
        return run(this, send);
    }

    /** What was found, `whole` where it is every item the forge lists. */
    #done(whole: boolean, stopped: boolean): Step<Sought<T> | undefined> {
        const found = this.#found;
        this.#found = [];
        return { act: 'done', found: new Sought(found, whole, stopped, this.#listing.total()) };
    }
}
