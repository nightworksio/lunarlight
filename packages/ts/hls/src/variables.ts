// The variables of a playlist, and their references replaced.
//
// The second edition of HLS lets a playlist name a value once with `EXT-X-DEFINE` and refer to it as
// `{$name}` in its addresses, its quoted strings and its hexadecimal sequences. A reader that does
// not replace them sees addresses the player never fetches, and misses the ones it does. The rules
// are its §4.3, §4.4.2.3 and §6.3.1, and each is held here:
//
// - a reference is `{$`, a name of letters, digits, `-` and `_`, and `}`; anything else that opens
//   with `{$` is text;
// - a reference is replaced only by a variable defined on an earlier line, and one to a variable
//   not defined before it refuses the playlist;
// - what replaces a reference is not read for references again, so no variable refers to itself or
//   to another through one;
// - a value comes from `VALUE`, from the multivariant playlist through `IMPORT`, or from the
//   playlist's own address through `QUERYPARAM`, percent-decoded.
//
// The one bound substitution needs is on what it adds: a short value used many times on many lines
// makes a large playlist of a small one, so the bytes every reference adds are counted together
// against `Limits.mostExpanded`.

import { byteLength } from '@nightworksio/lunarlight-bytes';
import { percentDecodeText, split } from '@nightworksio/lunarlight-http';
import { inspectedAs } from '@nightworksio/lunarlight-secret';

/** A reference, `{$`, a name, and `}`. */
const REFERENCE = /\{\$[A-Za-z0-9_-]+\}/u;

/** Whether `name` is a variable's name: letters, digits, `-` and `_`, at least one. */
export function isName(name: string): boolean {
    return /^[A-Za-z0-9_-]+$/u.test(name);
}

/** Whether a quoted string can hold `text`: no line end and no double quote (RFC 8216 §4.2). */
export function quotable(text: string): boolean {
    return !/["\r\n]/u.test(text);
}

/**
 * The variables a playlist defined, in the order it defined them.
 *
 * A value may come from the playlist's address, where a token often is, so Node's inspector and its
 * JSON say how many there are and never what they hold.
 */
export class Variables {
    readonly #defined: Map<string, string>;

    /** No variables. */
    constructor() {
        this.#defined = new Map();
    }

    /**
     * These variables and `name`, holding `value`; nothing where `name` is not a variable's name or
     * is defined already, or `value` holds what a quoted string cannot. A caller that hands a media
     * playlist the variables of a multivariant playlist it did not read here builds them with this.
     */
    with(name: string, value: string): Variables | undefined {
        const variables = new Variables();
        for (const [held, holding] of this.#defined) {
            variables.#defined.set(held, holding);
        }
        return variables.#define(name, value) ? variables : undefined;
    }

    /** Whether `name` is defined as `value` in these variables, which it is where it may be. */
    #define(name: string, value: string): boolean {
        if (!isName(name) || !quotable(value) || this.#defined.has(name)) {
            return false;
        }
        this.#defined.set(name, value);
        return true;
    }

    /** The value of `name`, if it is defined. */
    get(name: string): string | undefined {
        return this.#defined.get(name);
    }

    /** How many variables there are. */
    get size(): number {
        return this.#defined.size;
    }

    /** Every variable, as its name and its value, in the order they were defined. */
    [Symbol.iterator](): IterableIterator<[string, string]> {
        return this.#defined.entries();
    }

    /** How many there are. */
    toJSON(): { readonly size: number } {
        return { size: this.size };
    }

    /** @internal The variables a reader defines one at a time, each in place. */
    static growing(): {
        readonly variables: Variables;
        define(name: string, value: string): boolean;
    } {
        const variables = new Variables();
        return { variables, define: (name, value) => variables.#define(name, value) };
    }
}

inspectedAs(Variables, 'Variables', (variables) => variables.toJSON());

/** Why a reference was not replaced: the byte of the text it is at, or `expanded`. */
export type Unreplaced = number | 'expanded';

/** What `substituted` answers: the text, or why it was not replaced. */
export type Substituted = { readonly text: string } | { readonly unreplaced: Unreplaced };

/**
 * `text` with every reference replaced by its variable's value, each value taken from `budget`,
 * the bytes references may still add, which it spends.
 */
export function substituted(
    text: string,
    variables: Variables,
    budget: { left: number },
): Substituted {
    let out = '';
    let rest = text;
    let done = 0;
    for (let found = REFERENCE.exec(rest); found !== null; found = REFERENCE.exec(rest)) {
        // `{$`, the name and `}`.
        const value = variables.get(found[0].slice(2, -1));
        if (value === undefined) {
            return { unreplaced: done + byteLength(rest.slice(0, found.index)) };
        }
        budget.left -= byteLength(value);
        if (budget.left < 0) {
            return { unreplaced: 'expanded' };
        }
        const used = found.index + found[0].length;
        out += rest.slice(0, found.index) + value;
        done += byteLength(rest.slice(0, used));
        rest = rest.slice(used);
    }
    return { text: out + rest };
}

/** Whether `text` holds a reference. */
export function referred(text: string): boolean {
    return REFERENCE.test(text);
}

/**
 * The value of the parameter `name` in the query of `address`, percent-decoded: `missing` where
 * the address has no such parameter with a value, and `bad` where its value is not percent-encoded
 * UTF-8 a quoted string can hold. The first parameter of that name with a value gives it: §4.4.2.3
 * lets a reader take any, and every reader here takes the first. A name is matched once it is
 * decoded, since `%61` and `a` are the same name to RFC 3986; a `+` is a `+`, as it is in a URI.
 */
export function queryParameter(
    address: string,
    name: string,
): { readonly value: string } | 'missing' | 'bad' {
    const query = split(address).query;
    if (query === undefined) {
        return 'missing';
    }
    for (const pair of query.split('&')) {
        const at = pair.indexOf('=');
        if (at !== -1 && decoded(pair.slice(0, at)) === name) {
            const value = decoded(pair.slice(at + 1));
            return value !== undefined && quotable(value) ? { value } : 'bad';
        }
    }
    return 'missing';
}

/** `text` percent-decoded, or nothing where a `%` is not followed by two hexadecimal digits or the bytes are not UTF-8. */
function decoded(text: string): string | undefined {
    try {
        return percentDecodeText(text);
    } catch {
        return undefined;
    }
}
