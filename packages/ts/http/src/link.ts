// The links a response points onward with (RFC 8288), read as the Rust crate `lunarlight-http`
// reads them.

import { utf8 } from '@nightworksio/lunarlight-bytes';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';

import type { Headers } from './retry.ts';

/**
 * The parameters whose values are shown.
 *
 * Each describes the link in a grammar of its own that leaves no room for a credential. Any other
 * may carry one: `anchor` is a URI, and a service may sign it as readily as the target.
 */
const SHOWN: ReadonlySet<string> = new Set([
    'hreflang',
    'media',
    'rel',
    'rev',
    'title',
    'title*',
    'type',
]);

/** A token (RFC 9110, section 5.6.2), from where it is asked for. */
const TOKEN = /[!#$%&'*+\-.^_`|~0-9A-Za-z]+/y;

/** Why the links a response points onward with could not be read, by its name in every language. */
export type LinkFault = 'too_long' | 'too_many' | 'malformed';

const SAYS: Readonly<Record<LinkFault, string>> = {
    too_long: 'its links are longer than are read',
    too_many: 'it has more links, or parameters on a link, than are read',
    malformed: 'its links are not written as RFC 8288 says',
};

/**
 * Why the links a response points onward with could not be read. It holds the fault and never the
 * field: the field holds the targets, and a target may be signed.
 */
export class LinkError extends Error {
    override readonly name = 'LinkError';
    /** The fault's name, the same in every language. */
    readonly kind: LinkFault;

    /** @internal */
    constructor(kind: LinkFault) {
        super(SAYS[kind]);
        this.kind = kind;
    }
}

/**
 * One link a response points onward with: where it leads, and what it is to the response.
 *
 * The target is held as written, unresolved: a relative one is read against the URL that was asked
 * for, or against the link's `anchor`, and only the caller has those. It is held as a secret,
 * because a service that links to the next page of a listing often signs that link, so it is
 * printed redacted.
 */
export class Link {
    /**
     * The most bytes of `Link` read, all its fields together. A page of results links to a handful
     * of others; a field this long is not describing them.
     */
    static readonly MOST_BYTES: number = 16 << 10;

    /** The most links read from one response. */
    static readonly MOST_LINKS: number = 64;

    /** The most parameters read on one link. */
    static readonly MOST_PARAMETERS: number = 16;

    readonly #target: SecretText;
    readonly #relations: readonly string[];
    readonly #parameters: readonly (readonly [string, SecretText])[];

    /** @internal */
    constructor(
        target: string,
        relations: readonly string[],
        parameters: readonly (readonly [string, SecretText])[],
    ) {
        this.#target = SecretText.of(Secret.of(target));
        this.#relations = relations;
        this.#parameters = parameters;
    }

    /**
     * Every link in `text`, one value of a `Link` field or all its values joined by commas, in the
     * order they were written.
     *
     * @throws {LinkError} where the text is longer than {@link Link.MOST_BYTES}, holds more than
     *   {@link Link.MOST_LINKS} links or a link with more than {@link Link.MOST_PARAMETERS}
     *   parameters, or is not written as RFC 8288 says
     */
    static parse(text: string): Link[] {
        if (utf8(text).length > Link.MOST_BYTES) {
            throw new LinkError('too_long');
        }
        return new Reader(text).links();
    }

    /** Where the link leads, as it was written. */
    target(): SecretText {
        return this.#target;
    }

    /**
     * What the link is to the response, each relation as it was written: the first `rel`
     * parameter, split where it holds more than one. A link may be several things at once, as
     * `rel="next last"` says.
     */
    relations(): readonly string[] {
        return this.#relations;
    }

    /**
     * Whether the link is `relation` to the response, such as `next`, `deprecation` or `sunset`. A
     * relation is matched whatever its case of ASCII (RFC 8288, section 2.1), a registered name and
     * one written as a URI alike.
     */
    is(relation: string): boolean {
        const wanted = lowered(relation);
        return this.#relations.some((held) => lowered(held) === wanted);
    }

    /**
     * The value of the parameter `name`, such as `type` or `title`, or nothing where it was not
     * written; the first where it was written more than once, as RFC 8288 has `rel` read.
     *
     * A parameter written without a value has an empty one. A value is held as a secret unless its
     * parameter cannot carry one, as `type` and `title` cannot.
     */
    parameter(name: string): SecretText | undefined {
        const wanted = lowered(name);
        return this.#parameters.find(([held]) => held === wanted)?.[1];
    }

    /** Every parameter, in the order written, each name in lower case: names carry no case. */
    parameters(): readonly (readonly [string, SecretText])[] {
        return this.#parameters;
    }
}

/**
 * Every link of the `Link` fields of `headers`, in the order they were written: the fields read as
 * one list, so the bytes and the links are counted across all of them. None where there is no
 * `Link`. Nothing is read of a field that is not whole: a list missing links reads as a shorter
 * list.
 *
 * @throws {LinkError} where the fields together are longer or hold more links than are read, or
 *   are not written as RFC 8288 says
 */
export function linksIn(headers: Headers): Link[] {
    const links: Link[] = [];
    let length = 0;
    for (const [name, value] of headers) {
        if (lowered(name) !== 'link') {
            continue;
        }
        length += utf8(value).length;
        if (length > Link.MOST_BYTES) {
            throw new LinkError('too_long');
        }
        links.push(...Link.parse(value));
        if (links.length > Link.MOST_LINKS) {
            throw new LinkError('too_many');
        }
    }
    return links;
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
    links(): Link[] {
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
            if (links.length === Link.MOST_LINKS) {
                throw new LinkError('too_many');
            }
            links.push(this.#link());
            this.#space();
            if (this.#at < this.#text.length) {
                if (this.#text[this.#at] !== ',') {
                    throw new LinkError('malformed');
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
    #link(): Link {
        if (this.#text[this.#at] !== '<') {
            throw new LinkError('malformed');
        }
        const close = this.#text.indexOf('>', this.#at + 1);
        if (close < 0) {
            throw new LinkError('malformed');
        }
        const target = this.#text.slice(this.#at + 1, close);
        if (/[<\p{White_Space}\p{Cc}]/u.test(target)) {
            throw new LinkError('malformed');
        }
        this.#at = close + 1;
        const parameters: (readonly [string, SecretText])[] = [];
        for (;;) {
            this.#space();
            if (this.#text[this.#at] !== ';') {
                break;
            }
            this.#at++;
            if (parameters.length === Link.MOST_PARAMETERS) {
                throw new LinkError('too_many');
            }
            parameters.push(this.#parameter());
        }
        const rel = parameters.find(([name]) => name === 'rel')?.[1].expose() ?? '';
        return new Link(target, rel.match(/[^ \t\n\f\r]+/g) ?? [], parameters);
    }

    /** The token at where it is, which it is moved past. */
    #token(): string {
        TOKEN.lastIndex = this.#at;
        const found = TOKEN.exec(this.#text)?.[0];
        if (found === undefined) {
            throw new LinkError('malformed');
        }
        this.#at += found.length;
        return found;
    }

    /** `name`, `name=token` or `name="quoted"`, after its `;`, its name in lower case. */
    #parameter(): readonly [string, SecretText] {
        this.#space();
        const name = lowered(this.#token());
        this.#space();
        let value = '';
        if (this.#text[this.#at] === '=') {
            this.#at++;
            this.#space();
            if (this.#text[this.#at] === '"') {
                this.#at++;
                value = this.#quoted();
            } else {
                value = this.#token();
            }
        }
        return [name, SHOWN.has(name) ? SecretText.of(value) : SecretText.of(Secret.of(value))];
    }

    /**
     * The rest of a quoted string, after its opening quote, with each escaped character taken as
     * itself (RFC 9110, section 5.6.4). It is not read where it is not closed, or holds a control
     * character other than a tab: what is not whole is not read. Its closing quote is found a
     * character at a time, an escape and the character it escapes as one, where a pattern would be
     * tried again from every character of a long string that is not closed.
     */
    #quoted(): string {
        const text = this.#text;
        let end = this.#at;
        for (;;) {
            const character = text[end];
            if (character === undefined) {
                throw new LinkError('malformed');
            }
            if (character === '"') {
                break;
            }
            end += character === '\\' ? 2 : 1;
        }
        const value = text.slice(this.#at, end).replace(/\\(.)/gsu, '$1');
        if (/[^\P{Cc}\t]/u.test(value)) {
            throw new LinkError('malformed');
        }
        this.#at = end + 1;
        return value;
    }
}
