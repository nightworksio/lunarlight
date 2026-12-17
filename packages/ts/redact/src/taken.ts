// Where each marker a redactor writes stands in the text it was given.
//
// A text is read again after what a reading removed, up to READINGS times, and a later reading may
// take a marker of an earlier one into one of its own. So what a marker stands for is followed back
// through every reading to the text as it was given.

import type { Range } from './scan.ts';

/**
 * A marker a reading writes: where it stands in what was read, the rule it is counted for, and
 * whether a rule took what it stands for, rather than it being a marker that was there already and
 * is written back.
 */
export interface Mark {
    start: number;
    end: number;
    readonly order: number;
    readonly taken: boolean;
    shown: Shown;
    /**
     * The quote in what was read that the marker is written between, where it stands for a number, or
     * a list or an object that its bracket closes, after a quoted key.
     */
    quote?: Range;
}

/**
 * Which marker a mark is written as, by the known values it stands for, where the redactor names
 * them: `open` where no known value of a name is in it, the named marker itself where every known
 * value in it has that one name, and `plain` where values of different names are in it, or one of
 * none, as a name would say less than is so. What a key or a shape takes beside them changes
 * nothing: the value is still the named one. A redactor holds each named marker once, so two are
 * of one name where they are the same one.
 */
export type Shown = 'open' | 'plain' | Uint8Array;

/** How a mark that is `one` is written once `other` is in it as well. */
export function shownWith(one: Shown, other: Shown): Shown {
    if (one === 'open') {
        return other;
    }
    if (other === 'open' || one === other) {
        return one;
    }
    return 'plain';
}

/**
 * A run of the text as it reads now, and where it came from in the text as it was given: the same
 * bytes, or a marker that stands for `given`.
 */
interface Piece {
    readonly now: Range;
    readonly given: Range;
    readonly taken: boolean;
}

/** Where each part of a text as it reads now came from. */
export class Places {
    #pieces: Piece[];

    /** A text of `length` bytes that nothing has been read in yet. */
    constructor(length: number) {
        this.#pieces = [{ now: [0, length], given: [0, length], taken: false }];
    }

    /**
     * The places after a reading of the text as it reads now, `length` bytes, wrote `marks`, each a
     * marker as many bytes long as `marker` answers for it. A mark that was a marker already is the
     * same bytes again.
     */
    read(marks: readonly Mark[], length: number, marker: (mark: Mark) => number): void {
        const pieces: Piece[] = [];
        let at = 0;
        let written = 0;
        for (const mark of marks) {
            written = this.#copied([at, mark.start], written, pieces);
            if (mark.taken) {
                const given: Range = [this.#start(mark.start), this.#end(mark.end)];
                const end = written + marker(mark);
                pieces.push({ now: [written, end], given, taken: true });
                written = end;
            } else {
                written = this.#copied([mark.start, mark.end], written, pieces);
            }
            at = mark.end;
        }
        this.#copied([at, length], written, pieces);
        this.#pieces = pieces;
    }

    /**
     * The ranges of the text as it was given that a marker in the text as it reads now stands for.
     *
     * A marker written between quotes is read again as a marker, a wall within them, which cuts it in
     * three pieces. Pieces that follow one another and stand for the same text are the one marker
     * they were cut from.
     */
    taken(): Range[] {
        const taken: Piece[] = [];
        for (const piece of this.#pieces.filter((one) => one.taken)) {
            const last = taken.at(-1);
            if (last?.now[1] === piece.now[0] && sameRange(last.given, piece.given)) {
                taken[taken.length - 1] = { ...last, now: [last.now[0], piece.now[1]] };
            } else {
                taken.push(piece);
            }
        }
        return taken.map((piece) => piece.given);
    }

    /**
     * Adds the pieces that `range` of the text as it reads now is copied as, from `written` on, and
     * answers where what follows them starts.
     */
    #copied([from, to]: Range, written: number, pieces: Piece[]): number {
        let at = written;
        // No piece is empty but that of an empty text, which nothing ends after, so one that ends
        // after `from` and starts before `to` shares some of the range.
        let index = this.#first((end) => end > from);
        let piece = this.#pieces[index];
        while (piece !== undefined && piece.now[0] < to) {
            const start = Math.max(from, piece.now[0]);
            const length = Math.min(to, piece.now[1]) - start;
            const offset = piece.given[0] + start - piece.now[0];
            const given: Range = piece.taken ? piece.given : [offset, offset + length];
            pieces.push({ now: [at, at + length], given, taken: piece.taken });
            at += length;
            index++;
            piece = this.#pieces[index];
        }
        return at;
    }

    /** Where in the text as it was given what starts at `at` now starts. */
    #start(at: number): number {
        const piece = this.#pieces[this.#first((end) => end > at)];
        if (piece === undefined) {
            return at;
        }
        return piece.taken ? piece.given[0] : piece.given[0] + at - piece.now[0];
    }

    /** Where in the text as it was given what ends at `at` now ends. */
    #end(at: number): number {
        const piece = this.#pieces[this.#first((end) => end >= at)];
        if (piece === undefined) {
            return at;
        }
        return piece.taken ? piece.given[1] : piece.given[1] - piece.now[1] + at;
    }

    /**
     * The first piece whose end, in the text as it reads now, `past` holds for. The pieces are in
     * order and apart, so it holds for every piece after it, and a reading of many markers is not
     * one walk over the pieces for each.
     */
    #first(past: (end: number) => boolean): number {
        let low = 0;
        let high = this.#pieces.length;
        while (low < high) {
            const middle = (low + high) >>> 1;
            const piece = this.#pieces[middle];
            if (piece !== undefined && past(piece.now[1])) {
                high = middle;
            } else {
                low = middle + 1;
            }
        }
        return low;
    }
}

function sameRange([start, end]: Range, [otherStart, otherEnd]: Range): boolean {
    return start === otherStart && end === otherEnd;
}
