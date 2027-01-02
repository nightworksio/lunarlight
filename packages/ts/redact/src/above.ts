// What a line above an end still to come is to the body the end may run back over, and what a stream
// has looked for in the lines it holds.
import { bodyEnd, firstEnd, keepsKey } from './block.ts';
import { previous } from './body.ts';
import { noneOf } from './bytes.ts';
import { type Range, firstOf } from './scan.ts';

const isWord = noneOf(' \t');

/** A text that was found: which one, and where. */
interface Hit {
    readonly which: number;
    readonly range: Range;
}

/**
 * What a stream has looked for in what it holds, so that what arrives is looked through once, and
 * not again for each line let go of while it is held. A whole text is looked through once, and
 * starts with nothing.
 */
export class Looked {
    /** Each text the automaton found, and where, by what it is and where it starts. */
    found: Map<string, Hit> = new Map<string, Hit>();
    /** How much of what is held the automaton has read. */
    read = 0;
    /** Where the first line begins that is not known yet to end no private key. */
    ended = 0;
    /** What each line read for a body still to come is to it, by where the line after it begins. */
    above: [number, Above][] = [];
    /** The lines that have ended and are too long to be read. */
    long: Range[] = [];
    /** Where the first line begins that is not looked through for its length yet. */
    measured = 0;

    /** Holds `hit`, once however often it is found. */
    find(hit: Hit): void {
        this.found.set(`${hit.which}:${hit.range[0]}`, hit);
    }

    /**
     * Forgets the first `length` bytes of what is held, as they are let go of: what starts within
     * them, and where the rest is moves up by them.
     */
    forget(length: number): void {
        const found = this.found;
        this.found = new Map();
        for (const { which, range } of found.values()) {
            const [start, end] = range;
            if (start >= length) {
                this.find({ which, range: [start - length, end - length] });
            }
        }
        this.above = this.above
            .filter(([, { start }]) => start >= length)
            .map(([next, above]) => [next - length, { ...above, start: above.start - length }]);
        this.read = Math.max(this.read - length, 0);
        this.ended = Math.max(this.ended - length, 0);
        // A line that has ended is let go of whole.
        this.long = this.long
            .filter(([start]) => start >= length)
            .map(([start, end]) => [start - length, end - length]);
        this.measured = Math.max(this.measured - length, 0);
    }
}

/**
 * What a line above an end still to come is to the body the end may run back over: where it begins,
 * and its last word where the line can be one of a body.
 */
export interface Above {
    readonly start: number;
    readonly word?: {
        /**
         * How long it is, with a byte more where a word stands right before it: a marker may be
         * written between quotes, and the one after it is of the word then.
         */
        readonly length: number;
        /** Where it begins in its line. */
        readonly at: number;
        /** Whether a word stands right before it, with no space between. */
        readonly isTop: boolean;
        /** Whether the end of a key stands before it. */
        readonly isEnd: boolean;
        /** Whether a key begins in the line and goes on past it. */
        readonly keeps: boolean;
    };
}

/**
 * The line before the one that starts at `next`, where it starts at `floor` or after it, as
 * `looked` has it where it was read before.
 *
 * What is kept is the whole line: the same for every floor at its start or before it, as no break
 * stands within it. A line read from a floor within it is read again.
 */
export function aboveHeld(text: Uint8Array, floor: number, next: number, looked: Looked): Above {
    const at = firstOf(looked.above, ([end]) => end >= next);
    const kept = looked.above[at];
    const whole = kept?.[0] === next ? kept[1] : above(text, 0, next);
    if (whole !== kept?.[1]) {
        looked.above.splice(at, 0, [next, whole]);
    }
    return whole.start >= floor ? whole : above(text, floor, next);
}

/** What the line before the one that starts at `next`, from `floor` on, is to a body. */
function above(text: Uint8Array, floor: number, next: number): Above {
    const [start, end] = previous(text, floor, next);
    const line = text.subarray(start, end);
    const found = bodyEnd(line);
    if (found === undefined) {
        return { start };
    }
    const ahead = line.subarray(0, found[0]);
    const isTop = isWord(ahead.at(-1));
    const isEnd = firstEnd(ahead) !== undefined;
    // The lines after a key that begins in a line are its own. Holding them is no fault, so it is
    // asked only of a line that would be held for the end of its word.
    const keeps = isTop && !isEnd && keepsKey(line);
    const word = { length: found[1] - found[0] + Number(isTop), at: found[0], isTop, isEnd, keeps };
    return { start, word };
}
