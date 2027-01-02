// Whether a recorded body holds what was taken again, where a service makes some values afresh on
// every run.
//
// A recording is compared with what the same request answers later. An id the service minted, or
// the moment it answered, differs every time, and a test that compares them as text fails every
// time. So such a value is held to its shape alone: a UUID stands for any UUID, a moment for any
// moment. The same holds inside a string that holds JSON, which a service writes where it stores a
// document of its own.

import { JSON_DEPTH, isWellFormed } from '@nightworksio/lunarlight-shared';

import { Comparison } from './comparison.ts';
import { type Compares, alikeOf, handable } from './wasm.ts';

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
    /** What compares two values the module reads, where it is in use. */
    readonly #module: Compares | undefined;

    constructor(uuids = true, hex: Iterable<number> = [32], moments = true) {
        this.#uuids = uuids;
        this.#hex = new Set(hex);
        this.#moments = moments;
        this.#module = alikeOf(uuids, this.#hex, moments);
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
     *
     * Where the wasm module is in use, the module compares two values, unless one of them is no JSON
     * it reads: one that holds what JSON cannot write (`undefined`, a number that is not finite, an
     * object that is no plain one, a list with a hole), half of a pair of surrogates, or lists and
     * objects more than 127 deep.
     *
     * @throws TypeError for one that is no JSON the module reads, where the module is required.
     */
    difference(held: unknown, taken: unknown): Difference | undefined {
        const pointers =
            this.#module !== undefined &&
            handable(plain(held, JSON_DEPTH) && plain(taken, JSON_DEPTH), 'JSON')
                ? (JSON.parse(
                      this.#module.difference(JSON.stringify(held), JSON.stringify(taken)),
                  ) as string[] | null)
                : new Comparison(this.#uuids, this.#hex, this.#moments).first(held, taken);
        return pointers === undefined || pointers === null ? undefined : new Difference(pointers);
    }
}

/**
 * Where two values first differ, as JSON Pointers (RFC 6901).
 *
 * The first points into the values. Where the difference is inside a text that holds JSON in both,
 * the next points into that document, and so on. It says where and never what, so it can be shown
 * wherever the values cannot. A map may be keyed by the very token it is about, so each key the
 * rules that ship would change, read as a text, is written as the marker `[REDACTED]` in the
 * pointers an {@link Alike} answers.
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

/**
 * Whether `value` is JSON as `JSON.parse` answers it, with no list or object in it more than `room`
 * deep, so that what the module is handed is what the package's own code would compare.
 */
function plain(value: unknown, room: number): boolean {
    if (typeof value === 'string') {
        return isWellFormed(value);
    }
    if (typeof value === 'number') {
        return Number.isFinite(value);
    }
    if (typeof value !== 'object' || value === null) {
        return value === null || typeof value === 'boolean';
    }
    const prototype: unknown = Object.getPrototypeOf(value);
    const fields = Object.entries(value);
    const list = Array.isArray(value) && prototype === Array.prototype;
    return (
        room > 0 &&
        (list
            ? fields.length === (value as readonly unknown[]).length
            : prototype === Object.prototype || prototype === null) &&
        fields.every(([name, held]) => plain(name, room) && plain(held, room - 1))
    );
}
