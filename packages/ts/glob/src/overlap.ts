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
 * can still reach are held: the one swept, first, and those ahead of it that a step has reached,
 * which are no more than a deep segment leaps. A row is let go once it is swept, and a row that
 * holds no pair is swept at once, so the sweep goes on to the end of `ours`.
 */
export function meets(ours: Read, theirs: Read): boolean {
    const [mine, others] = [sets(ours), sets(theirs)];
    const width = theirs.tokens.length + 1;
    const start = new Row(width);
    start.mark(0);
    // The rows held, the one swept first.
    const rows: Row[] = [start];
    for (let at = 0; at <= ours.tokens.length; at += 1) {
        // The row of the place `below` of `ours`, made the first time it is asked for.
        const rowOf = (below: number): Row => (rows[below - at] ??= new Row(width));
        const row = rowOf(at);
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
                rowOf(below).mark(on);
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
                rowOf(after(token, at)).mark(after(theirToken, on));
            }
        }
        rows.shift();
    }
    return false;
}

/**
 * The characters each token takes, as ranges of scalar values in order: a class's, and none for a
 * skip, whose class is one that takes nothing.
 */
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
            case 'one':
            case 'star':
            case 'slot':
            case 'word':
                return wild;
            default:
                return token.class.set(read.segments);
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
        // A range that ends below the other starts meets no later range of the other; two that
        // neither does share a value.
        if (mine[1] < theirs[0]) {
            at += 1;
        } else if (theirs[1] < mine[0]) {
            on += 1;
        } else {
            return true;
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
 * the first and the last place set, so that a sweep reads no more of the row than holds a pair. Two
 * globs that walk side by side reach a few places of each row, and a row is as long as a glob.
 * Before any is set, the first stands past every place and the last before every place.
 */
export class Row {
    readonly #places: Uint8Array;
    #low = Number.POSITIVE_INFINITY;
    #high = Number.NEGATIVE_INFINITY;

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
}
