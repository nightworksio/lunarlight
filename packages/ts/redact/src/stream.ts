import { joined, same } from '@nightworksio/lunarlight-shared';

import { Looked } from './above.ts';
import { lastLine, lineEnd, lines } from './breaks.ts';
import type { Stream as Public } from './engine.ts';
import { type Report, inOrder } from './report.ts';
import { type Carried, READINGS, Rules } from './rules.ts';
import { type Range, firstOf } from './scan.ts';
import { OVERLONG, type Span } from './span.ts';
import type { LeftOpen, Places } from './taken.ts';
import { meets } from './whole.ts';

/** The longest line that is read whole, in bytes, unless the caller says otherwise. */
export const LONGEST: number = 64 * 1024;

/** What each reading after the first starts a text with. */
function afresh(): Carried[] {
    return Array.from({ length: READINGS }, () => ({}));
}

/**
 * The stream of the package's own engine, which holds back what a later piece could still change.
 * What it promises and what it holds back is said by the `Stream` the package exports.
 */
export class Stream implements Public {
    /** Which rules have fired in what was answered so far. */
    readonly report: Report = new Map();
    readonly #rules: Rules;
    readonly #longest: number;
    /** What has arrived and is not yet answered for, in front of room for more. */
    #buffer = new Uint8Array();
    #length = 0;
    /** How much of the front of what is held a marker already written stands for. */
    #covered = 0;
    /**
     * The marker of what is covered, where it is not written yet: its name hangs on what else starts
     * within it.
     */
    #open: LeftOpen | undefined;
    /** Whether what is held starts within a line that is too long. */
    #overlong = false;
    /** Whether the front of that line is forgotten, so that what is held may start within a word of it. */
    #cut = false;
    /**
     * How much of the front of what is held is known to be one line, so that a line in many pieces is
     * not read again for each of them.
     */
    #unbroken = 0;
    /**
     * Where the last line held begins: just past its break, or at nothing when what is held has
     * none. Kept as pieces come, so that a long last line is not looked through again for each piece
     * of it.
     */
    #broken = 0;
    /** What the line before what is held left to it. */
    #carried: Carried = {};
    /**
     * Where the last letting go was held back to, and from where, so that the lines of a body are read
     * back once for each line and not for each piece.
     */
    #holding: { readonly from: number; readonly to: number } | undefined;
    /**
     * The words of the lines of a body that are let go of while an end may still run back over
     * them, as too many bytes of them would be held: the marker is written in their place.
     */
    #standIn: Range[] = [];
    /** What the last line each reading after the first read left to the next, in turn. */
    #again: Carried[] = afresh();
    /**
     * What has been looked for in what is held, so that each piece is looked through once and not
     * again for each line let go of after it.
     */
    readonly #looked = new Looked();
    /**
     * The lines held that have ended and are too long to be read, and where the first line begins
     * that is not looked through for its length yet: each is looked through for it once, and not
     * again for each line let go of.
     */
    #long: { lines: Range[]; from: number } = { lines: [], from: 0 };

    /** @internal */
    constructor(rules: Rules, longest: number = LONGEST) {
        this.#rules = rules;
        this.#longest = longest;
    }

    /**
     * Takes the next piece, and answers the redacted text that no later piece can change.
     *
     * Bytes and not text, because a read ends where its buffer does, in the middle of a character as
     * readily as of a secret.
     */
    push(piece: Uint8Array): Uint8Array {
        this.#hold(piece);
        const out: Uint8Array[] = [];
        if (this.#rules.byLine) {
            this.#unbroken = lineEnd(this.#held, this.#unbroken);
            this.#cover(this.#unbroken < this.#length, out);
        }
        const settled = this.#rules.settled(this.#held, this.#unbroken, this.#broken);
        const until = settled > 0 ? this.#heldBack(settled) : 0;
        if (until > 0) {
            this.#release(until, out);
        }
        inOrder(this.report);
        return joined(out);
    }

    /** Answers the rest, redacted as it stands: no more text is coming. */
    finish(): Uint8Array {
        const out: Uint8Array[] = [];
        this.#release(this.#length, out);
        this.#overlong = false;
        this.#carried = {};
        this.#again = afresh();
        inOrder(this.report);
        return joined(out);
    }

