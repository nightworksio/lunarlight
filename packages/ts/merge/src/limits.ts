// How much of three texts is merged.

import { counts } from '@nightworksio/lunarlight-shared';

/** 65 536 lines of one text. */
export const MOST_LINES = 65_536;

/**
 * 2 048 lines left out and put in between the base and one side, which is found within some
 * seventeen megabytes at the most.
 */
export const MOST_EDITS = 2_048;

/**
 * How much a merge of texts takes on: the lines of one text, and the lines by which a side differs
 * from the base.
 *
 * The difference between two texts is found by the shortest list of lines left out and put in, and
 * the work and the memory of finding it grow with the square of that list's length. So the length
 * is bounded on its own, beside the lines of a text, and texts past a bound are refused with the
 * bound named. Nothing coarser is tried in their place: a merge that quietly matched fewer lines
 * would report conflicts the texts do not have.
 *
 * `new Limits()` gives the defaults, and each method that sets a bound answers new limits.
 */
export class Limits {
    readonly #lines: number;
    readonly #edits: number;

    /** @throws {RangeError} where a bound is not a whole number, or is negative */
    constructor(lines: number = MOST_LINES, edits: number = MOST_EDITS) {
        [this.#lines, this.#edits] = counts(lines, edits);
    }

    /**
     * The same limits, merging texts of at most `lines` lines each.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    lines(lines: number): Limits {
        return new Limits(lines, this.#edits);
    }

    /**
     * The same limits, merging a side that differs from the base by at most `edits` lines: those of
     * the base it leaves out and those it puts in, counted together, in the shortest such list
     * there is.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    edits(edits: number): Limits {
        return new Limits(this.#lines, edits);
    }

    /** The most lines of one text that are merged. */
    mostLines(): number {
        return this.#lines;
    }

    /** The most lines a side may differ from the base by. */
    mostEdits(): number {
        return this.#edits;
    }
}
