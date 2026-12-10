import { counts } from './bounds.ts';

/**
 * The most a reader of a text takes on: how many bytes, and how deep; the Rust crates'
 * `lunarlight_lines::Limits`.
 *
 * What a byte and a level of depth are, and how much is enough, belong to each reader, so the
 * defaults are its own: a reader's `Limits` extends this one with a constructor that gives its
 * `BYTES` and `DEPTH` where they are not said, and says there why they are what they are. Each
 * method that sets a bound answers new limits of the reader's own class.
 */
export abstract class Limits {
    readonly #bytes: number;
    readonly #depth: number;

    /** At most `bytes` bytes, at most `depth` deep: a `RangeError` where either is no count. */
    constructor(bytes: number, depth: number) {
        [this.#bytes, this.#depth] = counts(bytes, depth);
    }

    /** The same limits, reading at most `bytes` bytes: a `RangeError` where it is no count. */
    bytes(bytes: number): this {
        return this.#with(bytes, this.#depth);
    }

    /** The same limits, reading at most `depth` deep: a `RangeError` where it is no count. */
    depth(depth: number): this {
        return this.#with(this.#bytes, depth);
    }

    /** The most bytes read. */
    mostBytes(): number {
        return this.#bytes;
    }

    /** The deepest read. */
    mostDepth(): number {
        return this.#depth;
    }

    /** Limits of this one's class, at most `bytes` bytes and `depth` deep. */
    #with(bytes: number, depth: number): this {
        // Every reader's class is made with its two bounds, as this one is.
        const Reader = this.constructor as new (bytes: number, depth: number) => this;
        return new Reader(bytes, depth);
    }
}
