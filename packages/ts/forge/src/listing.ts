// The flow of a listing, page by page, by each page's `Link` to the next, or by the cursor a
// GraphQL connection's page ends at.

import {
    type After,
    Base,
    Cursor,
    type Flow,
    type HttpRequest,
    type HttpResponse,
    NextPageError,
    type Send,
    type Step,
    headerOf,
    linksOf,
    nextPageOf,
    originOf,
    run,
    type Validators,
} from '@nightworksio/lunarlight-http';
import { SecretText } from '@nightworksio/lunarlight-secret';

import type { Api } from './api.ts';
import { checked } from './answer.ts';
import type { Members, Sent } from './body.ts';
import { ForgeError } from './error.ts';
import { type Forge, type Limits, sizedBy } from './forge.ts';
import type { Page, Weighed } from './account.ts';
import { endpoint, graphqlRequest } from './graphql.ts';
import { Moment } from './moment.ts';
import type { OwnedRepository } from './owned.ts';
import type { Package } from './package.ts';
import { Poll } from './poll.ts';
import { maybeNumber, members, root } from './read.ts';
import { Relisting } from './relisted.ts';
import { type Go, Until } from './until.ts';

/**
 * What a listing found: its items, whether they are all the forge lists, and how many it lists,
 * where the forge said.
 */
export class Listed<T> {
    readonly #items: readonly T[];
    readonly #whole: boolean;
    readonly #total: number | undefined;

    /** @internal */
    constructor(items: readonly T[], whole: boolean, total?: number) {
        this.#items = items;
        this.#whole = whole;
        this.#total = total;
    }

    /** The items. */
    items(): readonly T[] {
        return this.#items;
    }

    /**
     * Whether they are every item the forge lists: not where the listing stopped at the most items
     * or pages it reads, with more to read, nor where the forge counts more than its pages listed,
     * as where a proxy drops the `Link` to the next, or lists no more than some number of a kind and
     * the pages reach it.
     */
    whole(): boolean {
        return this.#whole;
    }

    /**
     * How many items the forge said the listing holds, as its first page said: GitHub's
     * `total_count` of a listing that counts them, such as a search, GitLab's `X-Total` of any
     * listing it pages by number, Forgejo's `X-Total-Count` or `total_count`, and a GraphQL
     * connection's `totalCount` where its query asks for it. Nothing where the forge did not say, as GitLab does not of a listing past ten thousand
     * items. It may differ from the items read: they may stop at the most items or pages read, and
     * a forge counts what it lists, which a listing may leave some of out, as GitHub's issues leave
     * out its pull requests.
     */
    total(): number | undefined {
        return this.#total;
    }
}

/**
 * Where a listing stands after a page: `paged` where the next page is found as any listing's is;
 * `last` where it is all the forge lists, as GitHub answers a tree whole, in one page; and `cut`
 * where the forge listed only part of it and lists no more, as GitHub cuts a tree short past its
 * own limit; and a number where the listing holds that many items, as each page of a tree Forgejo
 * pages says, so that the page at which its pages have listed that many is the last, and the next
 * is found as any listing's is until then, and no page past the last is asked for only to list
 * nothing.
 *
 * @internal
 */
export type End = 'paged' | 'last' | 'cut' | number;

/**
 * Where a listing whose pages have listed `listed` items in all stands after a page that ends at
 * `end`: a count of what it holds is its last page once that many are listed, and paged until then.
 *
 * @internal
 */
export function endAt(
    end: End | { readonly after: string },
    listed: number,
): Exclude<End, number> | { readonly after: string } {
    if (typeof end === 'number') {
        return listed >= end ? 'last' : 'paged';
    }
    return end;
}

/**
 * What reads one page of a listing, and where the listing stands after it, `paged` where it does not
 * say.
 */
export type PageReader<T> = (
    forge: Forge,
    body: string,
) => Page<T> | readonly [readonly T[], number, End];

