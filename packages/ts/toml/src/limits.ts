// How much of a TOML file is read.

import { counts } from '@nightworksio/lunarlight-shared';

/** A mebibyte, the most bytes a file has by default. */
export const BYTES: number = 1024 * 1024;

/** The most lines a file has by default. */
export const LINES = 100_000;

/**
 * The bounds a file is read within, as anything that holds them says them: these {@link Limits},
 * or the limits of a package that reads other files too.
 */
export interface Bounds {
    /** The most bytes of UTF-8 of a file that are read. */
    mostBytes(): number;
    /** The most lines of a file that are read. */
    mostLines(): number;
}

/**
 * How much of a TOML file is read.
 *
 * A file another program owns is a stranger's text, so both its bytes of UTF-8 and its lines are
 * bounded, and each bound is checked before the work it bounds is done. A file past either is
 * refused whole, and so is an edit that would make one. By default a mebibyte and a hundred
 * thousand lines.
 *
 * `new Limits()` gives those, and each method that sets a bound answers new limits.
 */
export class Limits implements Bounds {
    readonly #bytes: number;
    readonly #lines: number;

    /**
     * At most `bytes` bytes of UTF-8 and at most `lines` lines.
     *
     * @throws {RangeError} where a bound is not a whole number, or is negative
     */
    constructor(bytes: number = BYTES, lines: number = LINES) {
        [this.#bytes, this.#lines] = counts(bytes, lines);
    }

    /**
     * The same limits, reading at most `bytes` bytes of UTF-8 of a file.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    bytes(bytes: number): Limits {
        return new Limits(bytes, this.#lines);
    }

    /**
     * The same limits, reading at most `lines` lines of a file. A file that ends in a line end has
     * as many lines as line ends; one that does not has one more.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    lines(lines: number): Limits {
        return new Limits(this.#bytes, lines);
    }

    /** The most bytes of UTF-8 of a file that are read. */
    mostBytes(): number {
        return this.#bytes;
    }

    /** The most lines of a file that are read. */
    mostLines(): number {
        return this.#lines;
    }
}
