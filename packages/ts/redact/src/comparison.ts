// The package's own comparison by shape, for a host that has no module, or a module of another
// version, and for a value the module does not read.

import {
    byBytes,
    isList,
    isWellFormed,
    jsonMembers,
    jsonTree,
} from '@nightworksio/lunarlight-shared';
import { realDate } from '@nightworksio/lunarlight-ident';
import { Limits, Pointer, parseUnique } from '@nightworksio/lunarlight-json';
import { REDACTED } from '@nightworksio/lunarlight-secret';

import { Own } from './own.ts';

/** A shape a value a service makes afresh takes. */
type Shape = 'uuid' | `hex:${number}` | 'moment';

/**
 * What compares two values: each to itself, but a UUID, a run of hexadecimal digits of a length it
 * is given and a moment each to its shape, where it is told to.
 */
export class Comparison {
    readonly #uuids: boolean;
    /** The lengths of the runs of hexadecimal digits that are held to their shape. */
    readonly #hex: ReadonlySet<number>;
    readonly #moments: boolean;

    constructor(uuids: boolean, hex: ReadonlySet<number>, moments: boolean) {
        this.#uuids = uuids;
        this.#hex = hex;
        this.#moments = moments;
    }

    /** The pointers of the first difference. */
    first(held: unknown, taken: unknown): string[] | undefined {
        const unread: Step[] = [{ held, taken, at: Pointer.root() }];
        for (let step = unread.pop(); step !== undefined; step = unread.pop()) {
            if (!('held' in step)) {
                return [written(step.at)];
            }
            const { held, taken, at } = step;
            const [heldMembers, takenMembers] = [jsonMembers(held), jsonMembers(taken)];
            if (typeof held === 'string' && typeof taken === 'string') {
                const within = this.#texts(held, taken);
                if (within !== undefined) {
                    return [written(at), ...within];
                }
            } else if (Array.isArray(held) && Array.isArray(taken)) {
                items(unread, held, taken, at);
            } else if (heldMembers !== undefined && takenMembers !== undefined) {
                members(unread, heldMembers, takenMembers, at);
            } else if (held !== taken) {
                // Equal as numbers, so that `-0` is `0`, as every language has it.
                return [written(at)];
            }
        }
        return undefined;
    }

    /** Nothing where two texts are alike, and otherwise the pointers within them that differ. */
    #texts(held: string, taken: string): string[] | undefined {
        const shape = this.#shape(held);
        if (held === taken || (shape !== undefined && this.#shape(taken) === shape)) {
            return undefined;
        }
        const [one, other] = [documented(held), documented(taken)];
        return one === undefined || other === undefined ? [] : this.first(one.value, other.value);
    }

    /** The shape `text` takes, where it is one held to its shape. */
    #shape(text: string): Shape | undefined {
        if (this.#uuids && isUuid(text)) {
            return 'uuid';
        }
        if (this.#hex.has(text.length) && /^[0-9A-Fa-f]*$/.test(text)) {
            return `hex:${text.length}`;
        }
        return this.#moments && isMoment(text) ? 'moment' : undefined;
    }
}

/** A comparison still to be made, or a difference found while those before it were still to be. */
type Step =
    | { readonly held: unknown; readonly taken: unknown; readonly at: Pointer }
    | { readonly at: Pointer };

/**
 * Adds to `unread` the comparisons of two lists at `at`, item by item with the first on top: an
 * item only one of them has is a difference, so that one in their lengths is found after every item
 * they share.
 */
function items(
    unread: Step[],
    held: readonly unknown[],
    taken: readonly unknown[],
    at: Pointer,
): void {
    for (let index = Math.max(held.length, taken.length) - 1; index >= 0; index--) {
        const place = at.child(String(index));
        unread.push(
            index < held.length && index < taken.length
                ? { held: held[index], taken: taken[index], at: place }
                : { at: place },
        );
    }
}

/**
 * Adds to `unread` the comparisons of two objects at `at`, member by member in the order of their
 * names' bytes with the first on top: a difference where only one of them has the member.
 */
function members(
    unread: Step[],
    held: Readonly<Record<string, unknown>>,
    taken: Readonly<Record<string, unknown>>,
    at: Pointer,
): void {
    for (const name of names(held, taken).reverse()) {
        const place = at.child(name);
        unread.push(
            Object.hasOwn(held, name) && Object.hasOwn(taken, name)
                ? { held: held[name], taken: taken[name], at: place }
                : { at: place },
        );
    }
}

/** The package's own redactor of the rules that ship, made the first time a difference is found. */
let standard: Own | undefined;

/**
 * `at` as RFC 6901 writes it, each key the rules that ship change as a text written as the marker:
 * a map may be keyed by the very token it is about, and a difference is shown wherever the values
 * cannot be.
 */
function written(at: Pointer): string {
    standard ??= new Own({});
    const own = standard;
    const withheld = (token: string): string =>
        own.text(token, new Map()) === token ? token : REDACTED;
    return at
        .tokens()
        .reduce((pointer, token) => pointer.child(withheld(token)), Pointer.root())
        .toString();
}

/** The names of both objects, once each, in the order of their bytes of UTF-8. */
function names(held: object, taken: object): string[] {
    return Array.from(new Set([...Object.keys(held), ...Object.keys(taken)])).sort(byBytes);
}

/**
 * The JSON list or object `text` holds, where it holds one that the Rust crate reads too: no deeper
 * than it reads, no number past the largest there is, and no half of a pair of surrogates, written
 * as itself or escaped.
 *
 * A service wrote it, so it is read as the json package reads a stranger's text: with each key of
 * an object once. Of two members with one key some readers keep the first and others the last, so a
 * text that has one says two things, and is held to be no document.
 */
function documented(text: string): { readonly value: unknown } | undefined {
    if (!isWellFormed(text) || !isReadOnce(text)) {
        return undefined;
    }
    const value = jsonTree(text)?.[0];
    return isList(value) || jsonMembers(value) !== undefined ? { value } : undefined;
}

/**
 * Whether `text` is JSON with each key of an object once, within the json package's depth. Its
 * bytes are what the recording already holds, so no more of them are bounded.
 */
function isReadOnce(text: string): boolean {
    try {
        parseUnique(text, new Limits(Number.MAX_SAFE_INTEGER));
        return true;
    } catch {
        return false;
    }
}

/** Whether `text` is a UUID in its hyphenated form. */
function isUuid(text: string): boolean {
    return /^[0-9A-Fa-f]{8}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{12}$/.test(
        text,
    );
}

/**
 * Whether `text` is an RFC 3339 `date-time`, a day that is in the calendar and a time that is on the
 * clock, a leap second included.
 */
function isMoment(text: string): boolean {
    const written =
        /^(\d{4})-(\d\d)-(\d\d)[Tt](\d\d):(\d\d):(\d\d)(?:\.\d+)?(?:[Zz]|[+-](\d\d):(\d\d))$/.exec(
            text,
        );
    if (written === null) {
        return false;
    }
    // The number of a group, which is 0 for an offset that is `Z`.
    const number = (group: number): number => Number(written[group] ?? 0);
    const [year, month, day] = [number(1), number(2), number(3)];
    return (
        realDate(year, month, day) &&
        number(4) < 24 &&
        number(5) < 60 &&
        number(6) <= 60 &&
        number(7) < 24 &&
        number(8) < 60
    );
}
