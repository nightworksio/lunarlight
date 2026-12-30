// How much a schema and a check may take on.

import { counts } from '@nightworksio/lunarlight-shared';
import { Limits as JsonLimits } from '@nightworksio/lunarlight-json';

/** The most bytes of each document, a schema or a value checked: a mebibyte, as `json` reads. */
export const BYTES: number = 1024 * 1024;

/** The most arrays and objects open at once in each document, as `json` reads. */
export const DEPTH = 128;

/**
 * The deepest a caller may set the depth or the nesting to: a schema is read and a value checked a
 * call for each level, and this many calls fit in the smallest stack a runtime is given.
 */
export const MOST_DEPTH = 512;

/** The most documents one schema is read from. */
export const DOCUMENTS = 256;

/** The most schemas, `true` and `false` among them, in all the documents together. */
export const SCHEMAS = 10_000;

/**
 * The most instructions one pattern compiles to. A count of repetitions writes its pattern that
 * many times, so `a{1000}` is a thousand.
 */
export const PATTERN = 2_000;

/**
 * The most schemas applied within each other in one check: a `$ref`, an `allOf` and an item each
 * go one deeper.
 */
export const NESTING = 256;

/**
 * The most work one check does, counted as one for each schema applied; for each pair of values
 * compared, the characters of the shorter of two strings, the significant digits of the shorter of
 * two numbers, and one for any other pair; for each member looked up, the characters of its key;
 * for each keyword a number is held to, its significant digits; each of these at least one; for
 * each pattern searched, its instructions, each class counted by its ranges, times the characters
 * of the text and one; and, where formats are asserted, the characters of each string held to one
 * and one.
 *
 * It is also the most work reading a model does, counted as one for each schema read, one and its
 * name's and doc's characters for each field, and for each type read in place, where it is kept and
 * each time it is written again, one for each type, field, variant and constant in it and each
 * character of what they are called and say.
 */
export const WORK = 10_000_000;

/** Each bound of {@link Limits}, by the name of the method that sets it. */
export interface Bounds {
    readonly bytes: number;
    readonly depth: number;
    readonly documents: number;
    readonly schemas: number;
    readonly pattern: number;
    readonly nesting: number;
    readonly work: number;
}

/**
 * The most a schema and a check take on. Each bound refuses what passes it, so a hostile schema or
 * document costs what the caller allowed and no more.
 *
 * `new Limits()` gives the bounds in the constants beside it, which are enough for any schema
 * written by hand and any document a service answers with, and each method that sets a bound
 * answers new limits.
 */
export class Limits {
    readonly #bytes: number;
    readonly #depth: number;
    readonly #documents: number;
    readonly #schemas: number;
    readonly #pattern: number;
    readonly #nesting: number;
    readonly #work: number;

    /**
     * The limits of these bounds, the depth and the nesting held to {@link MOST_DEPTH}.
     *
     * @throws {RangeError} where a bound is not a whole number, or is negative
     */
    constructor(
        bytes: number = BYTES,
        depth: number = DEPTH,
        documents: number = DOCUMENTS,
        schemas: number = SCHEMAS,
        pattern: number = PATTERN,
        nesting: number = NESTING,
        work: number = WORK,
    ) {
        [
            this.#bytes,
            this.#depth,
            this.#documents,
            this.#schemas,
            this.#pattern,
            this.#nesting,
            this.#work,
        ] = counts(
            bytes,
            Math.min(depth, MOST_DEPTH),
            documents,
            schemas,
            pattern,
            Math.min(nesting, MOST_DEPTH),
            work,
        );
    }

    /** The same limits, reading at most `bytes` bytes of each document. */
    bytes(bytes: number): Limits {
        return this.#with({ bytes });
    }

    /**
     * The same limits, reading each document at most `depth` deep, and never deeper than
     * {@link MOST_DEPTH}.
     */
    depth(depth: number): Limits {
        return this.#with({ depth });
    }

    /** The same limits, reading at most `documents` documents. */
    documents(documents: number): Limits {
        return this.#with({ documents });
    }

    /** The same limits, reading at most `schemas` schemas. */
    schemas(schemas: number): Limits {
        return this.#with({ schemas });
    }

    /** The same limits, compiling each pattern to at most `pattern` instructions. */
    pattern(pattern: number): Limits {
        return this.#with({ pattern });
    }

    /**
     * The same limits, applying at most `nesting` schemas within each other, and never more than
     * {@link MOST_DEPTH}.
     */
    nesting(nesting: number): Limits {
        return this.#with({ nesting });
    }

    /** The same limits, doing at most `work` work in one check, and in reading one model. */
    work(work: number): Limits {
        return this.#with({ work });
    }

    /** The most bytes of each document. */
    mostBytes(): number {
        return this.#bytes;
    }

    /** The deepest each document is read. */
    mostDepth(): number {
        return this.#depth;
    }

    /** The most documents. */
    mostDocuments(): number {
        return this.#documents;
    }

    /** The most schemas. */
    mostSchemas(): number {
        return this.#schemas;
    }

    /** The most instructions of one pattern. */
    mostPattern(): number {
        return this.#pattern;
    }

    /** The most schemas applied within each other. */
    mostNesting(): number {
        return this.#nesting;
    }

    /** The most work of one check, and of reading one model. */
    mostWork(): number {
        return this.#work;
    }

    /** @internal The limits `json` reads each document within. */
    json(): JsonLimits {
        return new JsonLimits(this.#bytes, this.#depth);
    }

    /** These limits, with what `changed` sets set. */
    #with(changed: Partial<Bounds>): Limits {
        const now = { ...this.toJSON(), ...changed };
        return new Limits(
            now.bytes,
            now.depth,
            now.documents,
            now.schemas,
            now.pattern,
            now.nesting,
            now.work,
        );
    }

    /** Each bound, which says nothing of a document. */
    toJSON(): Bounds {
        return {
            bytes: this.#bytes,
            depth: this.#depth,
            documents: this.#documents,
            schemas: this.#schemas,
            pattern: this.#pattern,
            nesting: this.#nesting,
            work: this.#work,
        };
    }
}
