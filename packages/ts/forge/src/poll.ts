// A listing read back by a poll to where the poll before stopped, as http's `Polled` holds what it
// found.

import {
    type Cursor,
    type Flow,
    type HttpRequest,
    type HttpResponse,
    Polled,
    ReadBack,
    type Send,
    type Step,
    run,
} from '@nightworksio/lunarlight-http';
import type { SecretText } from '@nightworksio/lunarlight-secret';

import type { Weighed } from './account.ts';
import type { Forge } from './forge.ts';
import type { Listing } from './listing.ts';

/**
 * The flow of a listing read back by a poll: the items made or changed since the poll that left
 * its cursor, in the order the forge listed them, or nothing where the forge has no such
 * repository, or shows none to the token.
 *
 * Its first page asks only for what changed since the cursor's validators, and a `304` to it finds
 * nothing, the cursor kept. Each page after is the one the listing names next, as {@link Listing}
 * finds it, read while the last held nothing the poll before had read. An item the listing leaves
 * out, as GitHub's issues leave out its pull requests, is weighed all the same. A page the forge
 * refuses is refused as the listing refuses it, and the caller polls again with the cursor it had.
 *
 * The next cursor remembers as many ids as a page lists: every item but a commit is weighed by its
 * time, and a commit read back by its sha is found among the first page's of the poll before.
 */
export class Poll<T> implements Flow<Polled<T> | undefined> {
    readonly #listing: Listing<T>;
    readonly #weigh: (forge: Forge, body: string) => readonly Weighed<T>[];
    readonly #before: Cursor;
    readonly #most: number;
    #read: ReadBack;
    #url: SecretText;
    #found: T[] = [];

    /**
     * @internal
     * @throws {RangeError} where `mostPages` is no whole number of none or more
     */
    constructor(
        listing: Listing<T>,
        weigh: (forge: Forge, body: string) => readonly Weighed<T>[],
        before: Cursor,
        mostPages: number,
    ) {
        this.#listing = listing;
        this.#weigh = weigh;
        this.#before = before;
        this.#most = mostPages;
        this.#read = new ReadBack(before, mostPages);
        this.#url = listing.first();
    }

    start(): HttpRequest {
        this.#read = new ReadBack(this.#before, this.#most);
        this.#url = this.#listing.first();
        this.#found = [];
        return this.#read.asked(this.#listing.request(this.#url));
    }

    /**
     * @throws {ForgeError} where the forge refuses a page, answers one that is too long or not a
     *   listing, or names a next page that cannot be read or is outside its API
     */
    answer(response: HttpResponse): Step<Polled<T> | undefined> {
        if (this.#read.pages === 0) {
            if (response.status === 404) {
                return { act: 'done', found: undefined };
            }
            if (response.status === 304) {
                this.#read.page(response, []);
                return this.#done();
            }
        }
        const body = this.#listing.body(response);
        const weighed = this.#weigh(this.#listing.forge(), body);
        const onward = this.#read.page(
            response,
            weighed.map(([stamp]) => stamp),
        );
        for (const [stamp, item] of weighed) {
            // An item the forge listed on two pages, as it moved while they were read, is found once.
            if (item !== undefined && this.#read.fresh(stamp)) {
                this.#found.push(item);
            }
        }
        if (!onward) {
            return this.#done();
        }
        const next = this.#listing.next(response, weighed.length, this.#url, this.#read.pages);
        const page = this.#read.onward(next === undefined ? 'end' : { page: next });
        if (page === undefined) {
            return this.#done();
        }
        this.#url = page;
        return { act: 'send', request: this.#listing.request(page) };
    }

    run(send: Send): Promise<Polled<T> | undefined> {
        return run(this, send);
    }

    /** What was found. */
    #done(): Step<Polled<T> | undefined> {
        const found = this.#read.polled(this.#found, this.#listing.pageSize());
        this.#found = [];
        return { act: 'done', found };
    }
}
