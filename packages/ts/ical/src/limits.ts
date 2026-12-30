// How much of a calendar file is read.

import { counts } from '@nightworksio/lunarlight-shared';

/** 16 MiB of file. */
export const MOST_BYTES: number = 16 * 1024 * 1024;

/** 256 KiB of one line once its folds are joined, which holds a small attachment written into the file. */
export const MOST_LINE_BYTES: number = 256 * 1024;

/** 50 000 components, events and their alarms and zones together. */
export const MOST_COMPONENTS = 50_000;

/** 200 000 properties. */
export const MOST_PROPERTIES = 200_000;

/**
 * 1 000 000 parameter values, all the properties' together: an attendee has a dozen at most, and an
 * empty value is one byte written and a string held.
 */
export const MOST_PARAMS = 1_000_000;

/** 8 levels of components, where RFC 5545 has three: a calendar, an event, and its alarm. */
export const MOST_DEPTH = 8;

/**
 * How much of a calendar file is read: its bytes, one line once its folds are joined, its
 * components, its properties, its parameter values, and how deep components nest.
 *
 * A cap on a file is a cap on the file, not on what it is read into: a property is a few bytes
 * written and many held, so a file of nothing but short properties, or of one property with
 * thousands of empty parameter values, is many times larger read than written. So each thing that
 * grows with the file has a limit of its own, and a file past one is refused with the limit named,
 * before the rest is read. Every count of bytes is of UTF-8, as in Rust.
 *
 * `new Limits()` gives the defaults, and each method that sets a bound answers new limits.
 */
export class Limits {
    readonly #bytes: number;
    readonly #lineBytes: number;
    readonly #components: number;
    readonly #properties: number;
    readonly #params: number;
    readonly #depth: number;

    /** @throws {RangeError} where a bound is not a whole number, or is negative */
    constructor(
        bytes: number = MOST_BYTES,
        lineBytes: number = MOST_LINE_BYTES,
        components: number = MOST_COMPONENTS,
        properties: number = MOST_PROPERTIES,
        params: number = MOST_PARAMS,
        depth: number = MOST_DEPTH,
    ) {
        [
            this.#bytes,
            this.#lineBytes,
            this.#components,
            this.#properties,
            this.#params,
            this.#depth,
        ] = counts(bytes, lineBytes, components, properties, params, depth);
    }

    /**
     * The same limits, reading at most `bytes` of a file, its byte order mark and its line ends
     * counted.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    bytes(bytes: number): Limits {
        return new Limits(
            bytes,
            this.#lineBytes,
            this.#components,
            this.#properties,
            this.#params,
            this.#depth,
        );
    }

    /**
     * The same limits, reading at most `bytes` of one line once its folds are joined, its line end
     * and the space or tab that starts each fold not counted.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    lineBytes(bytes: number): Limits {
        return new Limits(
            this.#bytes,
            bytes,
            this.#components,
            this.#properties,
            this.#params,
            this.#depth,
        );
    }

    /**
     * The same limits, reading at most `components` components, each calendar among them.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    components(components: number): Limits {
        return new Limits(
            this.#bytes,
            this.#lineBytes,
            components,
            this.#properties,
            this.#params,
            this.#depth,
        );
    }

    /**
     * The same limits, reading at most `properties` properties, `BEGIN` and `END` not counted.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    properties(properties: number): Limits {
        return new Limits(
            this.#bytes,
            this.#lineBytes,
            this.#components,
            properties,
            this.#params,
            this.#depth,
        );
    }

    /**
     * The same limits, reading at most `params` parameter values, all the file's properties
     * together.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    params(params: number): Limits {
        return new Limits(
            this.#bytes,
            this.#lineBytes,
            this.#components,
            this.#properties,
            params,
            this.#depth,
        );
    }

    /**
     * The same limits, reading components at most `depth` deep, a calendar being one.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    depth(depth: number): Limits {
        return new Limits(
            this.#bytes,
            this.#lineBytes,
            this.#components,
            this.#properties,
            this.#params,
            depth,
        );
    }

    /** The most bytes of a file that are read. */
    mostBytes(): number {
        return this.#bytes;
    }

    /** The most bytes of one line that are read. */
    mostLineBytes(): number {
        return this.#lineBytes;
    }

    /** The most components that are read. */
    mostComponents(): number {
        return this.#components;
    }

    /** The most properties that are read. */
    mostProperties(): number {
        return this.#properties;
    }

    /** The most parameter values that are read. */
    mostParams(): number {
        return this.#params;
    }

    /** The deepest components that are read. */
    mostDepth(): number {
        return this.#depth;
    }
}