/** What weighs each item one page of a listing lists, as a poll weighs it. */
export type Weigher<T> = (forge: Forge, body: string) => readonly Weighed<T>[];

/**
 * One page of a GraphQL connection: every item it lists, each as a poll weighs it, and the cursor
 * the next page begins after, where the connection says there is a next page.
 *
 * @internal
 */
export interface Graphed<T> {
    readonly weighed: readonly Weighed<T>[];
    readonly after: string | undefined;
    /** How many the whole connection holds, where the page says, as its `totalCount` does. */
    readonly total?: number | undefined;
    /** The items it lists, where they are not weighed, as a caller's connection's are not. */
    readonly items?: readonly T[] | undefined;
}

/**
 * A connection of a GraphQL API: each page asked by `query` with `variables` and the cursor the
 * page before ended at as their `after`, and read by `read`, which finds nothing where the forge
 * has no such listing, or shows none to the token; `polled` where a poll reads it back.
 *
 * @internal
 */
export interface Graph<T> {
    readonly query: string;
    readonly variables: Members;
    readonly read: (forge: Forge, response: HttpResponse) => Graphed<T> | undefined;
    readonly polled?: boolean;
    /**
     * Whether it is asked the newest first, so a poll stops at a page that holds what the poll
     * before had read; one that is not is read whole.
     */
    readonly newestFirst?: boolean;
    /** Whether each page may be asked again where it failed in a way that may pass. */
    readonly repeatable?: boolean;
}

/**
 * How a poll reads a listing back: `weigh` weighs each item a page lists; `since` names the query
 * parameter that asks for the items changed since a moment, where the listing has one;
 * `byChange` is the query that asks for them by when each last changed, newest first, where the
 * forge lists them otherwise unless it is asked so; `byMade` says the listing is read whole at
 * every poll and with no validators, as one whose items are not listed by when each last changed
 * is, as GitHub's packages are; and `untimed` says its items are weighed by their ids alone, as
 * tags are by their names, so a read of them whole remembers every id it may list.
 *
 * @internal
 */
export interface Polling<T> {
    readonly weigh: Weigher<T>;
    readonly since?: string | undefined;
    readonly byChange?: string | undefined;
    readonly byMade?: boolean | undefined;
    readonly untimed?: boolean | undefined;
}

/**
 * One page as a listing reads it: the items it lists that are asked for, every item weighed where
 * a poll reads it, how many it lists in all, and where the listing stands after it, which for a
 * GraphQL connection is the cursor the next page begins after.
 *
 * @internal
 */
export interface Read<T> {
    readonly items: readonly T[];
    readonly weighed: readonly Weighed<T>[];
    readonly listed: number;
    readonly end: End | { readonly after: string };
}

/**
 * The page after one a listing read: the one at a URL below the API, or the page of a GraphQL
 * connection after a cursor.
 *
 * @internal
 */
export type Next = { readonly at: SecretText } | { readonly after: string };

/**
 * The flow of a listing: every item, in the order the forge lists them, page by page, or nothing
 * where the forge has no such repository or owner, or shows none to the token.
 *
 * A listing a forge offers through its GraphQL API alone, as GitLab's vulnerabilities, is asked a
 * page at a time by the cursor the page before ended at, and ends at a page that says there is no
 * next; one whose answer names no such project or connection finds nothing. Every other listing is
 * paged as follows.
 *
 * The next page is the one the page's `Link` names as `next`, read as RFC 8288 writes it, wherever
 * among its links and in whatever case, and only below the API it was asked of, where its token
 * may go: one anywhere else is refused, or ends the listing as one not whole where the limits stop
 * there (`Limits.stopOutside`). Where a page has no `Link` at all, as some of Forgejo's listings do not, the next is
 * asked for by its number: on GitHub and GitLab after a full page, and on Forgejo after any page
 * that lists anything, since Forgejo lists no more than its operator allows, which may be fewer
 * than were asked for. A page that lists nothing ends the listing, and so does one at which the
 * pages have listed as many as each says the listing holds, as a tree Forgejo pages says.
 */
