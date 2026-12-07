// Whether a recorded body holds what was taken again, where a service makes some values afresh on
// every run.
//
// A recording is compared with what the same request answers later. An id the service minted, or
// the moment it answered, differs every time, and a test that compares them as text fails every
// time. So such a value is held to its shape alone: a UUID stands for any UUID, a moment for any
// moment. The same holds inside a string that holds JSON, which a service writes where it stores a
// document of its own.

/**
 * How deep a document in a string is read: the depth the Rust crate's JSON reader reads to, so that
 * a text deeper than that is no document in any language.
 */
const DEEPEST = 127;

/** A shape a value a service makes afresh takes. */
type Shape = 'uuid' | `hex:${number}` | 'moment';

/**
 * Which values are held to their shape alone.
 *
 * Made with nothing, it holds a UUID, 32 hexadecimal digits and an RFC 3339 moment to their shapes,
 * which are the values a service most often makes afresh. {@link Alike.exact} holds every value to
 * itself.
 */
export class Alike {
    readonly #uuids: boolean;
    /** The lengths of the runs of hexadecimal digits that are held to their shape. */
    readonly #hex: ReadonlySet<number>;
    readonly #moments: boolean;

    constructor(uuids = true, hex: Iterable<number> = [32], moments = true) {
        this.#uuids = uuids;
        this.#hex = new Set(hex);
        this.#moments = moments;
    }

    /** Every value held to itself. */
    static exact(): Alike {
        return new Alike(false, [], false);
    }

    /**
     * The same, holding a UUID, hyphenated, to its shape: 8, 4, 4, 4 and 12 hexadecimal digits of
     * either case, of any version.
     */
    uuids(): Alike {
        return new Alike(true, this.#hex, this.#moments);
    }

    /**
     * The same, holding a text of `digits` hexadecimal digits of either case to its shape. A run of
     * another length is another shape.
     */
    hex(digits: number): Alike {
        return new Alike(this.#uuids, [...this.#hex, digits], this.#moments);
    }

    /**
     * The same, holding a moment as RFC 3339 writes one to its shape: a date, `T`, a time to the
     * second with a fraction or none, and `Z` or an offset, whichever offset it is at.
     */
    moments(): Alike {
        return new Alike(this.#uuids, this.#hex, true);
    }

    /**
     * Where `taken` first differs from `held`, or nothing where they are alike. Both are JSON, as
     * `JSON.parse` answers it.
     *
     * They are alike where each value is the same, but for a text of a shape in both, and a text
     * that holds a JSON list or object in both whose documents are alike. A number is the same
     * number however it is written: `1` and `1.0` are alike. An object's members are compared in
     * the order of their names, by their bytes of UTF-8, and a list's items in their order, so the
     * first difference is the same in every language.
     *
     * A value is read with a stack of its own, however deep it is.
     */
    difference(held: unknown, taken: unknown): Difference | undefined {
        const pointers = this.#first(held, taken);
        return pointers === undefined ? undefined : new Difference(pointers);
    }

    /** The pointers of the first difference. */
    #first(held: unknown, taken: unknown): string[] | undefined {
        const unread: Step[] = [{ held, taken, at: '' }];
        for (let step = unread.pop(); step !== undefined; step = unread.pop()) {
            if (!('held' in step)) {
                return [step.at];
            }
            const { held, taken, at } = step;
            if (typeof held === 'string' && typeof taken === 'string') {
                const within = this.#texts(held, taken);
                if (within !== undefined) {
                    return [at, ...within];
                }
            } else if (Array.isArray(held) && Array.isArray(taken)) {
                if (held.length !== taken.length) {
                    unread.push({ at: `${at}/${Math.min(held.length, taken.length)}` });
                }
                const items = held.slice(0, taken.length);
                for (let index = items.length - 1; index >= 0; index--) {
                    unread.push({ held: held[index], taken: taken[index], at: `${at}/${index}` });
                }
            } else if (isObject(held) && isObject(taken)) {
                for (const name of names(held, taken).reverse()) {
                    const place = `${at}/${name.replaceAll('~', '~0').replaceAll('/', '~1')}`;
                    unread.push(
                        Object.hasOwn(held, name) && Object.hasOwn(taken, name)
                            ? { held: held[name], taken: taken[name], at: place }
                            : { at: place },
                    );
                }
            } else if (held !== taken) {
                // Equal as numbers, so that `-0` is `0`, as every language has it.
                return [at];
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
        return one === undefined || other === undefined ? [] : this.#first(one.value, other.value);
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

/**
 * Where two values first differ, as JSON Pointers (RFC 6901).
 *
 * The first points into the values. Where the difference is inside a text that holds JSON in both,
 * the next points into that document, and so on. It says where and never what, so it can be shown
 * wherever the values cannot.
 */
export class Difference {
    /**
     * Each pointer, the first into the values and each next one into the document the text at the
     * one before holds.
     */
    readonly pointers: readonly string[];

    constructor(pointers: readonly string[]) {
        this.pointers = Object.freeze([...pointers]);
    }

    /** Where in the values: the text that holds a document, where the difference is inside one. */
    get pointer(): string {
        return this.pointers[0] ?? '';
    }

    /** Where they differ, in words. */
    toString(): string {
        const [first, ...rest] = this.pointers;
        return [
            ...(first === undefined ? [] : [`the values differ at "${first}"`]),
            ...rest.map((pointer) => `, in the JSON it holds at "${pointer}"`),
        ].join('');
    }
}

/** A comparison still to be made, or a difference found while those before it were still to be. */
type Step =
    | { readonly held: unknown; readonly taken: unknown; readonly at: string }
    | { readonly at: string };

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
