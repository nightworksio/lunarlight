// How much CBOR is read.

import { counts } from '@nightworksio/lunarlight-shared';

/** 64 KiB of bytes. */
export const MOST_BYTES: number = 64 * 1024;

/** 16 levels of maps and arrays, four times the four CTAP2 lets an authenticator write. */
export const MOST_DEPTH = 16;

/** 4096 items, each key and each value of a map one. */
export const MOST_ITEMS = 4096;

/**
 * How much CBOR is read: its bytes, how deep its maps and arrays nest, and how many items it holds.
 *
 * Each grows with the bytes in its own way: a few kilobytes of empty arrays nest past any stack, and
 * a few kilobytes of one-byte items are many times that once read. So each has a bound of its own,
 * and bytes past one are refused before the rest is read.
 *
 * `new Limits()` gives the defaults, and each method that sets a bound answers new limits.
 */
export class Limits {
    readonly #bytes: number;
    readonly #depth: number;
    readonly #items: number;

    /** @throws {RangeError} where a bound is not a whole number, or is negative */
    constructor(
        bytes: number = MOST_BYTES,
        depth: number = MOST_DEPTH,
        items: number = MOST_ITEMS,
    ) {
        [this.#bytes, this.#depth, this.#items] = counts(bytes, depth, items);
    }

    /**
     * The same limits, reading at most `bytes` bytes.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    bytes(bytes: number): Limits {
        return new Limits(bytes, this.#depth, this.#items);
    }

    /**
     * The same limits, reading maps and arrays at most `depth` levels deep: the outermost is the
     * first level, and an item that is neither nests nothing.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    depth(depth: number): Limits {
        return new Limits(this.#bytes, depth, this.#items);
    }

    /**
     * The same limits, reading at most `items` items, the outermost among them, and each key and each
     * value of a map one.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    items(items: number): Limits {
        return new Limits(this.#bytes, this.#depth, items);
    }

    /** The most bytes read. */
    mostBytes(): number {
        return this.#bytes;
    }

    /** The deepest maps and arrays are read. */
    mostDepth(): number {
        return this.#depth;
    }

    /** The most items read. */
    mostItems(): number {
        return this.#items;
    }
}