export class Listing<T> implements Flow<Listed<T> | undefined> {
    readonly #api: Api;
    readonly #first: string;
    readonly #read: PageReader<T> | Graph<T>;
    readonly #polling: Polling<T> | undefined;
    /** Whether the caller says it is listed the newest made first, where the forge does not say. */
    #newestFirst = false;
    readonly #absent: number | undefined;
    /**
     * The page last asked for: one the forge led to is held as `nextPageOf` gave it, its origin
     * shown and the rest a secret, since a forge may sign the links it pages with.
     */
    #url: SecretText;
    #pages = 0;
    #found: T[] = [];
    /** How many the listing holds, as its first page said. */
    #total: number | undefined;
    /** How many items the pages read list, those left out among them. */
    #listed = 0;
    /** The most items the forge lists, however many there are. */
    #endsAt: number | undefined;

    /**
     * The listing of `first`, the URL of its first page below `api`, each page read by `read`,
     * which answers the items it lists that are asked for, how many it lists in all, and where the
     * listing stands after it, or which is the GraphQL connection `first` answers; `polling` says
     * how a poll reads it back, where one can; and `absent` is the status, beside `404`, the forge
     * answers a first page with where what it lists is not there.
     *
     * @internal
     */
    constructor(
        api: Api,
        first: string,
        read: PageReader<T> | Graph<T>,
        polling?: Polling<T>,
        absent?: number,
    ) {
        this.#api = api;
        this.#first = first;
        this.#read = read;
        this.#polling = polling;
        this.#absent = absent;
        this.#url = SecretText.of(first);
    }

    /**
     * The listing of `first` that a poll can read back, each page weighed by `weigh`: its items
     * those weighed with one, and all it weighs listed. `since` and `byChange` are as
     * {@link Polling} says.
     *
     * @internal
     */
    static weighing<T>(
        api: Api,
        first: string,
        weigh: Weigher<T>,
        since?: string,
        byChange?: string,
    ): Listing<T> {
        const read = (forge: Forge, body: string): Page<T> => {
            const all = weigh(forge, body);
            return [present(all), all.length];
        };
        return new Listing(api, first, read, { weigh, since, byChange });
    }

    /**
     * The listing of the connection of `api`'s GraphQL API that `graph` asks for, which a poll can
     * read back.
     *
     * @internal
     */
    static graphed<T>(api: Api, graph: Graph<T>): Listing<T> {
        return new Listing(api, endpoint(api), graph);
    }

