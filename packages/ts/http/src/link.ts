// The links a response points onward with (RFC 8288), read as the Rust crate `lunarlight-http`
// reads them.

import { longerThan, utf8 } from '@nightworksio/lunarlight-bytes';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';

import { parameterIn, quotedAt, tokenAt } from './field.ts';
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
        return read(text, 'strict');
    }

    /**
     * Every link in `text` that can be read, in the order they were written, each link that cannot
     * passed over.
     *
     * Some services write a field with one link no reader takes, a target with a space in it or a
     * parameter with no name, beside the links a caller wants, such as the next page of a listing.
     * A link not written as RFC 8288 says, or with more than {@link Link.MOST_PARAMETERS}
     * parameters, is passed over to the next comma outside a target and a quoted string, and the
     * rest are read as {@link Link.parse} reads them. A target is one where a link starts, and a
     * quoted string one where a parameter's value starts: a `<` or a `"` anywhere else is a
     * character like any other. A target or a quoted string left open runs to the end of the text,
     * and so is passed over with all that follows it: where it would have ended cannot be told.
     *
     * @throws {LinkError} where the text is longer than {@link Link.MOST_BYTES}, or holds more than
     *   {@link Link.MOST_LINKS} links that can be read: the bounds are the same as for a strict
     *   reading, and a field past them is refused whole
     */
    static parseLenient(text: string): Link[] {
        return read(text, 'lenient');
    }

    /**
     * Every link in `text` as it is written, its target unchecked, in the order they were written:
     * for a caller that judges each target itself, so that a target no strict reading takes
     * reaches it to be refused in its own words, rather than passed over unsaid.
     *
     * The text is split into links as {@link Link.parseLenient} splits it, at each comma outside a
     * target and a quoted string, and a part written as `<target>` and the parameters each `;`
     * leads is a link: any other part is passed over, and so is one with more than
     * {@link Link.MOST_PARAMETERS} parameters. The target is whatever stands between the `<` and
     * the first `>`, a space, a control character or another `<` among it, so it is held apart from
     * a {@link Link}'s, as a {@link WrittenLink}'s {@link WrittenLink.targetUnchecked}. The
     * parameters are read as for any link: each named in any case, and the relations those of the
     * first `rel`, split at white space and matched in any case.
     *
     * @throws {LinkError} where the text is longer than {@link Link.MOST_BYTES}, or holds more than
     *   {@link Link.MOST_LINKS} links that can be read: the bounds are the same as for the other
     *   readings, and a field past them is refused whole
     */
    static parseAsWritten(text: string): WrittenLink[] {
        return read(text, 'as_written').map((link) => new WrittenLink(link));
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
        return parameterIn(this.#parameters, name);
    }

    /** Every parameter, in the order written, each name in lower case: names carry no case. */
    parameters(): readonly (readonly [string, SecretText])[] {
        return this.#parameters;
    }
}

/**
 * One link as it is written, its target unchecked, as {@link Link.parseAsWritten} reads it.
 *
 * Its target may hold what no URI reference does, a space, a control character or a `<`, so it is
 * no {@link Link}, and is reached through {@link WrittenLink.targetUnchecked} alone: a caller that
 * follows it judges it first. It is held as a secret, as a {@link Link}'s is, and is printed
 * redacted.
 */
export class WrittenLink {
    readonly #link: Link;

    /** @internal */
    constructor(link: Link) {
        this.#link = link;
    }

    /**
     * Where the link leads, as it was written and unchecked: whatever stands between its `<` and
     * its first `>`.
     */
    targetUnchecked(): SecretText {
        return this.#link.target();
    }

    /** What the link is to the response, as {@link Link.relations} says. */
    relations(): readonly string[] {
        return this.#link.relations();
    }

    /** Whether the link is `relation` to the response, whatever its case, as {@link Link.is} says. */
    is(relation: string): boolean {
        return this.#link.is(relation);
    }

    /** The value of the parameter `name`, as {@link Link.parameter} says. */
    parameter(name: string): SecretText | undefined {
        return this.#link.parameter(name);
    }

    /** Every parameter, as {@link Link.parameters} says. */
    parameters(): readonly (readonly [string, SecretText])[] {
        return this.#link.parameters();
    }
}

/**
 * Whether `target` is held to the grammar of a URI reference as a link's target is: no white space,
 * control character or `<` in it, as a strict reading takes one.
 *
 * @internal
 */
export function isReference(target: string): boolean {
    return !/[<\p{White_Space}\p{Cc}]/u.test(target);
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
    return linksRead(headers, (text) => read(text, 'strict'));
}

/**
 * Every link of the `Link` fields of `headers` that can be read, in the order they were written,
 * each link that cannot passed over as {@link Link.parseLenient} passes it over.
 *
 * @throws {LinkError} where the fields together are longer or hold more links that can be read than
 *   are read: the bounds are the same as for {@link linksIn}
 */
export function linksLenientIn(headers: Headers): Link[] {
    return linksRead(headers, (text) => read(text, 'lenient'));
}

/**
 * Every link of the `Link` fields of `headers` as it is written, its target unchecked, in the order
 * they were written, as {@link Link.parseAsWritten} reads them.
 *
 * @throws {LinkError} where the fields together are longer or hold more links that can be read than
 *   are read: the bounds are the same as for {@link linksIn}
 */
export function linksAsWrittenIn(headers: Headers): WrittenLink[] {
    return linksRead(headers, (text) => Link.parseAsWritten(text));
}

/**
 * Every link of the `Link` fields of `headers`, each field read by `read` and the bounds held
 * across all of them: the fields are one list.
 */
