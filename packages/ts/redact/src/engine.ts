// What a redactor does, whichever engine does it: the package's own, or the wasm module.

import type { Keys } from './keys.ts';
import type { Report } from './report.ts';
import type { KnownValue, SecretValue } from './known.ts';
import type { Shape } from './shape.ts';

/**
 * What a {@link Redactor} is made of. What is left out is what ships: forgetting to ask for a rule must
 * not be how a token is logged.
 */
export interface Options {
    /**
     * What is written in place of what is removed, `[REDACTED]` unless it is given. One spelling,
     * because a reader searches a log for it to check that the log was scrubbed. A known value
     * written by its name, with {@link namedKnown}, is `[REDACTED:NAME]` whatever this is: the form a
     * secret is shown in and a reference is read in.
     *
     * It is refused, as `marker`, where it is not one line, is blank, is shorter than 3 bytes, or
     * ends the way it or another marker the redactor writes begins, as `ab[` does before
     * `[REDACTED:NAME]`: what is before such a one would be read as a marker of its own.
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
     *
     * Each is a `Secret`, as the other languages take one, its name what a report calls it, or its
     * value and name written out, with the text that replaces it where the marker is not to. Anything else is refused as `known`: a value that is no text would
     * be looked for as nothing, and found between every two letters.
     */
    readonly known?: readonly KnownValue[] | undefined;
    /**
     * The fewest characters of a known value that is looked for, a whole number above 0: one letter
     * stands for every such letter of a text. One character, unless it is given.
     *
     * A shorter value is **shown**, so a caller is told of each: {@link Redactor.leftOut} names them.
     * It bounds every known value, those a {@link Learned} adds too. A `Learned` leaves its own out by
     * the length it was made with, silently and before these rules see them, so the longer of the two
     * lengths holds for what is learned.
     */
    readonly shortestKnown?: number | undefined;
    /**
     * The keys under which a secret's name is left, written as {@link keys} is, and with them a
     * marker `[REDACTED:NAME]` that names a secret. None, unless it is given; with no keys, markers
     * alone.
     *
     * A text that tells a person how to set a secret up names it, as `secret = "NAME"`, and one that
     * shows a request the secrets of which are withheld writes `Authorization: Bearer
     * [REDACTED:NAME]`. A name is told from a value by its form alone, which no random value takes:
     * words of capitals, each with digits after it or none, or of digits, joined by `_` and
     * beginning with a capital, a word at most 15 long and the name at most 64 (`SERVER_TOKEN`,
     * `S3_KEY`). What else is under one of the keys goes as it would, and so does a marker with
     * anything but such a name in it, or glued to what is around it. A scheme before a marker,
     * `Bearer` and the others that take one word, is left with it.
     *
     * Name only the keys whose value is a name in what is redacted: under one, a password written in
     * capitals would be left as a name is. A known value is removed wherever it is, also as a name,
     * and every shape is still looked for.
     */
    readonly references?: Keys | undefined;
    /**
     * Values the caller shows a person on purpose, a token made for them or a link signed for them,
     * each left where it stands alone, which a key, a shape or a known value would take. None,
     * unless it is given.
     *
     * Each is matched as it is written, never by a pattern, and left only where it stands alone: with
     * no letter, digit or sign that goes on a value (`%+-./:@_~`, and `=` after it) on either side.
     * Where it is glued to more, it is part of another value and goes as that goes. What a rule takes
     * within it is left, with the scheme of a header before it (`Bearer`). What a rule takes that
     * reaches past it goes whole. A blank value is left out, and so is one of several lines. With a
     * value handed, a stream holds back the line that has not ended, as it does with keys or shapes.
     *
     * Each is a `Secret`, as the other languages take one, or its value as a text. Anything else is
     * refused as `known`.
     */
    readonly handed?: readonly SecretValue[] | undefined;
    /**
     * The key each marker is drawn from its value with, written `[REDACTED:~1f0c9ae2]`, so a reader
     * of a log sees that two places held one secret. None, unless it is given, and every marker is
     * then the same.
     *
     * The marker is an HMAC under the key, cut to 32 bits, of the value as it is written, but for a
     * scheme before it (`Bearer`). Without the key it says nothing more, and no guess at a PIN or a
     * password can be tried against it, as one can against a plain hash. Whoever holds the key can
     * try them, and so can whoever has texts of their own redacted with it and reads what comes out.
     *
     * The key's bytes are its UTF-8, 32 or more, and random: for one process
     * `Array.from({ length: 2 }, () => crypto.randomUUID()).join('')`, or a secret the processes
     * share. Keep it apart from the logs. A shorter one is refused, as `marker_key`.
     *
     * What says nothing of sameness is written as the marker: a private key that goes on past its
     * line, a line too long to be read, and in a value whatever under a key is no text. A known
     * value written by its name, with {@link namedKnown}, is written so. A drawn marker already in a
     * text is left as it is, whichever key drew it.
     *
     * It is a `Secret`, as the other languages take one, or its value as a text. Anything else is
     * refused as `marker_key`.
     */
    readonly markerKey?: SecretValue | undefined;
}

/**
 * A secret found in a text: the rule that found it and where it starts, and nothing of the secret,
 * neither a part of it nor how long it is. It may be printed and logged.
 */
export interface Sighting {
    /** The rule, as a {@link Report} names it: `known:SMTP_PASSWORD`, or `shape:jwt`. */
    readonly rule: string;
    /** The byte of the text's UTF-8 it starts at. */
    readonly offset: number;
    /** The line that is on, from 1, as an editor counts lines. */
    readonly line: number;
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
    /** Every secret the rules find in `given`, in the order they stand. */
    scan(given: string): Sighting[];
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
 * One thing is answered otherwise, and it takes a known value that spans lines. What still has
 * something in it after it was read eight times goes with the whole of its line, and the marker of
 * such a value makes one line of the two it lies between. A stream may have shown what is before the
 * marker by the time it reads what is after it, so it takes out the side that still has something in
 * it, and leaves the other: how much goes beside such a marker hangs on where the input was cut, and
 * never whether what the rules match does.
 *
 * **What it holds back.**
 *
 * - With known values alone, and neither keys nor shapes: as many bytes as the longest of them
 *   escaped, six for each of its own, the longest escape and the marker have together. It lets go
 *   between two escapes, so that what is after reads alone as it does in the whole.
 * - With keys or shapes as well: the line that has not ended. Where a known value itself spans lines,
 *   the lines within its length of the end are held back too.
 * - A private key is the one thing that goes on past its line, and nothing of it is held. Its marker is
 *   written when the line it begins on ends, and each line after that is forgotten while it reads as a
 *   line of the key. So a key whose end never comes takes its own lines and not the rest of the log.
 * - Lines that each end as a line of a key's body does, as many as an end with no beginning above it
 *   runs back over: 128. One that does not ends them, and so does one whose word has more before it:
 *   the end of a word begins a body once what is before it is removed, and nothing above it is of
 *   that body then. No more than 64 KiB of them are held: of a line of a body above that, the word
 *   is let go of as the marker, since an end may still run back over it. The marker stands for what
 *   the readings leave of it, as a later one may find a key that begins in it.
 * - The lines an end that is itself held may run back over, 128 more at most. Where still more wait,
 *   each for the end on the next line, the first are answered as they stand, but for what the ends
 *   that are held take of them in the first reading.
 * - A marker that names a known value, while another value may still start within what it stands for:
 *   one of another name makes it the plain marker. Nothing it stands for is held, however long values
 *   go on overlapping, nor is anything before it, however many of them make one line.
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