    /**
     * The same listing, read back by a poll to where the poll that left `cursor` stopped, reading
     * at most `mostPages`, and one where it is none: in place of the most items and pages of the
     * API's limits, which bound a listing read whole. A listing of issues is asked for those
     * changed since the cursor's mark alone, and read to its end, as Forgejo's issues are at a first
     * poll, with no mark to ask since.
     *
     * A poll weighs a release by when it was published, and finds one where the forge lists it
     * ahead of a release the poll before had read. GitHub and Forgejo list releases by when each was
     * made, so a release made long before it was published, as a draft is, sits past releases
     * published since, and where that is past the page the read stops at, the poll does not find
     * it, and the read is not cut for it: nothing in a page says whether a release past it was
     * published since. GitLab lists releases by when each was released, which is the time a poll
     * weighs.
     *
     * An owner's activity is read back by each activity's id, and a repository's alerts by their
     * number and when each last changed: GitHub's asked by when each last changed, and GitLab's
     * vulnerabilities, which GitLab lists by when each was detected, read to the end at every poll.
     *
     * A tag is read back by its name alone: GitLab's asked last changed first and Forgejo's listed
     * newest first, read to a name the poll before read, and GitHub's, listed by name, read whole
     * at every poll with no validators, the next cursor remembering every name the read may list.
     *
     * @throws {ForgeError} `unsupported` where it is not a listing of issues, pull requests,
     *   commits, releases, tags, an owner's activity, a repository's alerts or packages
     * @throws {RangeError} where `mostPages` is no whole number of none or more
     */
    readBack(cursor: Cursor, mostPages: number): Poll<T> {
        const graph = typeof this.#read === 'function' ? undefined : this.#read;
        if (this.#polling === undefined && graph?.polled !== true) {
            throw new ForgeError('unsupported');
        }
        const since = this.#polling?.since;
        const byChange = this.#polling?.byChange;
        // A copy, which the poll pages through as the caller's listing may at once.
        const listing = this.#with(
            byChange === undefined ? this.#first : `${this.#first}&${byChange}`,
        );
        // Forgejo lists issues, the one listing with a `since`, by when each was made, GitLab its
        // vulnerabilities, a listing of a GraphQL connection, by when each was detected, and
        // a listing that says so, as GitHub's packages, in no order a poll can stop at but where the
        // caller says it is the newest first.
        const byMade =
            (graph !== undefined && graph.newestFirst !== true) ||
            (this.#polling?.byMade === true && !this.#newestFirst) ||
            (since !== undefined && this.forge() === 'forgejo');
        // A listing with a `since` is asked for what changed since the cursor's mark, and read whole.
        const mark = since === undefined ? undefined : cursor.mark;
        const whole = mark !== undefined || byMade;
        // A read whole of items with no time tells what is fresh by the ids it remembers, so the
        // next cursor remembers every id it may list.
        const page = this.pageSize();
        const remembered =
            whole && this.#polling?.untimed === true
                ? Math.min(mostPages * page, Number.MAX_SAFE_INTEGER)
                : page;
        const held =
            since === undefined || mark === undefined
                ? listing
                : listing.asking(since, Moment.at(mark).toString());
        // A query is sent by `POST`, which is asked with no validators.
        const before =
            graph === undefined ? cursor : new Cursor(undefined, cursor.mark, cursor.seen);
        return new Poll(held, before, mostPages, whole, !byMade, remembered);
    }

