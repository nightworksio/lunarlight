// Credentials in XML.

import { anyOf, has, noneOf } from './bytes.ts';
import type { Entry } from './keys.ts';
import { run } from './scan.ts';
import { isNamed } from './spared.ts';
import { type Found, isName, isRandom, isReal, isWord, named } from './values.ts';

const isSlash = anyOf(String.raw`\/`);
const isWithin = noneOf('<>');
const isBlank = anyOf('\t\n\f\r ');

/** Where the content of an element starts, and the key it is under. */
interface Started {
    readonly key: number;
    readonly start: number;
}

/**
 * The elements of one line that are named for a key and have not ended.
 *
 * An element is known for one by its end, because `<token>` alone is how a manual writes a place for
 * one. Nothing looks ahead for that end: where it comes, it finds where its element started.
 */
export class Tags {
    readonly #line: Uint8Array;
    readonly #keys: readonly Entry[];
    readonly #references: readonly Entry[] | undefined;
    readonly #started = new Map<number, number>();
    /** The last tag of the line so far, where an element starts with it. */
    #last: Started | undefined;

    constructor(line: Uint8Array, keys: readonly Entry[], references?: readonly Entry[]) {
        this.#line = line;
        this.#keys = keys;
        this.#references = references;
    }

    /** The value that ends with the tag at `at`, where it ends one. A look ends at the next tag. */
    read(at: number): Found[] {
        const line = this.#line;
        this.#last = undefined;
        // JSON may write the slash as `\/`.
        let start = run(line, isSlash, at + 1);
        const ends = start > at + 1;
        let end = run(line, isName, start);
        if (has(line, ':', end)) {
            start = end + 1;
            end = run(line, isName, start);
        }
        const [key, name] = named(line, [start, end], this.#keys) ?? [];
        if (key === undefined || name === undefined) {
            return [];
        }
        if (ends) {
            return this.#ended(key, name, at);
        }
        const close = run(line, isWithin, end);
        if (has(line, '>', close) && !has(line, '/', close - 1)) {
            this.#last = { key, start: close + 1 };
            this.#started.set(key, close + 1);
        }
        return [];
    }

    #ended(key: number, name: string, at: number): Found[] {
        const start = this.#started.get(key);
        this.#started.delete(key);
        return start !== undefined &&
            isReal(this.#line, [start, at]) &&
            run(this.#line, isBlank, start, at) < at &&
            !isNamed(this.#references, name, this.#line.subarray(start, at))
            ? [{ key, value: [start, at] }]
            : [];
    }

    /** What follows the last tag of the line, where it was cut short within a value. */
    unfinished(): Found[] {
        if (!this.#last) {
            return [];
        }
        const { key, start } = this.#last;
        const end = run(this.#line, isWord, start);
        return isRandom(this.#line, [start, end]) ? [{ key, value: [start, end] }] : [];
    }
}
