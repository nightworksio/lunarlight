// Where each marker a redactor writes stands in the text it was given.
//
// A text is read again after what a reading removed, up to MOST_READINGS times, and a later
// reading may take a marker of an earlier one into one of its own. So what a marker stands for is followed back
// through every reading to the text as it was given.

import { type Range, firstOf } from './scan.ts';

/**
 * A marker a reading writes: where it stands in what was read, the rule it is counted for, and
 * whether a rule took what it stands for, rather than it being a marker that was there already and
 * is written back.
 */
export interface Mark {
    start: number;
    end: number;
    order: number;
    taken: boolean;
    shown: Shown;
    /** What a marker is drawn from, where markers are. */
    value: Value;
    /** Of a mark left open, what it is written as where it is not named, as its text is let go of. */
    readonly drawn?: Uint8Array;
    /**
     * The quote in what was read that the marker is written between, where it stands for a number, or
     * a list or an object that its bracket closes, after a quoted key.
     */
    quote?: Range;
}

/** What of a mark says where its marker stands. */
export type Placed = Readonly<Pick<Mark, 'start' | 'end' | 'order' | 'taken'>>;

/**
 * A mark that goes on past the text that was let go of, and is named: a value of another name that
 * starts further on and overlaps it would make it the plain marker, so it is not written yet. It is
 * `shown` by the marker that names it until then.
 */
export type LeftOpen = Mark & { readonly drawn: Uint8Array; readonly shown: Uint8Array };

/**
 * The longest text a rule took from where a mark starts: where it ends, and whether it is a `part` of
 * a value alone, which no marker is drawn from. What another rule took from further on is none of
 * it, as a stream may have let go of the mark before that is read.
 */
export interface Value {
    readonly end: number;
    readonly part: boolean;
}

/** The longest of two, and of two as long, a part where either is one. */
export function longest(one: Value, other: Value): Value {
    if (one.end > other.end) {
        return one;
    }
    if (one.end < other.end) {
        return other;
    }
    return { end: one.end, part: one.part || other.part };
}

/**
 * Which marker a mark is written as, by the known values it stands for, where the redactor names
 * them: `open` where no known value of a name is in it, the named marker itself where every known
 * value in it has that one name, and `plain` where values of different names are in it, or one of
 * none, as a name would say less than is so. What a key or a shape takes beside them changes
 * nothing: the value is still the named one. A private key that goes on past its line is named by
 * what starts on that line alone, as a stream writes its marker when the line ends. A redactor holds
 * each named marker once, so two are of one name where they are the same one.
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
 * bytes, or a marker that stands for `given`, with the order of the rule it is counted for.
 */
interface Piece {
    readonly now: Range;
    readonly given: Range;
    readonly order?: number | undefined;
}

/** A range of a text as it was given that a marker stands for, and the rule it is counted for. */
export interface Taken {
    readonly given: Range;
    readonly order: number;
}

/** Where each part of a text as it reads now came from. */
export class Places {
    #pieces: Piece[];

    /** A text of `length` bytes that nothing has been read in yet. */
    constructor(length: number) {
        this.#pieces = [{ now: [0, length], given: [0, length] }];
    }

    /** The places once what reads before `from` now is let go of, with no marker in its place. */
    after(from: number): void {
        const pieces: Piece[] = [];
        this.#copied([from, Infinity], 0, pieces);
        this.#pieces = pieces;
    }

    /** Each run of the text as it reads now that is the same bytes as it was given, with where. */
    kept(): { readonly now: Range; readonly given: Range }[] {
        return this.#pieces.filter(({ order }) => order === undefined);
    }

    /**
     * The places after a reading of the text as it reads now wrote `marks`, each a marker as many
     * bytes long as `marker` answers for it. A mark that was a marker already is the
     * same bytes again.
     */
    read<M extends Placed>(marks: readonly M[], marker: (mark: M) => number): void {
        const pieces: Piece[] = [];
        let at = 0;
        let written = 0;
        for (const mark of marks) {
            written = this.#copied([at, mark.start], written, pieces);
            if (mark.taken) {
                const given: Range = [this.#start(mark.start), this.#end(mark.end)];
                const end = written + marker(mark);
                pieces.push({ now: [written, end], given, order: mark.order });
                written = end;
            } else {
                written = this.#copied([mark.start, mark.end], written, pieces);
            }
            at = mark.end;
        }
        this.#copied([at, Infinity], written, pieces);
        this.#pieces = pieces;
    }

    /**
     * The ranges of the text as it was given that a marker in the text as it reads now stands for,
     * each with the order of the rule it is counted for.
     *
     * A marker written between quotes is read again as a marker, a wall within them, which cuts it in
     * three pieces. Those stand for the same text, one after another, and are the one marker they
     * were cut from.
     */
    taken(): Taken[] {
        const taken: Taken[] = [];
        for (const { given, order } of this.#pieces) {
            const last = taken.at(-1);
            const again = last !== undefined && sameRange(last.given, given);
            if (order !== undefined && !again) {
                taken.push({ given, order });
            }
        }
        return taken;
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
            const { order } = piece;
            const given: Range = order === undefined ? [offset, offset + length] : piece.given;
            pieces.push({ now: [at, at + length], given, order });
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
        return piece.order === undefined ? piece.given[0] + at - piece.now[0] : piece.given[0];
    }

    /** Where in the text as it was given what ends at `at` now ends. */
    #end(at: number): number {
        const piece = this.#pieces[this.#first((end) => end >= at)];
        if (piece === undefined) {
            return at;
        }
        return piece.order === undefined ? piece.given[1] - piece.now[1] + at : piece.given[1];
    }

    /**
     * The first piece whose end, in the text as it reads now, `past` holds for. The pieces are in
     * order and apart, so it holds for every piece after it.
     */
    #first(past: (end: number) => boolean): number {
        return firstOf(this.#pieces, ({ now }) => past(now[1]));
    }
}

function sameRange([start, end]: Range, [otherStart, otherEnd]: Range): boolean {
    return start === otherStart && end === otherEnd;
}
