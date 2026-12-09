// The package's own comparison by shape, for a host that has no module, or a module of another
// version, and for a value the module does not read.

import { Pointer } from '@nightworksio/lunarlight-json';

/**
 * How deep a document in a string is read: the depth the Rust crate's JSON reader reads to, so that
 * a text deeper than that is no document in any language.
 */
export const DEEPEST = 127;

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
                return [step.at.toString()];
            }
            const { held, taken, at } = step;
            if (typeof held === 'string' && typeof taken === 'string') {
                const within = this.#texts(held, taken);
                if (within !== undefined) {
                    return [at.toString(), ...within];
                }
            } else if (Array.isArray(held) && Array.isArray(taken)) {
                items(unread, held, taken, at);
            } else if (isObject(held) && isObject(taken)) {
                members(unread, held, taken, at);
            } else if (held !== taken) {
                // Equal as numbers, so that `-0` is `0`, as every language has it.
                return [at.toString()];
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
 * Adds to `unread` the comparisons of two lists at `at`, item by item with the first on top, under
 * the difference in their lengths where there is one, which is found after every item they share.
 */
function items(
    unread: Step[],
    held: readonly unknown[],
    taken: readonly unknown[],
    at: Pointer,
): void {
    if (held.length !== taken.length) {
        unread.push({ at: at.child(String(Math.min(held.length, taken.length))) });
    }
    const shared = held.slice(0, taken.length);
    for (let index = shared.length - 1; index >= 0; index--) {
        unread.push({ held: held[index], taken: taken[index], at: at.child(String(index)) });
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

function isObject(value: unknown): value is Readonly<Record<string, unknown>> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/** The names of both objects, once each, in the order of their bytes of UTF-8. */
function names(held: object, taken: object): string[] {
    return Array.from(new Set([...Object.keys(held), ...Object.keys(taken)])).sort(byBytes);
}

/**
 * By the bytes of their UTF-8, which is the order of their code points. The order of their code
 * units puts a character past U+FFFF, written as a pair of surrogates, before U+E000, so the first
 * unit that differs is moved to where its code points are.
 */
export function byBytes(one: string, other: string): number {
    for (let at = 0; at < one.length && at < other.length; at++) {
        const [a, b] = [one.charCodeAt(at), other.charCodeAt(at)];
        if (a !== b) {
            return placed(a) - placed(b);
        }
    }
    return one.length - other.length;
}

/** Where a unit of UTF-16 is among the code points: a surrogate after every other unit. */
function placed(unit: number): number {
    if (unit < 0xd800) {
        return unit;
    }
    return unit < 0xe000 ? unit + 0x2000 : unit - 0x800;
}

/**
 * The JSON list or object `text` holds, where it holds one that the Rust crate reads too: no deeper
 * than it reads, no number past the largest there is, and no half of a pair of surrogates.
 */
function documented(text: string): { readonly value: unknown } | undefined {
    if (!/^\s*[[{]/.test(text) || tooDeep(text)) {
        return undefined;
    }
    try {
        const value: unknown = JSON.parse(text);
        return readable(value) ? { value } : undefined;
    } catch {
        return undefined;
    }
}

/** Whether a list or an object in `text` is more than {@link DEEPEST} deep. */
function tooDeep(text: string): boolean {
    let depth = 0;
    let quoted = false;
    for (let at = 0; at < text.length; at++) {
        const sign = text[at];
        if (quoted) {
            at += sign === '\\' ? 1 : 0;
            quoted = sign !== '"';
        } else if (sign === '"') {
            quoted = true;
        } else if (sign === '[' || sign === '{') {
            depth++;
            if (depth > DEEPEST) {
                return true;
            }
        } else if (sign === ']' || sign === '}') {
            depth--;
        }
    }
    return false;
}

/** Whether every text of `value` is whole and every number finite. */
function readable(value: unknown): boolean {
    const unread = [value];
    while (unread.length > 0) {
        const next = unread.pop();
        if (typeof next === 'string' && /\p{Cs}/u.test(next)) {
            return false;
        }
        if (typeof next === 'number' && !Number.isFinite(next)) {
            return false;
        }
        if (typeof next === 'object' && next !== null) {
            for (const [name, held] of Object.entries(next)) {
                unread.push(name, held);
            }
        }
    }
    return true;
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
        month >= 1 &&
        month <= 12 &&
        day >= 1 &&
        day <= days(year, month) &&
        number(4) < 24 &&
        number(5) < 60 &&
        number(6) <= 60 &&
        number(7) < 24 &&
        number(8) < 60
    );
}

/** How many days `month` of `year` has. */
function days(year: number, month: number): number {
    if (month === 2) {
        return year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0) ? 29 : 28;
    }
    return [4, 6, 9, 11].includes(month) ? 30 : 31;
}