    /**
     * The same listing, read page by page until `rule`, handed each page's items in turn, answers
     * `stop`, reading at most `mostPages`, the first among them, and one where it is none: in place
     * of the most items and pages of the API's limits, as {@link Listing.readBack} reads, since the
     * caller says how far to read.
     *
     * What it found says whether the rule stopped it, whether it read every item the forge lists,
     * and whether it was cut before either, as {@link Sought} has them.
     *
     * @throws {RangeError} where `mostPages` is no whole number of none or more
     */
    until(mostPages: number, rule: (items: readonly T[]) => Go): Until<T> {
        // A copy, which the read pages through as the caller's listing may at once.
        return new Until(this.#with(this.#first), mostPages, rule);
    }

    /**
     * The same listing, asked again by `validators`, those each of its pages was answered with when
     * it was last listed, the first page's first, as a relisting hands them back: a poll of a
     * listing that is not by when each item last changed, which reads every page again only where
     * one changed. Given none, it is listed whole as any listing is.
     *
     * @throws {ForgeError} `unsupported` where the listing is of a GraphQL connection, which is
     *   asked by `POST` and carries no validators
     */
    relisted(validators: readonly Validators[]): Relisting<T> {
        if (this.ofGraph()) {
            throw new ForgeError('unsupported');
        }
        return new Relisting(this.#with(this.#first), validators);
    }

    /**
     * The same listing, of the issues changed at `moment` or since alone: GitHub's and Forgejo's
     * `since`, GitLab's `updated_after`, each of which lists an issue changed at the moment itself.
     *
     * @throws {ForgeError} `unsupported` where it is not a listing of issues
     * @throws {RangeError} where `moment` is an Invalid Date, which is no moment
     */
    since(moment: Moment | Date): Listing<T> {
        const since = this.#polling?.since;
        if (since === undefined) {
            throw new ForgeError('unsupported');
        }
        const at = moment instanceof Moment ? moment : Moment.of(moment);
        return this.asking(since, at.toString());
    }

    /**
     * The same listing, without the issues GitLab keeps confidential: its `confidential=false`, so
     * the forge leaves them out and they never reach the caller, rather than the caller dropping
     * them by `Issue.confidential` once they have. On GitHub and Forgejo the listing is the same
     * listing: neither keeps an issue confidential, so it holds none, and a caller that polls
     * several forges asks the same of each.
     *
     * @throws {ForgeError} `unsupported` where it is not a listing of issues
     */
    withoutConfidential(): Listing<T> {
        if (this.#polling?.since === undefined) {
            throw new ForgeError('unsupported');
        }
        return this.forge() === 'gitlab' ? this.asking('confidential', 'false') : this;
    }

    /**
     * The same listing, which the caller says is the newest published first: a poll of it stops at the
     * page that reaches what the poll before had read, and asks its first page with the cursor's
     * validators, so a poll that finds nothing new is one request, which the forge answers that
     * nothing changed.
     *
     * GitLab, asked so, and Forgejo list packages the newest first, and are read back so whatever is
     * said. GitHub's documentation names no order for a package's versions, though each example it
     * shows lists the newest first, and none for an owner's packages. So a poll of either reads the
     * listing whole unless this is said. Where it is said of a listing in another order, a poll
     * passes over what was published since on a page past the one it stops at.
     */
    newestFirst(this: Listing<Package>): Listing<Package> {
        const said = this.#with(this.#first);
        said.#newestFirst = true;
        return said;
    }

    /**
     * The same listing, a GitLab group's with the projects of each of its subgroups, however deep,
     * as GitLab's `includeSubgroups` asks. On GitHub and Forgejo the listing is the same listing: an
     * owner there holds no other owner, so there is nothing below it to list.
     */
    withSubgroups(this: Listing<OwnedRepository>): Listing<OwnedRepository> {
        return this.forge() === 'gitlab' && !this.ofGraph()
            ? this.askingAnew('include_subgroups', 'true')
            : this.varied('subgroups', true);
    }

    /**
     * The same listing, its GraphQL query asked with `value` as its variable `name`, where the query
     * names that variable: a listing whose query does not, or that is no GraphQL connection, is the
     * same listing.
     *
     * @internal
     */
    varied(name: string, value: Sent): Listing<T> {
        const read = this.#read;
        if (typeof read === 'function' || !(name in read.variables)) {
            return this;
        }
        const variables = { ...read.variables, [name]: value };
        return new Listing(this.#api, this.#first, { ...read, variables }, this.#polling);
    }

    /**
     * The same listing, of which the forge lists at most `most` items, however many there are.
     *
     * @internal
     */
    endingAt(most: number): Listing<T> {
        const listing = this.#with(this.#first);
        listing.#endsAt = most;
        return listing;
    }

    /**
     * The same listing, its first page asking for `name=value` too.
     *
     * @internal
     */
    asking(name: string, value: string): Listing<T> {
        return this.#with(`${this.#first}&${name}=${value}`);
    }

    /**
     * The same listing, its first page asking for `name=value` in place of what it asked `name` for,
     * which is never the first it asks, how many a page lists.
     *
     * @internal
     */
    askingAnew(name: string, value: string): Listing<T> {
        const kept = this.#first.split('&').filter((pair) => !pair.startsWith(`${name}=`));
        return this.#with([...kept, `${name}=${value}`].join('&'));
    }

    start(): HttpRequest {
        this.#pages = 1;
        this.#url = SecretText.of(this.#first);
        this.#found = [];
        this.#total = undefined;
        return this.#request(this.#url, undefined);
    }

    /**
     * @throws {ForgeError} where the forge refuses a page, answers one that is too long or not a
     *   listing, or names a next page that cannot be read or is outside its API; where a GraphQL
     *   answer lists errors, which `declined` says; and `malformed` where it says there is a next
     *   page but names no cursor for it
     */
    answer(response: HttpResponse): Step<Listed<T> | undefined> {
        const page = this.read(response, false);
        if (page === undefined) {
            return { act: 'done', found: undefined };
        }
        // One at a time, not spread into one call, which throws past the engine's count of
        // arguments, and no further than one past the most items, whatever one page holds: the
        // one more is what tells the listing it is not whole.
        const most = this.#api.readWithin().mostItems();
        for (const item of page.items.slice(0, most + 1 - this.#found.length)) {
            this.#found.push(item);
        }
        const next = this.after(response, page.end, page.listed);
        if (next === 'end' || next === 'unfollowed') {
            return { act: 'done', found: this.#done(next === 'end') };
        }
        const limits = this.#api.readWithin();
        if (this.#found.length >= limits.mostItems() || this.#pages >= limits.mostPages()) {
            return { act: 'done', found: this.#done(false) };
        }
        return { act: 'send', request: this.follow(next.page) };
    }

    run(send: Send): Promise<Listed<T> | undefined> {
        return run(this, send);
    }

    /**
     * The forge it lists from.
     *
     * @internal
     */
    forge(): Forge {
        return this.#api.forge();
    }

    /**
     * Whether the page last asked for is the first.
     *
     * @internal
     */
    onFirst(): boolean {
        return this.#pages === 1;
    }

    /**
     * The request for `next`, the page after the one last asked for.
     *
     * @internal
     */
    follow(next: Next): HttpRequest {
        this.#pages++;
        if ('at' in next) {
            this.#url = next.at;
            return this.#request(next.at, undefined);
        }
        return this.#request(this.#url, next.after);
    }

    /**
     * The page `response` answered, every item it lists weighed where `weighing`, as a poll reads
     * it, or else its items alone, how many the listing holds kept where the first page says; or
     * nothing where the forge has no such listing, or shows none to
     * the token: a first page not there, or a first GraphQL answer that names no such project or
     * connection, or says what it asks of is not there.
     *
     * @internal
     * @throws {ForgeError} where the forge refuses the page, or answers one that is too long or not
     *   a listing, or a GraphQL answer that lists other errors; `missing` where a later GraphQL
     *   answer names no such project or connection, or says what it asks of is not there, so that
     *   the pages read before it are not taken for the whole listing, nor thrown away as if there
     *   were none
     */
    read(response: HttpResponse, weighing: boolean): Read<T> | undefined {
        const forge = this.#api.forge();
        const read = this.#read;
        if (typeof read !== 'function') {
            const graphed = read.read(forge, response);
            if (graphed === undefined) {
                if (this.onFirst()) {
                    return undefined;
                }
                throw new ForgeError('missing');
            }
            const weighed = graphed.weighed;
            const listed = (graphed.items ?? weighed).length;
            this.#count(listed, graphed.total);
            const end: Read<T>['end'] =
                graphed.after === undefined ? 'last' : { after: graphed.after };
            const items = graphed.items ?? (weighing ? [] : present(weighed));
            return { items, weighed, listed, end };
        }
        const { status } = response;
        if (this.onFirst() && (status === 404 || status === this.#absent)) {
            return undefined;
        }
        const body = checked(forge, response);
        const weigh = this.#polling?.weigh;
        if (weighing && weigh !== undefined) {
            const weighed = weigh(forge, body);
            this.#count(weighed.length, counted(forge, response, body));
            return { items: [], weighed, listed: weighed.length, end: 'paged' };
        }
        const [items, listed, end = 'paged'] = read(forge, body);
        this.#count(listed, counted(forge, response, body));
        return { items, weighed: [], listed, end };
    }

    /**
     * How many the listing holds, as its first page said.
     *
     * @internal
     */
    total(): number | undefined {
        return this.#total;
    }

    /**
     * Counts the `listed` items of the page read, and keeps `total` as how many the listing holds
     * where the page is the first.
     */
    #count(listed: number, total: number | undefined): void {
        if (this.onFirst()) {
            this.#listed = 0;
            this.#total = total;
        }
        this.#listed += listed;
    }

    /**
     * Whether the forge says or is known to hold more than the `listed` items its pages listed, at
     * the page that leads to no next.
     *
     * @internal
     */
    holdsMore(listed: number): boolean {
        const counted = this.#total !== undefined && listed < this.#total;
        return counted || (this.#endsAt !== undefined && listed >= this.#endsAt);
    }

    /**
     * Where the listing goes after the page `response` answered, which its reader read to `end`
     * and `listed` items in all: on to the page after it; to its end; or nowhere it can follow,
     * where the forge listed only part of it and lists no more, as {@link Listing.holdsMore} says
     * too, or where its next page is outside the API and the limits stop there, as
     * `Limits.stopOutside` says.
     *
     * @internal
     * @throws {ForgeError} where the page names a next page that cannot be read, or one outside its
     *   API where the limits do not stop there
     */
    after(response: HttpResponse, end: Read<T>['end'], listed: number): After<Next> {
        const at = endAt(end, this.#listed);
        if (at === 'cut') {
            return 'unfollowed';
        }
        if (typeof at === 'object') {
            return { page: { after: at.after } };
        }
        const next = at === 'last' ? undefined : this.#next(response, listed);
        if (next === undefined) {
            return this.holdsMore(this.#listed) ? 'unfollowed' : 'end';
        }
        return next === 'unfollowed' ? next : { page: { at: next } };
    }

    /**
     * How many items the first page asks for, read from its URL, so that a full page is told by the
     * number that was asked for whatever listing asks for one of its own; nothing where the URL
     * names none.
     */
    #asked(): number | undefined {
        const named = `${sizedBy(this.forge())}=`;
        const size = this.#first.split(/[?&]/u).find((pair) => pair.startsWith(named));
        return size === undefined ? undefined : Number(size.slice(named.length));
    }

    /**
     * How many items a page lists at most: as many as it asks for, which a GraphQL connection asks in
     * its variables, and as many ids as a poll's next cursor remembers.
     *
     * @internal
     */
    pageSize(): number {
        return this.#asked() ?? this.#api.readWithin().pageOn(this.#api.forge());
    }

    /**
     * Whether a page that lists `listed` items in all may have a page after it, where no `Link`
     * says: on GitHub and GitLab a full page, which is any that lists anything where none was asked
     * for a size, and on Forgejo any page that lists anything, as Forgejo lists no more than its
     * operator allows, which may be fewer than were asked for.
     *
     * @internal
     */
    full(listed: number): boolean {
        const full = this.forge() === 'forgejo' ? undefined : this.#asked();
        return listed >= (full ?? 1);
    }

    /**
     * Whether the listing is of a GraphQL connection, which is asked by the cursor each page ends at
     * and has no numbered pages.
     *
     * @internal
     */
    ofGraph(): boolean {
        return typeof this.#read !== 'function';
    }

    /**
     * The request for the page numbered `number`, the first where it is one, asked by its number as
     * a page with no `Link` is, and the listing held at that page: what the page's answer is read
     * as, as {@link Listing.read} reads it, a first page not there finding nothing.
     *
     * @internal
     */
    numbered(number: number): HttpRequest {
        this.#pages = number;
        this.#url = SecretText.of(
            number <= 1 ? this.#first : `${this.#first}&page=${String(number)}`,
        );
        return this.#request(this.#url, undefined);
    }

    /**
     * The limits the listing is read within.
     *
     * @internal
     */
    limits(): Limits {
        return this.#api.readWithin();
    }

    /**
     * The page after the one `response` answered, which listed `listed` items in all: none after a
     * page that listed none, and one `unfollowed` where it is outside the API and the limits stop
     * there.
     */
    #next(response: HttpResponse, listed: number): SecretText | 'unfollowed' | undefined {
        if (listed === 0) {
            return undefined;
        }
        const outside = (origin: string | undefined): 'unfollowed' => {
            if (this.#api.readWithin().stopsOutside()) {
                return 'unfollowed';
            }
            throw new ForgeError('elsewhere', { origin });
        };
        let named: SecretText | undefined;
        try {
            named = nextPageOf(response, this.#url.expose());
        } catch (error) {
            if (error instanceof NextPageError) {
                return outside(error.origin);
            }
            throw new ForgeError('bad_link');
        }
        if (named !== undefined) {
            const url = named.expose();
            return this.#below(url) ? named : outside(originOf(url));
        }
        // The links were read whole to find no next page among them.
        return linksOf(response).length === 0 && this.full(listed)
            ? SecretText.of(`${this.#first}&page=${String(this.#pages + 1)}`)
            : undefined;
    }

    /**
     * The request for the page at `url`, or, of a GraphQL connection, for the page after the
     * cursor `after`, the first where it is none.
     */
    #request(url: SecretText, after: string | undefined): HttpRequest {
        const read = this.#read;
        if (typeof read === 'function') {
            return this.#api.request('GET', url);
        }
        const request = graphqlRequest(this.#api, read.query, {
            ...read.variables,
            after: after ?? null,
        });
        return read.repeatable === true ? request.with({ repeatable: true }) : request;
    }

    /** The same listing, its first page at `first`, and none of its pages read. */
    #with(first: string): Listing<T> {
        const listing = new Listing(this.#api, first, this.#read, this.#polling, this.#absent);
        listing.#endsAt = this.#endsAt;
        return listing;
    }

    /**
     * Whether `url` is below the API. Its base was read as the caller allowed when it was given: it
     * is read here again only to tell what is below it.
     */
    #below(url: string): boolean {
        return Base.new(this.#api.base(), 'allowed').holds(url);
    }

    /**
     * The items the pages read so far list, for a flow that looks at each page as it comes and
     * stops at what it looks for, without reading the rest.
     *
     * @internal
     */
    soFar(): readonly T[] {
        return this.#found;
    }

    /** What was found, whole where it is every item the forge lists. */
    #done(whole: boolean): Listed<T> {
        const most = this.#api.readWithin().mostItems();
        const found = this.#found;
        this.#found = [];
        return new Listed(found.slice(0, most), whole && found.length <= most, this.#total);
    }
}

/** The header each forge that has one counts a listing paged by number in. */
const TOTALS: Partial<Record<Forge, string>> = { gitlab: 'x-total', forgejo: 'x-total-count' };

/**
 * How many items a listing paged by number holds, where `response`, its first page, says: by
 * GitLab's `X-Total`, Forgejo's `X-Total-Count`, or the `total_count` of a page that is an object,
 * as GitHub's is and some of Forgejo's.
 */
function counted(forge: Forge, response: HttpResponse, body: string): number | undefined {
    const named = TOTALS[forge];
    return (named === undefined ? undefined : totalIn(response, named)) ?? totalCount(body);
}

/** The `total_count` of the object `body` is, where it is one that says it. */
function totalCount(body: string): number | undefined {
    try {
        return maybeNumber(members(root(body)), 'total_count');
    } catch {
        // A page that is a list says none, and a count that is no number says nothing.
        return undefined;
    }
}

/**
 * How many items the header `name` of `response` says a listing holds: a whole number of none or
 * more, no larger than 2^53 − 1, written in decimal digits alone. GitLab leaves its own out, or
 * empty, of a listing past ten thousand items, which it does not count.
 */
function totalIn(response: HttpResponse, name: string): number | undefined {
    const written = headerOf(response, name);
    if (written === undefined || !/^\d+$/u.test(written)) {
        return undefined;
    }
    const total = Number(written);
    return total > Number.MAX_SAFE_INTEGER ? undefined : total;
}

/** The items of those `weighed` that are asked for: each weighed with one. */
function present<T>(weighed: readonly Weighed<T>[]): T[] {
    return weighed.flatMap(([, item]) => (item === undefined ? [] : [item]));
}
