// The logins of a text of many addresses, read once. What follows an address's `://` is looked
// through for the end of its host, a `:`, an `@` and white space, each of which may stand far behind
// it. A text is a stranger's, so where each stands is kept from one address to the next, and no
// character is looked at once for every address in front of it.

import { isWhite } from '@nightworksio/lunarlight-bytes';

/** Where in a text the next of what is looked for is, asked for places that only grow. */
class Ahead {
    /** How many characters were looked at. */
    looked = 0;
    readonly #text: string;
    readonly #sought: string | ((unit: string) => boolean);
    #at = -1;

    constructor(text: string, sought: string | ((unit: string) => boolean)) {
        this.#text = text;
        this.#sought = sought;
    }

    /** Where the first from `start` on is, or the length of the text. */
    first(start: number): number {
        if (this.#at < start) {
            this.#at = this.#find(start);
            this.looked += this.#at - start + 1;
        }
        return this.#at;
    }

    #find(start: number): number {
        const sought = this.#sought;
        if (typeof sought === 'string') {
            const at = this.#text.indexOf(sought, start);
            return at < 0 ? this.#text.length : at;
        }
        let at = start;
        while (at < this.#text.length && !sought(this.#text.charAt(at))) {
            at += 1;
        }
        return at;
    }
}

/** Where the last `@` in front of an end is, looked for once for each end. */
class LastAt {
    /** How many characters were looked at. */
    looked = 0;
    readonly #text: string;
    #ends = -1;
    #at = -1;

    constructor(text: string) {
        this.#text = text;
    }

    /** The last `@` from `start` to `ends`. */
    within(start: number, ends: number): number | undefined {
        if (this.#ends !== ends) {
            const found = this.#text.slice(start, ends).lastIndexOf('@');
            this.#at = found < 0 ? -1 : start + found;
            this.#ends = ends;
            this.looked += ends - start;
        }
        return this.#at < start ? undefined : this.#at;
    }
}

/** Whether `unit` starts an address's path, query or fragment. */
export function opensPath(unit: string): boolean {
    return '/?#'.includes(unit);
}

/**
 * The logins in a text, each asked for by where an address's `://` ends, for places that only grow.
 *
 * Where a segment ends is asked ahead of them. After an escaped `@` that closes no login, since it
 * stands in what a segment is given, an address that opens in front of it is read on from there, so
 * it may lose more than its login, and never less.
 */
export class Logins {
    readonly #text: string;
    readonly #paths: Ahead;
    readonly #colons: Ahead;
    readonly #noDigits: Ahead;
    readonly #closes: Ahead;
    readonly #addresses: Ahead;
    readonly #whites: Ahead;
    readonly #hostEnds: Ahead;
    readonly #authority: LastAt;
    readonly #host: LastAt;

    constructor(text: string) {
        this.#text = text;
        this.#paths = new Ahead(text, opensPath);
        this.#colons = new Ahead(text, ':');
        this.#noDigits = new Ahead(text, (unit) => unit < '0' || unit > '9');
        this.#closes = new Ahead(text, '@');
        this.#addresses = new Ahead(text, '://');
        this.#whites = new Ahead(text, isWhite);
        this.#hostEnds = new Ahead(text, (unit) => opensPath(unit) || isWhite(unit));
        this.#authority = new LastAt(text);
        this.#host = new LastAt(text);
    }

    /** Where the path, the query or the fragment opens, from `start` on. */
    path(start: number): number {
        return this.#paths.first(start);
    }

    /**
     * Where the login ends in what follows an address's `://`, from `start` on: at the `@` that
     * closes it, or nothing where the address carries none.
     *
     * Where the authority holds no `@`, an authority of `<name>:<password>` followed in the same word
     * by an `@` is a password cut short by a `/`, `?` or `#` it should have encoded, and the login
     * runs to the last `@` in front of the host. An authority without a colon is a host
     * (`https://social.example/@ana`), one whose colon is followed only by digits is a host and its
     * port (`http://localhost:3000/@vite/client`), and one that opens on `[` is an IPv6 address.
     */
    ends(start: number): number | undefined {
        const ends = this.path(start);
        const closes = this.#authority.within(start, ends);
        if (closes !== undefined) {
            return closes;
        }
        const colon = this.#colons.first(start);
        if (
            colon >= ends ||
            this.#text.startsWith('[', start) ||
            this.#noDigits.first(colon + 1) >= ends
        ) {
            return undefined;
        }
        // The `@` has to stand in the same word and in front of any other address.
        const at = this.#closes.first(ends);
        if (
            at === this.#text.length ||
            this.#whites.first(ends) < at ||
            this.#addresses.first(ends) < at
        ) {
            return undefined;
        }
        // From there the host is read as an authority is, within the word.
        return this.#host.within(at + 1, this.#hostEnds.first(at + 1)) ?? at;
    }

    /** How many characters were looked at. */
    looked(): number {
        return [
            this.#paths,
            this.#colons,
            this.#noDigits,
            this.#closes,
            this.#addresses,
            this.#whites,
            this.#hostEnds,
            this.#authority,
            this.#host,
        ].reduce((sum, one) => sum + one.looked, 0);
    }
}
