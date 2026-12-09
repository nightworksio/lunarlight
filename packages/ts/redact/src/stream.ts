import { joined } from '@nightworksio/lunarlight-bytes';

import type { Stream as Public } from './engine.ts';
import { type Report, inOrder } from './report.ts';
import {
    type Carried,
    type Span,
    OVERLONG,
    READINGS,
    Rules,
    lastLine,
    lineEnd,
    lines,
} from './rules.ts';
import type { Range } from './scan.ts';

/** The longest line that is read whole, in bytes, unless the caller says otherwise. */
export const LONGEST: number = 64 * 1024;

/**
 * A reading after the first, which reads what the reading before it wrote.
 *
 * The whole text is read again from end to end, so a private key that only a later reading finds
 * goes on into the lines after it, as far as they read as its lines. A stream does the same by
 * reading again a line of what was written only once the line has ended, and handing what it left
 * to the next one.
 */
interface Again {
    /** The line of what the reading before wrote that has not ended. */
    unended: Uint8Array;
    /** What the lines read so far left to the next. */
    carried: Carried;
}

/** Whether `again` holds something that what is still to come is read with. */
function holds(again: Again): boolean {
    return again.unended.length > 0 || again.carried.open !== undefined;
}

/** Where the last `marker` in `text` from `from` on starts, or -1 where none does. */
function lastAt(text: Uint8Array, marker: Uint8Array, from: number): number {
    for (let at = text.length - marker.length; at >= from; at--) {
        if (marker.every((byte, index) => text[at + index] === byte)) {
            return at;
        }
    }
    return -1;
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
    /** Whether what is held starts within a line that is too long. */
    #overlong = false;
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
    /** Each reading after the first, in turn. */
    readonly #again: Again[] = Array.from({ length: READINGS }, () => ({
        unended: new Uint8Array(),
        carried: { again: true },
    }));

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
            // Stryker disable next-line ConditionalExpression,EqualityOperator: whether the line has ended decides only whether what is held of it is forgotten, which bounds memory and changes no answer.
            this.#cover(this.#unbroken < this.#length, out);
        }
        const settled = this.#rules.settled(this.#held, this.#unbroken, this.#broken);
        // Stryker disable next-line ConditionalExpression,EqualityOperator: where nothing is settled nothing is held back; the check saves the work.
        const until = settled > 0 ? this.#heldBack(settled) : 0;
        // Stryker disable next-line ConditionalExpression,EqualityOperator: answering for nothing writes nothing; the check saves the work.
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
        out.push(this.#readAgain(new Uint8Array(), true));
        this.#overlong = false;
        this.#carried = {};
        inOrder(this.report);
        return joined(out);
    }

    /** Where to let go instead of at `until`: before the lines of a body. */
    #heldBack(until: number): number {
        if (this.#holding?.from !== until) {
            // A line too long to read is not read for a key either.
            const carried = this.#overlong ? undefined : this.#carried;
            this.#holding = { from: until, to: this.#rules.heldBack(this.#held, until, carried) };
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
        // Stryker disable next-line ConditionalExpression,EqualityOperator: a new buffer holds the same bytes; one is made only when the old one is full, to save the copy.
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
        // Stryker disable next-line MethodExpression: where the line is known to go on is a cache, and a line read again from its start ends where it did.
        this.#unbroken = Math.max(this.#unbroken - length, 0);
        this.#broken = Math.max(this.#broken - length, 0);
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
        // Stryker disable next-line ConditionalExpression: once a line is too long its marker is written, so this decides only whether more of it is forgotten, which is memory.
        if (!this.#overlong) {
            if (line <= this.#longest) {
                return;
            }
            if (this.#covered === 0) {
                this.#rules.mark(OVERLONG, out, this.report);
            }
        }
        this.#overlong = true;
        this.#covered = Math.max(this.#covered, line);
        // Stryker disable next-line ConditionalExpression,BlockStatement: what is forgotten of a line too long to be read is covered by its marker either way; forgetting it bounds memory.
        if (!ended) {
            this.#rules.passed(this.#held, this.#carried);
            const forgotten = Math.max(line - this.#rules.kept, 0);
            this.#forget(forgotten);
            this.#covered -= forgotten;
        }
    }

    /** The lines up to `until` that are too long to be read. */
    #unread(until: number): Range[] {
        return this.#rules.byLine
            ? Array.from(lines(this.#held, 0, until)).filter(
                  ([start, end]) => end - start > this.#longest || (this.#overlong && start === 0),
              )
            : [];
    }

    /**
     * Answers for what is held up to `most`, or up to the marker that is across it.
     *
     * Every line that is too long has a byte, as no line is too long before it has one more than
     * the longest, and what is kept of one is never nothing. A marker that starts where this ends is
     * written whole here and covered after, as one that starts before it would be.
     */
    #release(most: number, out: Uint8Array[]): void {
        const unread = this.#unread(most);
        const overlong = unread.map(([start, end]): Span => ({ start, end, order: OVERLONG }));
        const found = this.#rules.spans(this.#held, most, this.#carried, unread);
        // With lines, one is let go of whole, and what is next is another. Without, a marker that is
        // already there is let go of whole, or the rest of it would be read as text.
        const until = this.#rules.byLine ? most : Rules.cut(found, most);
        this.#overlong = false;
        const written: Uint8Array[] = [];
        this.#covered = this.#rules.write(
            this.#held,
            [this.#covered, until],
            [...found, ...overlong],
            written,
            this.report,
        );
        const once = joined(written);
        this.#forget(until);
        out.push(this.#readAgain(once, false));
    }

    /**
     * What the first reading `written` comes to once it is read again as often as the whole text is,
     * or as much of it as is known: all of it at the `end` of the text.
     *
     * Where no private key can go on past its line, nothing is carried from one line to the next when
     * a text is read again, and what is written is read again at once. Where one can, each reading
     * after the first reads only the lines of what it is handed that have ended, and holds the rest
     * until they do. A later reading that reads nothing new, while none after it holds anything,
     * leaves the rest as it is.
     *
     * What is held is the end of one unended line of what each reading wrote, after its last marker:
     * a marker is a wall that nothing after it changes how what is before it reads. Two lines of the
     * text are joined in what is written only where a marker stands for the break between them, so
     * what follows the last marker is of one line that was read whole. Each of the
     * {@link READINGS} holds no more than the longest line, then.
     */
    #readAgain(written: Uint8Array, end: boolean): Uint8Array {
        if (!this.#rules.followsKeys) {
            return this.#rules.redacted(written, 1, this.report) ?? written;
        }
        const deepest = this.#again.findLastIndex(holds);
        const marker = this.#rules.written;
        let text = written;
        for (const [index, again] of this.#again.entries()) {
            const given = joined([again.unended, text]);
            const broken = lastLine(given);
            const walled = lastAt(given, marker, broken);
            const ended = end ? given.length : walled < 0 ? broken : walled + marker.length;
            again.unended = given.slice(ended);
            const read = this.#rules.reading(
                given.subarray(0, ended),
                index + 1,
                again.carried,
                this.report,
            );
            if (end) {
                again.carried = { again: true };
            }
            text = read ?? given.subarray(0, ended);
            if (!read && index >= deepest) {
                break;
            }
        }
        return text;
    }
}
