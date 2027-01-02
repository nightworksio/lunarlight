// A listing asked again a page at a time with the validators each page was answered with, which
// reads every page again only where one changed.

import {
    type Flow,
    type HttpRequest,
    type HttpResponse,
    type Send,
    type Step,
    Validators,
    run,
} from '@nightworksio/lunarlight-http';

import { Listed, type Listing, type Read, endAt } from './listing.ts';

/**
 * What a listing asked again by its pages' validators found: `unchanged` where no page changed
 * since the validators were given and none was added past them, so what the caller kept of the
 * listing is what it lists; or every item it lists, read again, with the validators each page it
 * read was answered with, the first page's first, for the next time it is asked.
 */
export type Relisted<T> =
    'unchanged' | { readonly listed: Listed<T>; readonly validators: readonly Validators[] };

/** One page a relisting read. */
interface Paged<T> {
    readonly items: readonly T[];
    readonly validators: Validators;
    readonly listed: number;
    readonly end: Read<T>['end'];
}

/**
 * The flow of a listing asked again by the validators each of its pages was answered with, as
 * {@link Listing.relisted} makes it: that nothing changed, or every item, or nothing where the
 * forge has no such repository or owner, or shows none to the token.
 *
 * Its pages are asked by their numbers, the first page asking only for a change since the first
 * validators, and while a page answers that it did not change, the next is asked with its own.
 * Past the last page the validators name, the next page is asked whatever it holds, as a page may
 * have been added: where it lists nothing, nothing changed. It is not asked where the listing
 * {@link Relisting.ended} with that page. At the first page that changed, or was
 * added, the pages before it, which did not change, are asked again whatever they hold, as their
 * items are needed, and every page after it the same way, until a page that is not full on GitHub
 * and GitLab, or one that lists nothing on Forgejo, or the one at which the pages have listed as
 * many as each page of a tree Forgejo pages says it holds, ends the listing. The most items and
 * pages of the API's limits bound it as they bound any listing, and one stopped by them is not
 * whole.
 */
export class Relisting<T> implements Flow<Relisted<T> | undefined> {
    readonly #listing: Listing<T>;
    readonly #known: readonly Validators[];
    /** Whether the last page the validators name was the listing's last. */
    #ended = false;
    /**
     * Each page read whatever it holds, the first first: those before the one that changed, asked
     * again, then it, then those after it.
     */
    #read: Paged<T>[] = [];
    /** The page last asked for, by its number. */
    #asking = 0;
    /** The first page that changed, or was added, by its number, once one did. */
    #changed: number | undefined;
    /** The page that changed, held while the pages before it are asked again. */
    #held: Paged<T> | undefined;

    /** @internal */
    constructor(listing: Listing<T>, known: readonly Validators[]) {
        this.#listing = listing;
        this.#known = [...known];
    }

    /**
     * This relisting, told that the listing ended with the last page its validators name, as it did
     * where what was listed with them was `whole`: where none of those pages changed, nothing was
     * added either, and no page past them is asked, which has no validators and so counts against a
     * rate limit every time.
     *
     * The last page of a listing is one that is not full, or lists nothing where the forge is read
     * to such a page, so an item added changes it. Told so of a listing its limits stopped, it says
     * nothing changed where a later page did; and told nothing by its validators, it is listed
     * whole as it is without this.
     */
    ended(): this {
        this.#ended = true;
        return this;
    }

    start(): HttpRequest {
        this.#read = [];
        this.#changed = undefined;
        return this.#ask(1);
    }

    /**
     * @throws {ForgeError} where the forge refuses a page, answers one that is too long or not a
     *   listing, or answers that a page asked whatever it holds did not change
     */
    answer(response: HttpResponse): Step<Relisted<T> | undefined> {
        const number = this.#asking;
        const known = this.#known.length;
        const unchanging = this.#changed === undefined;
        if (this.#askedWith(number)?.unchanged(response) === true) {
            const most = this.#listing.limits().mostPages();
            if (number >= known && (this.#ended || number >= most)) {
                // No page the validators name changed, and none past them is read: the listing
                // ended with them, or its limits do.
                return { act: 'done', found: 'unchanged' };
            }
            return { act: 'send', request: this.#ask(number + 1) };
        }
        const page = this.#listing.read(response, false);
        if (page === undefined) {
            return { act: 'done', found: undefined };
        }
        if (unchanging && number > known && known > 0 && page.listed === 0) {
            // Every page the validators name did not change, and none was added past them.
            return { act: 'done', found: 'unchanged' };
        }
        const paged: Paged<T> = {
            items: page.items,
            validators: Validators.of(response),
            listed: page.listed,
            end: page.end,
        };
        const changed = this.#changed ?? number;
        this.#changed = changed;
        if (unchanging) {
            this.#held = paged;
        } else {
            this.#read.push(paged);
        }
        const held = this.#held;
        if (held !== undefined) {
            // The pages before the one that changed did not, and are asked again for their items,
            // the first first.
            if (this.#read.length + 1 < changed) {
                return { act: 'send', request: this.#ask(this.#read.length + 1) };
            }
            this.#read.push(held);
            this.#held = undefined;
        }
        this.#asking = this.#read.length;
        // The page read last: the one that changed, where the pages before it were asked again.
        return this.#onward(held ?? paged);
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<Relisted<T> | undefined> {
        return run(this, send);
    }

    /**
     * The request for the page numbered `number`, asked only for a change since its validators
     * where no page has changed yet and the validators name it.
     */
    #ask(number: number): HttpRequest {
        this.#asking = number;
        const request = this.#listing.numbered(number);
        return this.#askedWith(number)?.asked(request) ?? request;
    }

    /** The validators the page numbered `number` is asked with, where no page has changed yet and they name it. */
    #askedWith(number: number): Validators | undefined {
        return this.#changed === undefined ? this.#known[number - 1] : undefined;
    }

    /**
     * The page after the changed one and those read past it, or what was found, `last` being the
     * page last read.
     */
    #onward(last: Paged<T>): Step<Relisted<T> | undefined> {
        const limits = this.#listing.limits();
        const listed = this.#read.reduce((sum, page) => sum + page.listed, 0);
        const end = endAt(last.end, listed);
        const goesOn = end === 'paged' && this.#listing.full(last.listed);
        if (!goesOn) {
            return this.#done(end !== 'cut' && !this.#listing.holdsMore(listed));
        }
        const items = this.#read.reduce((sum, page) => sum + page.items.length, 0);
        if (items >= limits.mostItems() || this.#asking >= limits.mostPages()) {
            return this.#done(false);
        }
        return { act: 'send', request: this.#ask(this.#asking + 1) };
    }

    /** Every page read, its items in order, whole where they are every item the listing lists. */
    #done(whole: boolean): Step<Relisted<T> | undefined> {
        const most = this.#listing.limits().mostItems();
        const pages = this.#read;
        this.#read = [];
        const items = pages.flatMap((page) => page.items);
        const listed = new Listed(
            items.slice(0, most),
            whole && items.length <= most,
            this.#listing.total(),
        );
        return { act: 'done', found: { listed, validators: pages.map((page) => page.validators) } };
    }
}
