// A listing read back by a poll to where the poll before stopped, as http's `Polled` holds what it
// found. A listing of issues is asked for what changed since the cursor's mark alone, as each forge
// can ask, and read whole: Forgejo lists issues by when each was made, not by when it last changed,
// so an issue made long ago and changed since is listed past ones the poll before had read. GitHub
// and GitLab list them by when each last changed, where the read whole costs at most a page more.
// A first poll of Forgejo's issues has no mark to ask since, and is read whole all the same: its
// first page holds the issues made last, not those changed last, so the mark it left would be the
// newest change on that page and not in the repository, and the next poll would find as fresh an
// issue that changed before the first.
//
// A first page that did not change says nothing past it did only where the listing is by when each
// item last changed, newest first. So a listing of issues held to what changed since the mark is
// asked for with the cursor's validators on GitHub and GitLab, whose answer that nothing changed
// ends the poll, and a listing of Forgejo's issues with none, at a first poll too: where more than
// a page changed at the mark or since, an issue made long ago and changed since sits past a first
// page that did not change.
//
// A listing of commits is by their dates, which their authors' clocks wrote: a merge of commits
// dated before the head the poll before read lists them past that head, on a page the read may stop
// before. So a read of commits is cut where a commit it found names a parent it neither listed nor
// had read before, as nothing then proves it reached what the poll before had read. A parent older
// than the ids a cursor remembers cuts it too, though nothing may be missing.
//
// An owner's activity is weighed by its id alone, as a commit is by its sha: a thing that happened
// never changes, and GitHub lists an event up to hours after it happened, so one listed late
// carries a time before what the poll before read, and would pass for read by its time. It is found
// where it is listed on a page the read reaches; past that page it is not, and nothing says so.
//
// A security alert is weighed by its number and when it last changed. A poll asks GitHub for a
// tool's alerts by when each last changed, newest first, which GitHub lists them by where it is
// asked, so the read stops at an alert the poll before had read as a read of issues does. GitLab
// lists its vulnerabilities by when each was detected, and its GraphQL API asks no other order and
// nothing changed since, so a vulnerability detected long ago and resolved since sits past those
// the poll before had read: the listing is read whole, as Forgejo's issues are, and asked with no
// validators, which a query sent by `POST` carries none of.
//
// A caller that keeps a record of its own of what it has announced, by an identity of its own,
// reads a poll `every` way: it hands back each item the pages it read listed, `Judged` fresh or not
// by the cursor, as often as they listed it, and the caller sorts them by its record. It reads the
// same pages, and leaves the same cursor, as the poll that hands back the fresh ones alone.

import {
    type Cursor,
    type Flow,
    type HttpRequest,
    type HttpResponse,
    Polled,
    ReadBack,
    type Send,
    Stamped,
    type Step,
    run,
} from '@nightworksio/lunarlight-http';

import { Commit } from './items.ts';
import type { Listing } from './listing.ts';

/**
 * An item a page of a poll's listing listed, and whether it is fresh: one the poll before had not
 * read, as the cursor it read with knows.
 */
export class Judged<T> {
    /** The item. */
    readonly item: T;
    /**
     * Whether the poll before had not read it, as its cursor knows: made or changed past the
     * cursor's mark, or at it with an id the cursor had not seen.
     */
    readonly fresh: boolean;

    /** @internal */
    constructor(item: T, fresh: boolean) {
        this.item = item;
        this.fresh = fresh;
    }
}

