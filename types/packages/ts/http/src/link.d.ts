import { SecretText } from '../../secret/src/index.ts';
import type { Headers } from './retry.ts';
/** Why the links a response points onward with could not be read, by its name in every language. */
export type LinkFault = 'too_long' | 'too_many' | 'malformed';
/**
 * Why the links a response points onward with could not be read. It holds the fault and never the
 * field: the field holds the targets, and a target may be signed.
 */
export declare class LinkError extends Error {
    readonly name = "LinkError";
    /** The fault's name, the same in every language. */
    readonly kind: LinkFault;
    /** @internal */
    constructor(kind: LinkFault);
}
/**
 * One link a response points onward with: where it leads, and what it is to the response.
 *
 * The target is held as written, unresolved: a relative one is read against the URL that was asked
 * for, or against the link's `anchor`, and only the caller has those. It is held as a secret,
 * because a service that links to the next page of a listing often signs that link, so it is
 * printed redacted.
 */
export declare class Link {
    #private;
    /**
     * The most bytes of `Link` read, all its fields together. A page of results links to a handful
     * of others; a field this long is not describing them.
     */
    static readonly MOST_BYTES: number;
    /** The most links read from one response. */
    static readonly MOST_LINKS: number;
    /** The most parameters read on one link. */
    static readonly MOST_PARAMETERS: number;
    /** @internal */
    constructor(target: string, relations: readonly string[], parameters: readonly (readonly [string, SecretText])[]);
    /**
     * Every link in `text`, one value of a `Link` field or all its values joined by commas, in the
     * order they were written.
     *
     * @throws {LinkError} where the text is longer than {@link Link.MOST_BYTES}, holds more than
     *   {@link Link.MOST_LINKS} links or a link with more than {@link Link.MOST_PARAMETERS}
     *   parameters, or is not written as RFC 8288 says
     */
    static parse(text: string): Link[];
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
    static parseLenient(text: string): Link[];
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
    static parseAsWritten(text: string): WrittenLink[];
    /** Where the link leads, as it was written. */
    target(): SecretText;
    /**
     * What the link is to the response, each relation as it was written: the first `rel`
     * parameter, split where it holds more than one. A link may be several things at once, as
     * `rel="next last"` says.
     */
    relations(): readonly string[];
    /**
     * Whether the link is `relation` to the response, such as `next`, `deprecation` or `sunset`. A
     * relation is matched whatever its case of ASCII (RFC 8288, section 2.1), a registered name and
     * one written as a URI alike.
     */
    is(relation: string): boolean;
    /**
     * The value of the parameter `name`, such as `type` or `title`, or nothing where it was not
     * written; the first where it was written more than once, as RFC 8288 has `rel` read.
     *
     * A parameter written without a value has an empty one. A value is held as a secret unless its
     * parameter cannot carry one, as `type` and `title` cannot.
     */
    parameter(name: string): SecretText | undefined;
    /** Every parameter, in the order written, each name in lower case: names carry no case. */
    parameters(): readonly (readonly [string, SecretText])[];
}
/**
 * One link as it is written, its target unchecked, as {@link Link.parseAsWritten} reads it.
 *
 * Its target may hold what no URI reference does, a space, a control character or a `<`, so it is
 * no {@link Link}, and is reached through {@link WrittenLink.targetUnchecked} alone: a caller that
 * follows it judges it first. It is held as a secret, as a {@link Link}'s is, and is printed
 * redacted.
 */
export declare class WrittenLink {
    #private;
    /** @internal */
    constructor(link: Link);
    /**
     * Where the link leads, as it was written and unchecked: whatever stands between its `<` and
     * its first `>`.
     */
    targetUnchecked(): SecretText;
    /** What the link is to the response, as {@link Link.relations} says. */
    relations(): readonly string[];
    /** Whether the link is `relation` to the response, whatever its case, as {@link Link.is} says. */
    is(relation: string): boolean;
    /** The value of the parameter `name`, as {@link Link.parameter} says. */
    parameter(name: string): SecretText | undefined;
    /** Every parameter, as {@link Link.parameters} says. */
    parameters(): readonly (readonly [string, SecretText])[];
}
/**
 * Whether `target` is held to the grammar of a URI reference as a link's target is: no white space,
 * control character or `<` in it, as a strict reading takes one.
 *
 * @internal
 */
export declare function isReference(target: string): boolean;
/**
 * Every link of the `Link` fields of `headers`, in the order they were written: the fields read as
 * one list, so the bytes and the links are counted across all of them. None where there is no
 * `Link`. Nothing is read of a field that is not whole: a list missing links reads as a shorter
 * list.
 *
 * @throws {LinkError} where the fields together are longer or hold more links than are read, or
 *   are not written as RFC 8288 says
 */
export declare function linksIn(headers: Headers): Link[];
/**
 * Every link of the `Link` fields of `headers` that can be read, in the order they were written,
 * each link that cannot passed over as {@link Link.parseLenient} passes it over.
 *
 * @throws {LinkError} where the fields together are longer or hold more links that can be read than
 *   are read: the bounds are the same as for {@link linksIn}
 */
export declare function linksLenientIn(headers: Headers): Link[];
/**
 * Every link of the `Link` fields of `headers` as it is written, its target unchecked, in the order
 * they were written, as {@link Link.parseAsWritten} reads them.
 *
 * @throws {LinkError} where the fields together are longer or hold more links that can be read than
 *   are read: the bounds are the same as for {@link linksIn}
 */
export declare function linksAsWrittenIn(headers: Headers): WrittenLink[];
