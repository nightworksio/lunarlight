// The links a response points onward with, in its `Link` fields (RFC 8288), read as the Rust crate
// `lunarlight-http` reads them: each target as written, unresolved, with the relations its first
// `rel` names.

import type { HttpResponse } from '@nightworksio/lunarlight-http';

/** The most bytes of `Link` read, all its fields together. */
const MOST_BYTES = 16 << 10;

/** The most links read from one response. */
const MOST_LINKS = 64;

/** The most parameters read on one link. */
const MOST_PARAMETERS = 16;

/** A token (RFC 9110, section 5.6.2), from where it is asked for. */
const TOKEN = /[!#$%&'*+\-.^_`|~0-9A-Za-z]+/y;

/** A link: its target, as written, and the relations it is to the response. */
export type Link = readonly [string, readonly string[]];

const ENCODER = new TextEncoder();

/**
 * Every link of `response`, in the order they were written; nothing where its fields are longer or
 * hold more links than are read, or are not written as RFC 8288 says.
 */
export function linksOf(response: HttpResponse): Link[] | undefined {
    const links: Link[] = [];
    let length = 0;
    for (const [name, value] of response.headers) {
        if (lowered(name) !== 'link') {
            continue;
        }
        length += ENCODER.encode(value).length;
        if (length > MOST_BYTES) {
            return undefined;
        }
        const read = new Reader(value).links();
        if (read === undefined) {
            return undefined;
        }
        links.push(...read);
        if (links.length > MOST_LINKS) {
            return undefined;
        }
    }
    return links;
}

/** The target of the link of `links` that is `relation` to the response, whatever its case, where one is. */
export function target(links: readonly Link[], relation: string): string | undefined {
    const wanted = lowered(relation);
    return links.find(([, relations]) => relations.some((held) => lowered(held) === wanted))?.[0];
}

/** `text` with the capitals of ASCII alone in lower case. */
function lowered(text: string): string {
    return text.replace(/[A-Z]+/g, (capitals) => capitals.toLowerCase());
}

/** One value of a `Link` field, read from its start. */
class Reader {
    readonly #text: string;
    #at = 0;

    constructor(text: string) {
        this.#text = text;
    }

    /** Every link in it. */
    links(): Link[] | undefined {
        const links: Link[] = [];
        for (;;) {
            this.#space();
            if (this.#at === this.#text.length) {
                return links;
            }
            // An empty element of a list is read past (RFC 9110, section 5.6.1).
            if (this.#text[this.#at] === ',') {
                this.#at++;
                continue;
            }
            if (links.length === MOST_LINKS) {
                return undefined;
            }
            const link = this.#link();
            if (link === undefined) {
                return undefined;
            }
            links.push(link);
            this.#space();
            if (this.#at < this.#text.length) {
                if (this.#text[this.#at] !== ',') {
                    return undefined;
                }
                this.#at++;
            }
        }
    }

    #space(): void {
        while (this.#text[this.#at] === ' ' || this.#text[this.#at] === '\t') {
            this.#at++;
        }
    }

    /** `<target>` and its parameters. */
    #link(): Link | undefined {
        if (this.#text[this.#at] !== '<') {
            return undefined;
        }
        const close = this.#text.indexOf('>', this.#at + 1);
        if (close < 0) {
            return undefined;
        }
        const written = this.#text.slice(this.#at + 1, close);
        if (/[<\p{White_Space}\p{Cc}]/u.test(written)) {
            return undefined;
        }
        this.#at = close + 1;
        let relations: string[] | undefined;
        let count = 0;
        for (;;) {
            this.#space();
            if (this.#text[this.#at] !== ';') {
                break;
            }
            this.#at++;
            if (count === MOST_PARAMETERS) {
                return undefined;
            }
            count++;
            const parameter = this.#parameter();
            if (parameter === undefined) {
                return undefined;
            }
            if (relations === undefined && parameter[0] === 'rel') {
                relations = parameter[1]
                    .split(/[ \t\n\f\r]+/)
                    .filter((relation) => relation !== '');
            }
        }
        return [written, relations ?? []];
    }

    /** The token at where it is, which it is moved past. */
    #token(): string | undefined {
        TOKEN.lastIndex = this.#at;
        const found = TOKEN.exec(this.#text)?.[0];
        this.#at += found?.length ?? 0;
        return found;
    }

    /** `name`, `name=token` or `name="quoted"`, after its `;`, its name in lower case. */
    #parameter(): readonly [string, string] | undefined {
        this.#space();
        const name = this.#token();
        if (name === undefined) {
            return undefined;
        }
        this.#space();
        if (this.#text[this.#at] !== '=') {
            return [lowered(name), ''];
        }
        this.#at++;
        this.#space();
        let value: string | undefined;
        if (this.#text[this.#at] === '"') {
            this.#at++;
            value = this.#quoted();
        } else {
            value = this.#token();
        }
        return value === undefined ? undefined : [lowered(name), value];
    }

    /**
     * The rest of a quoted string, after its opening quote, with each escaped character taken as
     * itself (RFC 9110, section 5.6.4); nothing where it is not closed, or holds a control
     * character other than a tab.
     */
    #quoted(): string | undefined {
        const found = /((?:[^"\\]|\\.)*)"/suy;
        found.lastIndex = this.#at;
        const read = found.exec(this.#text);
        if (read === null) {
            return undefined;
        }
        const value = (read[1] ?? '').replace(/\\(.)/gsu, '$1');
        if (/[^\P{Cc}\t]/u.test(value)) {
            return undefined;
        }
        this.#at += read[0].length;
        return value;
    }
}