/**
 * The flow of a listing read back by a poll: the items made or changed since the poll that left
 * its cursor, in the order the forge listed them, or nothing where the forge has no such
 * repository, or shows none to the token.
 *
 * Its first page asks only for what changed since the cursor's validators, and a `304` to it finds
 * nothing, the cursor kept, but where the cursor holds none, a `304` is refused, as nobody asked for
 * it; a Forgejo listing of issues and GitLab's vulnerabilities are asked with
 * none, as the module comment says. Each page after is the one the listing names next, as
 * {@link Listing} finds it, read while the last held nothing the poll before had read, or, for
 * issues held to what changed since the mark, for Forgejo's at a first poll and for GitLab's
 * vulnerabilities, to the listing's end. An item the listing leaves out, as
 * GitHub's issues leave out its pull requests, is weighed all the same. A read of commits is cut
 * where a commit found names a parent the read neither listed nor had read before. A page the forge
 * refuses is refused as the listing refuses it, and the caller polls again with the cursor it had.
 *
 * The next cursor remembers as many ids as a page lists: every item but a commit and an activity is
 * weighed by its time, and one read back by its id alone is found among the first page's of the
 * poll before.
 */
export class Poll<T> implements Flow<Polled<T> | undefined> {
    readonly #listing: Listing<T>;
    readonly #before: Cursor;
    readonly #most: number;
    /**
     * Whether the listing is read whole: where it is held to what changed since the cursor's mark, or
     * listed by when each was made.
     */
    readonly #whole: boolean;
    /**
     * Whether the first page is asked with the cursor's validators: not where the listing is by when
     * each was made, as Forgejo lists issues.
     */
    readonly #conditional: boolean;
    #read: ReadBack;
    #found: Judged<T>[] = [];
    /** How many ids the next cursor remembers. */
    readonly #remembered: number;
    /** Whether {@link Poll.every} took the poll over, which then reads no page itself. */
    #taken = false;

    /**
     * @internal
     * @throws {RangeError} where `mostPages` is no whole number of none or more
     */
    constructor(
        listing: Listing<T>,
        before: Cursor,
        mostPages: number,
        whole: boolean,
        conditional: boolean,
        remembered: number,
    ) {
        this.#listing = listing;
        this.#before = before;
        this.#most = mostPages;
        this.#whole = whole;
        this.#conditional = conditional;
        this.#remembered = remembered;
        this.#read = this.#reading();
    }

    /**
     * The same poll, handing back every item the pages it read listed, each judged fresh or not by
     * the cursor, for a caller that sorts them by a record of its own, as {@link Every} says.
     *
     * The poll is taken over: it reads nothing itself after, so no two flows read each other's
     * pages.
     *
     * @throws {TypeError} where the poll was taken over before
     */
    every(): Every<T> {
        this.#held();
        this.#taken = true;
        return new Every(
            () => this.#start(),
            (response) => this.#step(response, true, (judged) => judged),
        );
    }

    /** @throws {TypeError} where {@link Poll.every} took the poll over */
    start(): HttpRequest {
        this.#held();
        return this.#start();
    }

    /**
     * @throws {ForgeError} where the forge refuses a page, answers one that is too long or not a
     *   listing, or names a next page that cannot be read or is outside its API
     * @throws {TypeError} where {@link Poll.every} took the poll over
     */
    answer(response: HttpResponse): Step<Polled<T> | undefined> {
        this.#held();
        return this.#step(response, false, (judged) => judged.item);
    }

    run(send: Send): Promise<Polled<T> | undefined> {
        return run(this, send);
    }

