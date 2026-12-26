// The heights of a list's rows, and the sums of them.

/**
 * How many times the rows are paired: each level of sums is half as long as the one below it, and
 * the highest is one number. @internal
 */
export const LEVELS = 20;

/**
 * The heights of rows, with the sums of every two, of every two of those, and so on up.
 *
 * Where a row is and which row is at a place are read by passing each level once. There are always
 * as many levels, so neither takes longer in a long list than in a short one, and no loop here asks
 * when to stop. @internal
 */
export class Heights {
    /** The heights, then the sums, the lowest first. */
    readonly #levels: readonly number[][];

    constructor(rows: readonly number[]) {
        let below = [...rows];
        const levels = [below];
        Array.from({ length: LEVELS }).forEach(() => {
            const half = { length: Math.ceil(below.length / 2) };
            // The last of an odd number of them is a pair by itself.
            below = Array.from(half, (_, at) =>
                below.slice(at * 2, at * 2 + 2).reduce((sum, height) => sum + height, 0),
            );
            levels.push(below);
        });
        this.#levels = levels;
    }

    /** The height of the row at `at`. */
    of(at: number): number {
        return this.#levels[0]?.[at] ?? 0;
    }

    /** The height of all the rows. */
    total(): number {
        return this.#levels.at(-1)?.[0] ?? 0;
    }

    /** Gives the row at `at`, which is there, the height `height`. */
    set(at: number, height: number): void {
        const more = height - this.of(at);
        let place = at;
        for (const level of this.#levels) {
            level[place] = Number(level[place]) + more;
            place = Math.floor(place / 2);
        }
    }

    /** The height of the rows before `at`: how far down it starts. */
    before(at: number): number {
        let place = at;
        let sum = 0;
        for (const level of this.#levels) {
            if (place % 2 === 1) {
                sum += Number(level[place - 1]);
            }
            place = Math.floor(place / 2);
        }
        return sum;
    }

    /**
     * The row `offset` is in, or the last where it is past them all. A row starts at its own top and
     * ends just before the next one's.
     */
    at(offset: number): number {
        let place = 0;
        let rest = offset;
        for (const level of this.#levels.toReversed()) {
            place *= 2;
            const left = level[place] ?? 0;
            if (rest >= left && place + 1 < level.length) {
                rest -= left;
                place += 1;
            }
        }
        return place;
    }
}