    /** Where to let go instead of at `until`: before the lines of a body. */
    #heldBack(until: number): number {
        if (this.#holding?.from !== until) {
            // A line too long to read is not read for a key either.
            const carried = this.#overlong ? undefined : this.#carried;
            this.#standIn = [];
            this.#holding = {
                from: until,
                to: this.#rules.heldBack(this.#held, until, carried, this.#looked, this.#standIn),
            };
        }
        return this.#holding.to;
    }

    get #held(): Uint8Array {
        return this.#buffer.subarray(0, this.#length);
    }

    #hold(piece: Uint8Array): void {
        const last = lastLine(piece);
        if (last > 0) {
            this.#broken = this.#length + last;
        }
        const length = this.#length + piece.length;
        if (length > this.#buffer.length) {
            // Twice the room, so that a line in many pieces is not copied for each of them.
            const buffer = new Uint8Array(2 * length);
            buffer.set(this.#held);
            this.#buffer = buffer;
        }
        this.#buffer.set(piece, this.#length);
        this.#length = length;
    }

    /** Forgets the front of what is held. */
    #forget(length: number): void {
        this.#buffer.copyWithin(0, length, this.#length);
        this.#length -= length;
        this.#looked.forget(length);
        // What is left of a line that is cut is a line too long while it is longer than the
        // longest.
        this.#long = {
            lines: this.#long.lines
                .filter(([start, end]) => end - Math.max(start, length) > this.#longest)
                .map(([start, end]): Range => [Math.max(start - length, 0), end - length]),
            from: Math.max(this.#long.from - length, 0),
        };
        this.#unbroken = Math.max(this.#unbroken - length, 0);
        // Looked for again in what is left, which reads back no further than its last line.
        this.#broken = lastLine(this.#held);
        this.#holding = undefined;
    }

    /**
     * Stands a marker for the first line held, where it is too long, and forgets what it can of it
     * unless it has `ended`.
     *
     * Not all of it: the last bytes may begin a known value of several lines, or a private key, and the
     * rest of that is still to come.
     */
    #cover(ended: boolean, out: Uint8Array[]): void {
        const line = this.#unbroken;
        if (!this.#overlong) {
            if (line <= this.#longest) {
                return;
            }
            const marker: Uint8Array[] = [];
            if (this.#open !== undefined) {
                this.#rules.close(this.#open, marker, this.report);
                this.#open = undefined;
            } else if (this.#covered === 0) {
                this.#rules.mark(OVERLONG, marker, this.report);
            }
            // The readings after the first read it too: a value that goes on goes on past it.
            if (marker.length > 0) {
                out.push(this.#readAgain(joined(marker)));
            }
        }
        this.#overlong = true;
        this.#covered = Math.max(this.#covered, line);
        if (!ended) {
            this.#rules.passed(this.#held, this.#cut, this.#carried);
            const forgotten = Math.max(line - this.#rules.kept, 0);
            this.#cut ||= forgotten > 0;
            this.#forget(forgotten);
            this.#covered -= forgotten;
        }
    }

    /**
     * The lines that are held and too long to be read: the first where it is, each that has ended
     * and is longer than the longest, and the last where it is so far. Those that have ended are
     * looked through for it once.
     */
    #unread(): Range[] {
        if (!this.#rules.byLine) {
            return [];
        }
        let last: Range = [this.#length, this.#length];
        for (const [start, end] of lines(
            this.#held,
            Math.min(this.#long.from, this.#length),
            this.#length,
        )) {
            if (end < this.#length) {
                if (end - start > this.#longest) {
                    this.#long.lines.push([start, end]);
                }
                this.#long.from = end + 1;
            } else {
                last = [start, end];
            }
        }
        const unread = [...this.#long.lines];
        if (last[1] - last[0] > this.#longest) {
            unread.push(last);
        }
        // The first line may be one of the others.
        const first: Range = [0, lineEnd(this.#held, 0)];
        return this.#overlong && unread[0]?.[0] !== 0 ? [first, ...unread] : unread;
    }

    /**
     * Answers for what is held up to `most`, or up to the marker that is across it.
     *
     * Every line that is too long has a byte, as no line is too long before it has one more than
     * the longest, and what is kept of one is never nothing. A marker that starts where this ends is
     * written whole here and covered after, as one that starts before it would be.
     */
    #release(most: number, out: Uint8Array[]): void {
        const unread = this.#unread();
        this.#carried.covered = this.#covered;
        const overlong = unread
            .filter(([start]) => meets([[0, most]], start, start + 1))
            .map(([start, end]): Span => ({ start, end, order: OVERLONG }));
        const found = this.#rules.spans(
            this.#held,
            most,
            this.#carried,
            unread,
            this.#cut,
            this.#looked,
        );
        // With lines, one is let go of whole, and what is next is another. Without, a marker that is
        // already there is let go of whole, or the rest of it would be read as text.
        const until = this.#rules.byLine ? most : Rules.cut(found, most);
        this.#overlong = false;
        this.#cut = false;
        const words = this.#standIn;
        this.#standIn = [];
        const spans = [...found, ...overlong];
        // A word that stands in for itself is written as the marker once every reading has read it: a
        // later reading may find a key that begins in it once what is before it is removed, which
        // goes on into the lines after it, or take the word into a marker of its own. So the readings
        // read the text as it is, and of what they leave of the word, the marker is written.
        const part: Range = [this.#covered, until];
        const places =
            words.length > 0 ? this.#rules.places(this.#held, part, spans, this.#open) : undefined;
        const written: Uint8Array[] = [];
        const { covered, open } = this.#rules.write(
            this.#held,
            part,
            spans,
            this.#open,
            written,
            this.report,
        );
        this.#covered = covered;
        this.#open = open;
        const wall = open?.shown ?? new Uint8Array();
        const once = joined([...written, wall]);
        this.#forget(until);
        const read = this.#readBefore(once, wall, places);
        out.push(places === undefined ? read : this.#stoodIn(read, places, words));
    }

    /**
     * `read` with the marker in place of what is left in it of `words`, each a range of the text as
     * it was held, in order, which `places` says where each part of `read` came from in.
     */
    #stoodIn(read: Uint8Array, places: Places, words: readonly Range[]): Uint8Array {
        const out: Uint8Array[] = [];
        // How far `read` is written.
        let written = 0;
        for (const { now, given } of places.kept()) {
            let at = firstOf(words, ([, end]) => end > given[0]);
            for (let word = words[at]; word; word = words[++at]) {
                const [wordStart, wordEnd] = word;
                if (wordStart >= given[1]) {
                    break;
                }
                // Where the word and the run meet, in what is read.
                const start = Math.max(wordStart, given[0]) - given[0];
                const end = Math.min(wordEnd, given[1]) - given[0];
                out.push(read.subarray(written, now[0] + start));
                this.#rules.mark(OVERLONG, out, this.report);
                written = now[0] + end;
            }
        }
        out.push(read.subarray(written));
        return joined(out);
    }

    /**
     * What `written` comes to once it is read again, without the marker `wall` that it ends with,
     * which is open, or nothing where none is.
     *
     * Whichever way that marker is shown in the end, it is a wall: what is before it reads the same
     * whatever comes after it, so nothing has to wait for it, but it reads otherwise than what a
     * line ends with. So it is read with a marker behind it, and that marker is left off again. A
     * line that went whole took the marker with it, and leaves none.
     */
    #readBefore(written: Uint8Array, wall: Uint8Array, places?: Places): Uint8Array {
        const read = this.#readAgain(written, places);
        const end = read.length - wall.length;
        return same(read.subarray(end), wall) ? read.subarray(0, end) : read;
    }

    /**
     * What the first reading `written` comes to once it is read again as often as the whole text is.
     *
     * Each reading after the first goes on from what the last line it read left, as reading the whole
     * text does: a private key or a value that is open. A reading that is handed nothing new, as the
     * one before it changed nothing, and that goes on from what that one went on from, would read and
     * leave the same, and is not made.
     *
     * Nothing written is held for it. Where lines are read, what is let go of ends where a line of the
     * text does, and what a reading writes of it ends with a break or a marker, as a break that a
     * reading removes leaves a marker or joins one. So the next reading reads its lines whole, and a
     * marker is a wall that nothing after it changes how what is before it reads. Where known values
     * alone are looked for, nothing is read by its line.
     */
    #readAgain(written: Uint8Array, places?: Places): Uint8Array {
        // What the first reading wrote is new to the second.
        let isNew = true;
        let text = written;
        let before = '';
        let after: Carried = {};
        for (const [index, carried] of this.#again.entries()) {
            const from = JSON.stringify(carried);
            if (!isNew && from === before) {
                this.#again[index] = { ...after };
                continue;
            }
            before = from;
            const read = this.#rules.reading(text, index + 1, carried, this.report, places);
            isNew = read !== undefined;
            text = read ?? text;
            after = carried;
        }
        return text;
    }
}