function linksRead<T>(headers: Headers, read: (text: string) => T[]): T[] {
    const links: T[] = [];
    let length = 0;
    for (const [name, value] of headers) {
        if (lowered(name) !== 'link') {
            continue;
        }
        length += utf8(value).length;
        if (length > Link.MOST_BYTES) {
            throw new LinkError('too_long');
        }
        links.push(...read(value));
        if (links.length > Link.MOST_LINKS) {
            throw new LinkError('too_many');
        }
    }
    return links;
}

/**
 * How a field's links are read: as RFC 8288 writes them, the field refused at the first that is
 * not or each that is not passed over, or as the lenient reading reads them with the target
 * unchecked.
 */
type Rule = 'strict' | 'lenient' | 'as_written';

/** Every link in `text`, read by `rule`. */
function read(text: string, rule: Rule): Link[] {
    if (longerThan(text, Link.MOST_BYTES)) {
        throw new LinkError('too_long');
    }
    const links: Link[] = [];
    for (const element of elements(text)) {
        // An empty element of a list is read past (RFC 9110, section 5.6.1).
        if (/^[ \t]*$/.test(element)) {
            continue;
        }
        // Strictly, a field of more links than are read is refused before the one past the bound
        // is looked at; otherwise only a link that can be read counts, so the bound is checked
        // once one is.
        if (rule === 'strict' && links.length === Link.MOST_LINKS) {
            throw new LinkError('too_many');
        }
        let link: Link;
        try {
            link = new Reader(element).link(rule !== 'as_written');
        } catch (refused) {
            if (rule === 'strict' || !(refused instanceof LinkError)) {
                throw refused;
            }
            continue;
        }
        if (links.length === Link.MOST_LINKS) {
            throw new LinkError('too_many');
        }
        links.push(link);
    }
    return links;
}

/**
 * The elements of the list `text`, in order, each up to the comma that ends it, an empty one among
 * them where two commas stand together.
 *
 * A comma ends an element where it stands outside a target and a quoted string, and each of those
 * is read where the grammar has one: a target where an element starts, after any white space,
 * running to its first `>`, and a quoted string where a parameter's value starts, after its name,
 * `=` and any white space, running to its closing quote, each `\` in it escaping the character
 * after it. A `<` or a `"` anywhere else is a character like any other, so a stray one in a link
 * that cannot be read does not take the links after it with it. A target or a quoted string left
 * open runs to the end of the text, and so takes all that follows it: where it would have ended
 * cannot be told.
 */
function elements(text: string): string[] {
    const found: string[] = [];
    let start = 0;
    for (;;) {
        const end = elementEnd(text, start);
        found.push(text.slice(start, end));
        if (end === text.length) {
            return found;
        }
        start = end + 1;
    }
}

/** Where the element that starts at `at` of `text` ends: at its comma, or at the end of the text. */
function elementEnd(text: string, at: number): number {
    at = pastSpace(text, at);
    if (text[at] === '<') {
        const close = text.indexOf('>', at + 1);
        if (close < 0) {
            return text.length;
        }
        at = close + 1;
    }
    while (at < text.length) {
        const c = text[at++];
        if (c === ',') {
            return at - 1;
        }
        if (c === ';') {
            at = pastValue(text, at);
        }
    }
    return text.length;
}

/**
 * Where a parameter's name and the start of its value end, from `at` after its `;`, or its whole
 * value where it is a quoted string: the end of the text where that string is not closed.
 */
function pastValue(text: string, at: number): number {
    const name = tokenAt(text, pastSpace(text, at));
    if (name === undefined) {
        return at;
    }
    at = pastSpace(text, name[1]);
    if (text[at] !== '=') {
        return at;
    }
    at = pastSpace(text, at + 1);
    if (text[at] !== '"') {
        return at;
    }
    at++;
    while (at < text.length) {
        const c = text[at++];
        if (c === '"') {
            return at;
        }
        if (c === '\\') {
            at++;
        }
    }
    return text.length;
}

/** Where the spaces and tabs from `at` of `text` end. */
function pastSpace(text: string, at: number): number {
    while (text[at] === ' ' || text[at] === '\t') {
        at++;
    }
    return at;
}

/** `text` with the capitals of ASCII alone in lower case. */
function lowered(text: string): string {
    return text.replace(/[A-Z]+/g, (capitals) => capitals.toLowerCase());
}

/** One element of a `Link` field, read from its start. */
class Reader {
    readonly #text: string;
    #at = 0;

    constructor(text: string) {
        this.#text = text;
    }

    /**
     * The element read whole as a link: `<target>` and its parameters, and nothing after them but
     * white space. Where `checked`, the target is held to the grammar of a URI reference: no white
     * space, control character or `<` in it.
     */
    link(checked: boolean): Link {
        this.#space();
        const link = this.#link(checked);
        this.#space();
        if (this.#at < this.#text.length) {
            throw new LinkError('malformed');
        }
        return link;
    }

    #space(): void {
        this.#at = pastSpace(this.#text, this.#at);
    }

    /** `<target>` and its parameters. */
    #link(checked: boolean): Link {
        if (this.#text[this.#at] !== '<') {
            throw new LinkError('malformed');
        }
        const close = this.#text.indexOf('>', this.#at + 1);
        if (close < 0) {
            throw new LinkError('malformed');
        }
        const target = this.#text.slice(this.#at + 1, close);
        if (checked && !isReference(target)) {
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
        const [found, end] = tokenAt(this.#text, this.#at) ?? fault();
        this.#at = end;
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

    /** The rest of a quoted string, after its opening quote, which it is moved past. */
    #quoted(): string {
        const [value, end] = quotedAt(this.#text, this.#at) ?? fault();
        this.#at = end;
        return value;
    }
}

/** The fault of a field not written as RFC 8288 says. */
function fault(): never {
    throw new LinkError('malformed');
}
