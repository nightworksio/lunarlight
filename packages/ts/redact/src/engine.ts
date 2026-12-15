// What a redactor does, whichever engine does it: the package's own, or the wasm module.

import type { Keys } from './keys.ts';
import type { Report } from './report.ts';
import type { Known } from './rules.ts';
import type { Shape } from './shape.ts';

/**
 * What a {@link Redactor} is made of. What is left out is what ships: forgetting to ask for a rule must
 * not be how a token is logged.
 */
export interface Options {
    /**
     * What is written in place of what is removed, `[REDACTED]` unless it is given. One spelling,
     * because a reader searches a log for it to check that the log was scrubbed.
     */
    readonly marker?: string | undefined;
    /**
     * Whether each known value that has a name is written as `[REDACTED:NAME]`, the name it was
     * learned under, so a log says which secret was withheld without showing it. No, unless it is
     * given.
     *
     * A name is shown where it is one to 64 ASCII letters, digits, `-`, `.` and `_`. A value of any
     * other name, or of none, is written as the marker, and so is a marker that stands for known
     * values of different names: a name that could hold anything could hold a secret, or the end of
     * a marker. What a key or a shape takes is written as the marker, unless it is a named value as
     * well. A named marker is spelled as a secret is shown, whatever the marker, and one already in
     * a text is left as it is, as the marker is.
     */
    readonly namedKnown?: boolean | undefined;
    /**
     * The keys whose value is removed, and no others. The sets `credentials` and `private_content`,
     * unless it is given.
     */
    readonly keys?: Keys | undefined;
    /** The shapes that are removed, and no others. {@link shapes}, unless it is given. */
    readonly shapes?: readonly Shape[] | undefined;
    /**
     * The exact values that are removed, wherever they are written.
     *
     * Hand over credentials and nothing beside them. An account's provider or its address is not a
     * secret, and looking for it takes an ordinary word out of every line. A blank value is left out.
     */
    readonly known?: readonly Known[] | undefined;
}

/**
 * The most lists and objects a value is read through. A list or an object with this many around it
 * becomes the marker whole, counted as `overlong`: nobody can say what is in it, and whoever writes
 * a value that deep chose its depth.
 *
 * It is deeper than a document a program writes for another to read, and the same in every language
 * this engine is written in, so a value that is too deep loses the same part everywhere.
 */
export const MOST_DEPTH = 256;

/**
 * The most values of one value that are read: the value itself, every item of a list that is read
 * and what is under every field of an object that is read. A value that holds more is refused as
 * {@link TooMany}.
 *
 * What a key removes is not read and does not count, and neither does what is in a list or an object
 * {@link MOST_DEPTH} deep. The bound is on the reading and not on the memory, because JavaScript holds
 * one list or object in as many places as it likes, and it is read in each of them: a value of a few
 * hundred objects, each holding the next one twice, is more reading than any machine finishes. The
 * number is the same in every language this engine is written in, so a value that is refused in one
 * is refused in all.
 */
export const MOST_VALUES = 1_000_000;

/**
 * What a redactor does, which the package's own engine and the module's each do the same way. Both
 * read JSON and nothing else: what a value of JavaScript means beyond JSON is settled once, before
 * either is asked, so the two cannot come to settle it differently.
 */
export interface Engine {
    /** What it writes in place of what it removes. */
    readonly marker: string;
    text(given: string, report: Report): string;
    /** What each marker that {@link text} writes stands for, in their order. */
    taken(given: string): string[];
    /**
     * `value`, which is JSON, redacted.
     *
     * @throws {@link TooMany} where it holds more than {@link MOST_VALUES} values that are read.
     */
    value(value: unknown, report: Report): unknown;
    /**
     * Whether a list or an object under the name is removed whole, by a key's rule, which is what a
     * value is read for before an engine is asked: what is removed is not read.
     */
    keyed(name: string): boolean;
    /** A stream that reads lines of up to `longestLine` bytes whole, a whole number where given. */
    stream(longestLine: number | undefined): Stream;
}

/**
 * Redacts text that arrives in pieces.
 *
 * A redactor matches text, so a secret cut in two by a read's buffer matches in neither half and both
 * halves are shown. A stream holds back what a later piece could still change.
 *
 * **What it promises.** However the input is cut into pieces, what {@link push} and {@link finish}
 * answer, put together, is what {@link Redactor.text} answers for the whole of it, byte for byte, as
 * long as no line is longer than the longest it reads whole. A line that is longer comes out as one
 * marker, however it was cut, and so do the lines of a private key that begins in it.
 *
 * **What it holds back.**
 *
 * - With known values alone, and neither keys nor shapes: as many bytes as the longest of them and the
 *   marker have together.
 * - With keys or shapes as well: the line that has not ended. Where a known value itself spans lines,
 *   the lines within its length of the end are held back too.
 * - A private key is the one thing that goes on past its line, and nothing of it is held. Its marker is
 *   written when the line it begins on ends, and each line after that is forgotten while it reads as a
 *   line of the key. So a key whose end never comes takes its own lines and not the rest of the log.
 * - Lines that read as a key's body with no beginning above them, as many as an end that has none runs
 *   back over: 128. One that is not ends them.
 * - What the redaction writes is read again, as often as a whole text is, since removing one thing can
 *   uncover another. Each of those readings keeps what its last line left to the next, so a private
 *   key that only a later reading finds goes on into the lines after it, as in a whole text, and no
 *   line after it is shown before that reading has read it. No text is held for it.
 *
 * So a stream shows a line when the line is over, or the lines of a body when they are, and what is
 * held is never more than those, the longest line, the piece being read and the length of a known
 * value.
 *
 * **Why an overlong line is removed.** It can be neither read whole nor held for ever. Letting it go
 * unread ships whatever is in it, and removing it loses the detail. Losing the detail is the survivable
 * one.
 */
export interface Stream {
    /** Which rules have fired in what was answered so far. */
    readonly report: Report;
    /**
     * Takes the next piece, and answers the redacted text that no later piece can change.
     *
     * Bytes and not text, because a read ends where its buffer does, in the middle of a character as
     * readily as of a secret.
     */
    push(piece: Uint8Array): Uint8Array;
    /** Answers the rest, redacted as it stands: no more text is coming. */
    finish(): Uint8Array;
}
