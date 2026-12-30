// How long a service asks to wait, or that it refused for its rate limit, where it says so in its
// answer's body.

import { textOf } from '@nightworksio/lunarlight-shared';
import type { HttpResponse } from '@nightworksio/lunarlight-http';
import { type Node, type TimeUnit, parse } from '@nightworksio/lunarlight-json';

/** What a hint reads at its path: a wait, as a number of a unit, or a refusal, where a string stands. */
type Reads = { readonly unit: TimeUnit } | { readonly limited: string };

/**
 * Where a service names, in the JSON body of an answer that refuses a request, how long to wait
 * before asking again: the member at a path of keys, and the unit it counts in.
 *
 * Some services say it there and not in `Retry-After`, in seconds or in milliseconds, and some put
 * it in an object of its own. A hint is how a caller says which, for the service it speaks to.
 *
 * Some services refuse for their rate limit in the body alone, with a status that says the request
 * succeeded. A hint made by {@link Hint.rateLimited} says where such a service says so, and the
 * answer is then read as a `429` is: waited for as long as another hint or `Retry-After` names, or
 * until the limit resets where the {@link Retry} reads the reset. Where it names none of these, it
 * is sent again after the wait the sender chooses, as a failure of the server's own is.
 *
 * The body is read within the default limits of the json package, so a body larger than they allow
 * names no wait and no refusal.
 */
export class Hint {
    /** The keys to the member, from the body's own value. */
    readonly path: readonly string[];
    readonly #reads: Reads;

    private constructor(path: readonly string[], reads: Reads) {
        this.path = Object.freeze([...path]);
        this.#reads = reads;
    }

    /** The number of seconds at `path`, a fraction allowed: `1.5`. */
    static seconds(path: readonly string[]): Hint {
        return new Hint(path, { unit: 's' });
    }

    /** The number of milliseconds at `path`, a fraction allowed: `2500`, `2500.5`. */
    static millis(path: readonly string[]): Hint {
        return new Hint(path, { unit: 'ms' });
    }

    /**
     * An answer refused for the rate limit, whatever its status, where the string `value` stands at
     * `path`. An array on the way is looked through, each of its items in turn, as a list of errors
     * is: GitHub's GraphQL API answers `200` with its errors.
     *
     * It names no wait itself: the wait is another hint's, the answer's `Retry-After`, or when its
     * rate-limit fields say the limit resets, and where it is none of these, the wait the sender
     * chooses.
     */
    static rateLimited(path: readonly string[], value: string): Hint {
        return new Hint(path, { limited: value });
    }

    /**
     * The wait `response`'s body names where this hint says, in nanoseconds, as the http package
     * counts a wait; or nothing where it has no body, the body is not JSON, what stands there is not
     * a number of no less than nothing that a wait can hold, or the hint reads a refusal and not a
     * wait.
     *
     * The number is read in decimal as it is written, a fraction and an exponent included, and a
     * part of a nanosecond as a whole one.
     */
    read(response: HttpResponse): bigint | undefined {
        const reads = this.#reads;
        if (!('unit' in reads)) {
            return undefined;
        }
        let node = rootOf(response);
        for (const key of this.path) {
            node = node === undefined ? undefined : member(node, key);
        }
        return node?.nanoseconds(reads.unit);
    }

    /**
     * Whether `response`'s body says, where this hint says, that it was refused for the rate limit:
     * never where the hint reads a wait, the answer has no body, or the body is not JSON.
     */
    limits(response: HttpResponse): boolean {
        const reads = this.#reads;
        if (!('limited' in reads)) {
            return false;
        }
        const root = rootOf(response);
        return root !== undefined && stands(root, this.path, reads.limited);
    }
}

/** The value `response`'s body says, or nothing where it has none or it is not JSON as UTF-8. */
function rootOf(response: HttpResponse): Node | undefined {
    const { body } = response;
    if (body === null) {
        return undefined;
    }
    const text = typeof body === 'string' ? body : textOf(body);
    if (text === undefined) {
        return undefined;
    }
    try {
        return parse(text).root();
    } catch {
        return undefined;
    }
}

/** The value of the last member of `node` with `key`, which is the one a reader that keeps one keeps. */
function member(node: Node, key: string): Node | undefined {
    return node.kind === 'object'
        ? node.children.findLast((each) => each.name() === key)
        : undefined;
}

/** Whether the string `value` stands at `path` below `node`, looking through each array on the way. */
function stands(node: Node, path: readonly string[], value: string): boolean {
    if (node.kind === 'array') {
        return node.children.some((item) => stands(item, path, value));
    }
    const [key, ...rest] = path;
    if (key === undefined) {
        return node.kind === 'string' && node.said === value;
    }
    const found = member(node, key);
    return found !== undefined && stands(found, rest, value);
}
