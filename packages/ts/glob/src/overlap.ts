// Whether one path matches two globs: the two walked side by side, a row of pairs of places at a
// time.

import { ANY, type Range, SLASH_RANGE, point, without } from './class.ts';
import { type Read, type Token, isRun } from './tokens.ts';

/**
 * Whether a path matches both `ours` and `theirs`, worked out by a sweep over every pair of places,
 * one in each glob, that a path can reach in both at once.
 *
 * Every step leads from a pair to one no lower in either glob: a token that takes nothing to a
 * place after it, and a character taken to the same place or the next. So the pairs are swept row
 * by row, a row being every place in `theirs` beside one place in `ours`, and each row from its
 * first place to its last; every pair that leads to one is swept before it. Only the rows a step
 * can still reach are held, in a ring: the one swept, and those as far ahead as a deep segment
 * leaps. A row that holds no pair is swept at once, so the sweep goes on to the end of `ours`.
 */
export function meets(ours: Read, theirs: Read): boolean {
    const [mine, others] = [sets(ours), sets(theirs)];
    // How many rows past its own a step from one may reach.
    let reach = 1;
    for (const [at, token] of ours.tokens.entries()) {
        if (token.kind === 'skip') {
            reach = Math.max(reach, token.past - at);
        }
    }
    const held = reach + 1;
    const rows = Array.from({ length: held }, () => new Row(theirs.tokens.length + 1));
    // The row of the place `below` of `ours`, which the ring holds while it can be reached.
    const rowOf = (below: number) => rows[below % held];
    rowOf(0)?.mark(0);
    for (let at = 0; at <= ours.tokens.length; at += 1) {
        const row = rowOf(at);
        if (row === undefined) {
            return false;
        }
        for (let on = row.next(0); on !== undefined; on = row.next(on + 1)) {
            if (at === ours.tokens.length && on === theirs.tokens.length) {
                return true;
            }
            // A token that may take nothing is passed over, by either glob alone: `theirs`'s
            // within this row, ahead of `on`.
            passed(theirs.tokens, on, (ahead) => {
                row.mark(ahead);
            });
            passed(ours.tokens, at, (below) => {
                rowOf(below)?.mark(on);
            });
            // Past the last token of either glob, nothing more is taken.
            const [token, theirToken, set, theirSet] = [
                ours.tokens[at],
                theirs.tokens[on],
                mine[at],
                others[on],
            ];
            if (
                token === undefined ||
                theirToken === undefined ||
                set === undefined ||
                theirSet === undefined
            ) {
                continue;
            }
            if (meet(set, theirSet)) {
                // A run of `ours` leads within its row, to `on` itself where `theirs` takes a run
                // too.
                rowOf(after(token, at))?.mark(after(theirToken, on));
            }
        }
        row.clear();
    }
    return false;
}

/** The characters each token takes, as ranges of scalar values in order: none for a skip. */
function sets(read: Read): Range[][] {
    const wild = read.segments ? without(ANY, [SLASH_RANGE]) : [...ANY];
    return read.tokens.map((token) => {
        switch (token.kind) {
            case 'char': {
                const value = point(token.character);
                return [[value, value]];
            }
            case 'rest':
                return [...ANY];
            case 'skip':
                return [];
            case 'class':
                return token.class.set(read.segments);
            default:
                return wild;
        }
    });
}

/** Hands `reached` each place a path at the place `at` reaches without taking a character. */
function passed(tokens: readonly Token[], at: number, reached: (place: number) => void): void {
    const token = tokens[at];
    if (isRun(token) || token?.kind === 'skip') {
        reached(at + 1);
    }
    if (token?.kind === 'skip') {
        reached(token.past);
    }
}

/** Whether two sets of ranges, each in order and none touching another, share a value. */
export function meet(one: readonly Range[], other: readonly Range[]): boolean {
    let [at, on] = [0, 0];
    for (;;) {
        const [mine, theirs] = [one[at], other[on]];
        if (mine === undefined || theirs === undefined) {
            return false;
        }
        if (mine[0] <= theirs[1] && theirs[0] <= mine[1]) {
            return true;
        }
        // The range that ends first meets no later range of the other. Two that end alike met
        // above.
        if (mine[1] < theirs[1]) {
            at += 1;
        } else {
            on += 1;
        }
    }
}

/**
 * The place a token at `at` leads to once it takes a character: itself, for a token that takes any
 * run, and the next place otherwise.
 */
function after(token: Token, at: number): number {
    return isRun(token) ? at : at + 1;
}

/**
 * One row of the sweep: a mark for each place of the other glob, set where the pair is reached, and
 * the first and the last place set, so that a sweep and a clearing read no more of the row than
 * holds a pair. Two globs that walk side by side reach a few places of each row, and a row is as
 * long as a glob.
 */
export class Row {
    readonly #places: Uint8Array;
    #low = Number.POSITIVE_INFINITY;
    #high = -1;

    /** A row of `width` places, none reached. */
    constructor(width: number) {
        this.#places = new Uint8Array(width);
    }

    /** Marks the place `on` as reached. */
    mark(on: number): void {
        this.#places[on] = 1;
        this.#low = Math.min(this.#low, on);
        this.#high = Math.max(this.#high, on);
    }

    /** The first place at `from` or past it that is reached. */
    next(from: number): number | undefined {
        for (let on = Math.max(from, this.#low); on <= this.#high; on += 1) {
            if (this.#places[on] === 1) {
                return on;
            }
        }
        return undefined;
    }

    /** Unmarks every place, writing only the places between the first and the last marked. */
    clear(): void {
        this.#places.fill(0, this.#low, this.#high + 1);
        this.#low = Number.POSITIVE_INFINITY;
        this.#high = -1;
    }
}