    /** Refuses a poll {@link Poll.every} took over. */
    #held(): void {
        if (this.#taken) {
            throw new TypeError('the poll was taken over by every()');
        }
    }

    /** The request for the first page, the read begun again. */
    #start(): HttpRequest {
        this.#read = this.#reading();
        this.#found = [];
        return this.#read.asked(this.#listing.start());
    }

    /**
     * What `response` comes to: each item it lists kept where it is fresh, or kept judged where
     * `every` item is, and then the next page asked for, or what was found, each item as `hand`
     * makes it.
     *
     * @throws {ForgeError} as {@link Poll.answer} says
     */
    #step<U>(
        response: HttpResponse,
        every: boolean,
        hand: (judged: Judged<T>) => U,
    ): Step<Polled<U> | undefined> {
        if (this.#read.unchanged(response)) {
            this.#read.page(response, []);
            return this.#done(hand);
        }
        const page = this.#listing.read(response, true);
        if (page === undefined) {
            return { act: 'done', found: undefined };
        }
        const onward = this.#read.page(
            response,
            page.weighed.map(([stamp]) => stamp),
        );
        for (const [stamp, item] of page.weighed) {
            if (item === undefined) {
                continue;
            }
            if (every) {
                // Judged by the cursor alone, each time it is listed.
                this.#found.push(new Judged(item, !this.#before.knows(stamp)));
            } else if (this.#read.fresh(stamp)) {
                // An item the forge listed on two pages, as it moved while they were read, is found
                // once.
                this.#found.push(new Judged(item, true));
            }
        }
        if (!onward) {
            return this.#done(hand);
        }
        const next = this.#read.onward(this.#listing.after(response, page.end, page.listed));
        if (next === undefined) {
            return this.#done(hand);
        }
        return { act: 'send', request: this.#listing.follow(next) };
    }

    /**
     * The read of the listing, and of every page where it is read whole. One held to what changed
     * since the mark is by when each item last changed, so where its first page did not change,
     * nothing past it did, and it is asked with the validators all the same.
     */
    #reading(): ReadBack {
        if (!this.#whole) {
            return new ReadBack(this.#before, this.#most);
        }
        const read = ReadBack.whole(this.#before, this.#most);
        return this.#conditional ? read.conditional() : read;
    }

    /**
     * What was found, each item as `hand` makes it: cut where a fresh item follows one the read
     * neither listed nor had read before, as nothing proves it reached what the poll before had
     * read. A first poll has nothing to reach.
     */
    #done<U>(hand: (judged: Judged<T>) => U): Step<Polled<U> | undefined> {
        const read = this.#read;
        const before = this.#before;
        const unread = (id: string): boolean =>
            !read.listed(id) && !before.knows(new Stamped(id, undefined));
        const fresh = this.#found.filter((judged) => judged.fresh);
        if (before.readsBack() && fresh.flatMap((judged) => followed(judged.item)).some(unread)) {
            read.cutShort();
        }
        const found = this.#read.polled(this.#found.map(hand), this.#remembered);
        this.#found = [];
        return { act: 'done', found };
    }
}

/**
 * The flow of a listing read back by a poll that hands back every item the pages it read listed,
 * each {@link Judged} fresh or not, as {@link Poll.every} makes it.
 *
 * It reads the pages the {@link Poll} it was made from reads, and leaves the same cursor, cut where
 * that is. What it finds is the http package's `Polled` of those items: in the order the forge
 * listed them, an item the forge listed on two pages, as it moved while they were read, as often as
 * it listed it, each judged by the cursor alone, so a caller that tells them apart by an identity of
 * its own keeps whichever it likes. An item the listing leaves out, as GitHub's issues leave out its
 * pull requests, is weighed and not handed back. Nothing where the forge has no such repository, or
 * shows none to the token.
 */
export class Every<T> implements Flow<Polled<Judged<T>> | undefined> {
    readonly #start: () => HttpRequest;
    readonly #answer: (response: HttpResponse) => Step<Polled<Judged<T>> | undefined>;

    /** @internal */
    constructor(
        start: () => HttpRequest,
        answer: (response: HttpResponse) => Step<Polled<Judged<T>> | undefined>,
    ) {
        this.#start = start;
        this.#answer = answer;
    }

    start(): HttpRequest {
        return this.#start();
    }

    /** @throws {ForgeError} as {@link Poll.answer} says */
    answer(response: HttpResponse): Step<Polled<Judged<T>> | undefined> {
        return this.#answer(response);
    }

    run(send: Send): Promise<Polled<Judged<T>> | undefined> {
        return run(this, send);
    }
}

/** The ids of the items `item` follows: a commit's parents, and none of any other item. */
function followed(item: unknown): readonly string[] {
    return item instanceof Commit ? item.parents() : [];
}
