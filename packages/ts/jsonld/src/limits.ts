// How much of a page is read, how deep, and how far its data is walked.

import { counts } from '@nightworksio/lunarlight-shared';
import { Limits as JsonLimits } from '@nightworksio/lunarlight-json';

/**
 * How many bytes of a page's UTF-8 are read by default: 10 MiB. The HTML of a page a site serves is
 * tens or hundreds of kilobytes, and that of the largest, a long article or a shop's listing with
 * its data inline, a few megabytes; a page past this one is not read at all, since reading costs
 * time in its bytes.
 */
export const PAGE_BYTES: number = 10 * 1024 * 1024;

/**
 * How deep the elements of a page are read by default: 512. A page built by a tool nests a few
 * dozen elements, and one whose tags a template left open a few hundred, so a page nested deeper on
 * purpose stops there. What a tag ends is looked up, not searched for among the elements open, so
 * the depth adds no time to a tag.
 */
export const HTML_DEPTH = 512;

/**
 * How many members deep a node is taken by default: 6. A page names the thing it is about at the
 * top of a block or of its `@graph`, and the parts of that thing a step or two below it, as a
 * recipe under a web page's `mainEntity` and its rating under the recipe; past a few steps an
 * object is a detail of a detail.
 */
export const DEPTH = 6;

/**
 * How much of a page is read, how deep its elements are read, how far into each block a node is
 * taken, and the limits each block's JSON is read within.
 *
 * A page is a stranger's text, and the reader of its HTML keeps what each tag asks of the elements
 * open, so a page costs time in its bytes: they are bounded, as the depth of its elements is, and a
 * page past its bytes is not read at all. The JSON of a block is held to the json package's own
 * limits, and the walk of it to a depth of members. Every count of bytes is of UTF-8, as in Rust.
 *
 * `new Limits()` gives the defaults, and each method that sets a bound answers new limits.
 */
export class Limits {
    readonly #pageBytes: number;
    readonly #htmlDepth: number;
    readonly #depth: number;
    readonly #json: JsonLimits;

    /**
     * At most `pageBytes` bytes of a page, read `htmlDepth` deep, a node taken `depth` members
     * deep, and each block's JSON read within `json`: {@link PAGE_BYTES}, {@link HTML_DEPTH},
     * {@link DEPTH} and the json package's own limits, a megabyte and 128 deep, where they are not
     * said.
     *
     * @throws {RangeError} where a bound is not a whole number, or is negative
     */
    constructor(
        pageBytes: number = PAGE_BYTES,
        htmlDepth: number = HTML_DEPTH,
        depth: number = DEPTH,
        json: JsonLimits = new JsonLimits(),
    ) {
        [this.#pageBytes, this.#htmlDepth, this.#depth] = counts(pageBytes, htmlDepth, depth);
        this.#json = json;
    }

    /**
     * The same limits, reading no page of more than `bytes` bytes: one is not read, has no blocks,
     * and stops with `too_large` at the byte past the bound.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    pageBytes(bytes: number): Limits {
        return new Limits(bytes, this.#htmlDepth, this.#depth, this.#json);
    }

    /**
     * The same limits, reading the elements of a page at most `depth` deep. A page nested deeper
     * stops being read at the element past it, and keeps every block before it.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    htmlDepth(depth: number): Limits {
        return new Limits(this.#pageBytes, depth, this.#depth, this.#json);
    }

    /**
     * The same limits, taking a node at most `depth` members below a block's own value: 0 takes
     * only what a block states at its top, its arrays and its `@graph` flattened.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    depth(depth: number): Limits {
        return new Limits(this.#pageBytes, this.#htmlDepth, depth, this.#json);
    }

    /** The same limits, reading each block as JSON within `limits`; one past them is skipped. */
    json(limits: JsonLimits): Limits {
        return new Limits(this.#pageBytes, this.#htmlDepth, this.#depth, limits);
    }

    /** The most bytes of a page that are read. */
    mostPageBytes(): number {
        return this.#pageBytes;
    }

    /** How deep the elements of a page are read. */
    mostHtmlDepth(): number {
        return this.#htmlDepth;
    }

    /** How many members below a block's own value a node is taken. */
    mostDepth(): number {
        return this.#depth;
    }

    /** The limits each block's JSON is read within. */
    jsonLimits(): JsonLimits {
        return this.#json;
    }
}
