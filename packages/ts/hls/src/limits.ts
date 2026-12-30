// How much of a playlist is read, and a rewrite gives back.

import { counts } from '@nightworksio/lunarlight-shared';

/** 16 MiB of a playlist, read or written. */
export const MOST_BYTES: number = 16 * 1024 * 1024;

/** 262,144 lines of a playlist. */
export const MOST_LINES = 262_144;

/** 16 MiB added to a playlist by replacing its variable references. */
export const MOST_EXPANDED: number = 16 * 1024 * 1024;

/** The bounds of `Limits`, in the order of the methods that set them. */
type Bounds = [bytes: number, lines: number, expanded: number];

/**
 * The most a reader takes on, and a rewrite gives back.
 *
 * A playlist comes from someone else's server, and a live one grows. A media playlist of a whole
 * film in two-second segments is a few hundred kilobytes and a few thousand lines; an event that
 * has run for days, a few megabytes. Its variables are bounded by what their references add when
 * they are replaced together, since a short definition used many times is how a small playlist asks
 * for a large one. Every count of bytes is of UTF-8, as in Rust.
 *
 * `new Limits()` gives the defaults, and each method that sets a bound answers new limits.
 */
export class Limits {
    #bounds: Readonly<Bounds> = [MOST_BYTES, MOST_LINES, MOST_EXPANDED];

    /**
     * The same limits, reading and writing at most `bytes` bytes.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    bytes(bytes: number): Limits {
        return this.#with([bytes, this.mostLines(), this.mostExpanded()]);
    }

    /**
     * The same limits, reading at most `lines` lines.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    lines(lines: number): Limits {
        return this.#with([this.mostBytes(), lines, this.mostExpanded()]);
    }

    /**
     * The same limits, with every variable reference together adding at most `expanded` bytes when
     * it is replaced.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    expanded(expanded: number): Limits {
        return this.#with([this.mostBytes(), this.mostLines(), expanded]);
    }

    /** The most bytes of the text, and of a rewrite of it. */
    mostBytes(): number {
        return this.#bounds[0];
    }

    /** The most lines of the text. The empty line after a last line end is not counted. */
    mostLines(): number {
        return this.#bounds[1];
    }

    /** The most bytes every variable reference together adds when it is replaced. */
    mostExpanded(): number {
        return this.#bounds[2];
    }

    /** Limits holding `bounds`, each held to be a count. */
    #with(bounds: Bounds): Limits {
        const limits = new Limits();
        limits.#bounds = counts(...bounds);
        return limits;
    }
}
