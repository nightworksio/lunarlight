// The flow of a listing, page by page.

import {
    Base,
    type Flow,
    type HttpRequest,
    type HttpResponse,
    NextPageError,
    type Send,
    type Step,
    linksOf,
    nextPageOf,
    originOf,
    run,
} from '@nightworksio/lunarlight-http';
import { SecretText } from '@nightworksio/lunarlight-secret';

import type { Repository } from './api.ts';
import { checked } from './answer.ts';
import { ForgeError } from './error.ts';
import type { Forge } from './forge.ts';
import type { Page } from './account.ts';
import { Moment } from './moment.ts';

/** What a listing found: its items, and whether they are all the forge lists. */
export class Listed<T> {
    readonly #items: readonly T[];
    readonly #whole: boolean;

    /** @internal */
    constructor(items: readonly T[], whole: boolean) {
        this.#items = items;
        this.#whole = whole;
    }

    /** The items. */
    items(): readonly T[] {
        return this.#items;
    }

    /**
     * Whether they are every item the forge lists: not where the listing stopped at the most items
     * or pages it reads, with more to read.
     */
    whole(): boolean {
        return this.#whole;
    }
}

/**
 * Where a listing stands after a page: `paged` where the next page is found as any listing's is;
 * `last` where it is all the forge lists, as GitHub answers a tree whole, in one page; and `cut`
 * where the forge listed only part of it and lists no more, as GitHub cuts a tree short past its
 * own limit.
 *
 * @internal
 */
export type End = 'paged' | 'last' | 'cut';

/** What reads one page of a listing, and where the listing stands after it, `paged` where it does not say. */
type PageReader<T> = (forge: Forge, body: string) => Page<T> | readonly [readonly T[], number, End];

/**
 * The flow of a listing: every item, in the order the forge lists them, page by page, or nothing
 * where the forge has no such repository, or shows none to the token.
 *
 * The next page is the one the page's `Link` names as `next`, read as RFC 8288 writes it, wherever
 * among its links and in whatever case, and only below the API it was asked of, where its token
 * may go. Where a page has no `Link` at all, as some of Forgejo's listings do not, the next is
 * asked for by its number: on GitHub and GitLab after a full page, and on Forgejo after any page
 * that lists anything, since Forgejo lists no more than its operator allows, which may be fewer
 * than were asked for. A page that lists nothing ends the listing.
 */
export class Listing<T> implements Flow<Listed<T> | undefined> {
    readonly #repository: Repository;
    readonly #first: string;
    readonly #read: PageReader<T>;
    readonly #since: string | undefined;
    /**
     * The page last asked for: one the forge led to is held as `nextPageOf` gave it, its origin
     * shown and the rest a secret, since a forge may sign the links it pages with.
     */
    #url: SecretText;
    #pages = 0;
    #found: T[] = [];

    /**
     * The listing of `first`, the URL of its first page, each page read by `read`, which answers
     * the items it lists that are asked for, how many it lists in all, and where the listing stands
     * after it; `since` names the query
     * parameter that asks for the items changed since a moment, where the listing has one.
     *
     * @internal
     */
    constructor(repository: Repository, first: string, read: PageReader<T>, since?: string) {
        this.#repository = repository;
        this.#first = first;
        this.#read = read;
        this.#since = since;
        this.#url = SecretText.of(first);
    }

    /**
     * The same listing, of the issues changed since `moment` alone: GitHub's and Forgejo's
     * `since`, GitLab's `updated_after`.
     *
     * @throws {ForgeError} `unsupported` where it is not a listing of issues
     * @throws {RangeError} where `moment` is an Invalid Date, which is no moment
     */
    since(moment: Moment | Date): Listing<T> {
        if (this.#since === undefined) {
            throw new ForgeError('unsupported');
        }
        const at = moment instanceof Moment ? moment : Moment.of(moment);
        return this.asking(this.#since, at.toString());
    }

    /**
     * The same listing, its first page asking for `name=value` too.
     *
     * @internal
     */
    asking(name: string, value: string): Listing<T> {
        const first = `${this.#first}&${name}=${value}`;
        return new Listing(this.#repository, first, this.#read, this.#since);
    }

    start(): HttpRequest {
        this.#pages = 1;
        this.#url = SecretText.of(this.#first);
        this.#found = [];
        return this.#page(this.#url);
    }

    /**
     * @throws {ForgeError} where the forge refuses a page, answers one that is too long or not a
     *   listing, or names a next page that cannot be read or is outside its API
     */
    answer(response: HttpResponse): Step<Listed<T> | undefined> {
        if (this.#pages === 1 && response.status === 404) {
            return { act: 'done', found: undefined };
        }
        const forge = this.#repository.forge();
        const [items, listed, end = 'paged'] = this.#read(forge, checked(forge, response));
        this.#found.push(...items);
        if (end === 'cut') {
            return { act: 'done', found: this.#done(false) };
        }
        const limits = this.#repository.api().readWithin();
        const next = listed === 0 || end === 'last' ? undefined : this.#next(response, listed);
        if (next === undefined) {
            return { act: 'done', found: this.#done(true) };
        }
        if (this.#found.length >= limits.mostItems() || this.#pages >= limits.mostPages()) {
            return { act: 'done', found: this.#done(false) };
        }
        this.#pages++;
        this.#url = next;
        return { act: 'send', request: this.#page(next) };
    }

    run(send: Send): Promise<Listed<T> | undefined> {
        return run(this, send);
    }

    /** A request for the page at `url`. */
    #page(url: SecretText): HttpRequest {
        return this.#repository.api().request('GET', url);
    }

    /** The page after the one `response` answered, which listed `listed` items in all. */
    #next(response: HttpResponse, listed: number): SecretText | undefined {
        let named: SecretText | undefined;
        try {
            named = nextPageOf(response, this.#url.expose());
        } catch (refused) {
            throw refused instanceof NextPageError
                ? new ForgeError('elsewhere', { origin: refused.origin })
                : new ForgeError('bad_link');
        }
        if (named !== undefined) {
            const url = named.expose();
            if (!this.#below(url)) {
                throw new ForgeError('elsewhere', { origin: originOf(url) });
            }
            return named;
        }
        const forge = this.#repository.forge();
        const limits = this.#repository.api().readWithin();
        const full = forge === 'forgejo' || listed >= limits.pageOn(forge);
        // The links were read whole to find no next page among them.
        return linksOf(response).length === 0 && full
            ? SecretText.of(`${this.#first}&page=${String(this.#pages + 1)}`)
            : undefined;
    }

    /**
     * Whether `url` is below the API. Its base was read as the caller allowed when it was given: it
     * is read here again only to tell what is below it.
     */
    #below(url: string): boolean {
        return Base.new(this.#repository.api().base(), 'allowed').holds(url);
    }

    /** What was found, whole where it is every item the forge lists. */
    #done(whole: boolean): Listed<T> {
        const most = this.#repository.api().readWithin().mostItems();
        const found = this.#found;
        this.#found = [];
        return new Listed(found.slice(0, most), whole && found.length <= most);
    }
}
