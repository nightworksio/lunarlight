// A page's address, as the Rust crate's `plan` module reads one.

import { utf8 } from '@nightworksio/lunarlight-shared';
import { Url } from '@nightworksio/lunarlight-url';

/** The most bytes of an address a plan takes, in UTF-8. */
export const MOST_URL = 2048;

/**
 * A page's address: an `http` or `https` URL with no login, as a browser reads it.
 *
 * Its query may hold a token, so its text and its JSON are without its query and its fragment,
 * and it is held where an inspection shows nothing of it; {@link Address.expose} is all of it.
 */
export class Address {
    readonly #href: string;

    private constructor(href: string) {
        this.#href = href;
    }

    /** `text` read as a browser reads a URL, where it is one a run takes. */
    static read(text: string): Address | undefined {
        if (utf8(text).length > MOST_URL) {
            return undefined;
        }
        let url: Url;
        try {
            url = Url.parse(text);
        } catch {
            return undefined;
        }
        // An `http` or `https` URL that is read has a host: one without is no URL.
        const web = url.scheme() === 'http' || url.scheme() === 'https';
        return web && url.userinfo() === undefined ? new Address(url.exposeHref()) : undefined;
    }

    /** The whole address, its query included. */
    expose(): string {
        return this.#href;
    }

    /** The address without its query and its fragment. */
    shown(): string {
        // One piece is asked for, and a list of one is written as what it holds.
        return String(this.#href.split(/[?#]/, 1));
    }

    toString(): string {
        return this.shown();
    }

    toJSON(): string {
        return this.shown();
    }
}
