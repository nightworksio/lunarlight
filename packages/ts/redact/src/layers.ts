// The package's own gate: a text read in each of the ways the crate's gate reads one, for a host that
// has no module, or a module of another version.
//
// Every reading is one more place to look, and none takes the place of another: a reading that is
// wrong of a text finds nothing in it, and the right one is made beside it. So a way more to read can
// only find more, and where two readings disagree the one that finds a secret is believed.

import { smallest, utf8, XML_ENTITIES } from '@nightworksio/lunarlight-shared';
import { fromLenientBase64 } from '@nightworksio/lunarlight-encoding';
import { inspectedAs } from '@nightworksio/lunarlight-secret';

/**
 * How often a text is decoded again, and read once more: a secret that is escaped in JSON that is
 * Base64 in JSON is three deep.
 */
export const MOST_LAYERS = 3;

/** What a gate answers of a text. */
export interface Finds {
    /** Whether `text` holds a secret, however it is written in it. */
    finds(text: Uint8Array): boolean;
}

/** The secrets, looked for as a text holds them and in each reading of it. */
export class Layers implements Finds {
    readonly #secrets: readonly Folded[];
    /** The length of the shortest, in bytes. */
    readonly #shortest: number;

    /** The secrets `values`, none of them blank. */
    constructor(values: readonly string[]) {
        const secrets = values.map((value) => binary(utf8(value)));
        this.#secrets = secrets.map((secret) => new Folded(secret));
        this.#shortest = smallest(secrets.map((secret) => secret.length));
    }

    finds(text: Uint8Array): boolean {
        return (
            this.#secrets.length > 0 &&
            PASSES.some((pass) =>
                this.#within(binary(text), MOST_LAYERS, pass, new Read(text.length)),
            )
        );
    }

    /**
     * Whether `text`, or a reading of it `depth` deep, holds a secret, each read as `pass` does. Each
     * reading is made when the ones before it found nothing, so no more than one a layer is held
     * beside what was `read`.
     */
    #within(text: string, depth: number, pass: Pass, read: Read): boolean {
        // Before its escapes are joined: a break is free in what stands between two signs, and what is
        // decoded may look like an escape that is broken.
        if (this.#holds(text)) {
            return true;
        }
        if (depth === 0) {
            return false;
        }
        const joined = mended(text, pass.joins);
        for (const reading of readings(joined, this.#shortest, pass)) {
            if (!read.holds(reading, depth - 1)) {
                if (this.#within(reading, depth - 1, pass, read)) {
                    return true;
                }
                read.keep(reading, depth - 1);
            }
        }
        return false;
    }

    #holds(text: string): boolean {
        const folded = new Folded(text);
        return this.#secrets.some((secret) => folded.holds(secret));
    }

    /** How many secrets it holds, and none of them: its JSON, and what Node's inspector prints. */
    toJSON(): { readonly secrets: number } {
        return { secrets: this.#secrets.length };
    }
}

inspectedAs(Layers, 'Layers', (one) => one.toJSON());

/** `bytes` as a text of one character for each byte, which the searches of a text read fast. */
function binary(bytes: Uint8Array): string {
    return Array.from(bytes, (byte) => String.fromCodePoint(byte)).join('');
}

/**
 * A text by its signs alone, without its blanks and breaks: what a document folds is the same in them,
 * wherever a line of it is broken and however far the next is indented.
 */
export class Folded {
    readonly #whole: string;
    readonly #signs: string;

    constructor(whole: string) {
        this.#whole = whole;
        this.#signs = whole.replaceAll(/[ \t\r\n]/g, '');
    }

    /** Whether the text holds `secret`, as it is or folded. */
    holds(secret: Folded): boolean {
        let at = this.#signs.indexOf(secret.#signs);
        if (at < 0) {
            return false;
        }
        const [gaps, own] = [this.#gaps(), secret.#gaps()];
        while (at >= 0 && !stands(own, gaps.slice(at, at + own.length))) {
            at = this.#signs.indexOf(secret.#signs, at + 1);
        }
        return at >= 0;
    }

    /** What is before each of the signs, and after the last. */
    #gaps(): string[] {
        return this.#whole.split(/[^ \t\r\n]/);
    }
}

/**
 * Whether the signs of a secret are the secret where they have `gaps` between them, and it has its
 * `own`: a gap with a break in it may be a fold, at a blank of the secret or within a word, and any
 * other is as the secret has it.
 */
function stands(own: readonly string[], gaps: readonly string[]): boolean {
    return gaps.every((gap, place) => {
        const as = String(own[place]);
        return (
            /[\r\n]/.test(gap) ||
            (place === 0 && gap.endsWith(as)) ||
            (place === own.length - 1 && gap.startsWith(as)) ||
            gap === as
        );
    });
}

/** The blanks within a line. */
const BLANKS = ' \t';

/** What may be of a fold: a blank or a break. */
const GAP = `${BLANKS}\r\n`;

/** An escape's bytes, and how many it took. */
type Escaped = readonly [said: string, length: number] | undefined;

/** What reads the escape `text` has at `at`. */
type Reads = (text: string, at: number) => Escaped;

/** What reads each escape, by the sign it starts with. */
type Escapes = readonly (readonly [sign: string, reads: Reads])[];

/**
 * The readings no secret was found in, each with how many layers below it were read, so that what
 * two orders of the same escapes come to is read once.
 *
 * What is found in a text is settled by the text and by how deep it is read, and reading deeper finds
 * no less. So a reading that held nothing holds nothing again as deep or less deep, and one that is
 * to be read deeper is read again.
 */
export class Read {
    /** How many times the text's own length is kept at the most. */
    static readonly MOST = 16;

    readonly #foundNothing = new Map<string, number>();
    /**
     * How many bytes more are kept. A reading past it is not kept, and is read again where it comes
     * again, which costs time and loses nothing.
     */
    #room: number;

    constructor(length: number) {
        this.#room = length * Read.MOST;
    }

    /** Whether `reading` was read `depth` deep or deeper. */
    holds(reading: string, depth: number): boolean {
        return (this.#foundNothing.get(reading) ?? -1) >= depth;
    }

    /** Keeps `reading`, read `depth` deep, which it does not hold as deep. */
    keep(reading: string, depth: number): void {
        const room = this.#foundNothing.has(reading) ? this.#room : this.#room - reading.length;
        if (room >= 0) {
            this.#room = room;
            this.#foundNothing.set(reading, depth);
        }
    }
}

/**
 * Each escape but those of quoted-printable, by the sign it starts with. A text without the sign has
 * none of them and reads as it is, so it is not read for it.
 */
const ESCAPES: Escapes = [
    ['\\', escape],
    ['%', written],
    ['&', entity],
    ['+', () => [' ', 1]],
];

/** A text with its lines joined or not, as each encoding of bytes is read in it. */
interface Lines {
    readonly base64: string;
    /**
     * Read line by line as well as across the lines, where several runs are read as one: each is read
     * from the same place of its own.
     */
    readonly hexadecimal: readonly string[];
    /** A break is a character of UTF-16 as well, so one that may be a fold is read both ways. */
    readonly utf16: readonly string[];
}

/**
 * How a text and each reading of it are read, by what a break in it is.
 *
 * Each encoding has an entry of its own in each pass, so the cost of a pass is the number of them, and
 * an encoding that reads the signs beside a break another way is another entry or another pass.
 */
interface Pass {
    /** What is joined in a text before it is read. */
    readonly joins: Escapes;
    readonly escapes: Escapes;
    readonly lines: (text: string) => Lines;
}

/**
 * A break is what is written: an escape is of one piece, and a run of Base64 or hexadecimal goes on
 * over a break and ends at a blank.
 */
const STRICT: Pass = {
    joins: [],
    escapes: [...ESCAPES, ['=', printable]],
    lines: (text) => {
        const joined = text.replaceAll(/[\r\n]/g, '');
        return { base64: joined, hexadecimal: [text, joined], utf16: [text] };
    },
};

/**
 * A break, with the blanks beside it, is a fold: it may stand within an escape, which is joined, and
 * within what an encoding of bytes writes, whose lines are joined without those blanks.
 *
 * A `=` right before a break is left, and read both ways: quoted-printable ends a line with one, and a
 * fold may stand between it and its digits.
 */
const MENDED: Pass = {
    joins: [
        ['\\', (text, at) => overBreaks(text, at, escape)],
        ['%', (text, at) => overBreaks(text, at, written)],
        ['&', (text, at) => overBreaks(text, at, entity)],
        [
            '=',
            (text, at) =>
                pastBlanks(text, at + 1, GAP) > at + 1 ? undefined : overBreaks(text, at, written),
        ],
    ],
    escapes: [...ESCAPES, ['=', broken], ['=', folded]],
    lines: (text) => {
        const joined = unfolded(text);
        return { base64: joined, hexadecimal: [joined], utf16: [text, joined] };
    },
};

/**
 * A sign before a break may begin an escape a fold broke, and may be none, as in `100%` at the end of
 * a line. So a text is read twice, and in the same way in every layer: to choose in each would cost
 * twice as much for each.
 */
const PASSES: readonly Pass[] = [STRICT, MENDED];

/**
 * `text` read in each way a secret may be written in it, where that is another text, each made as it
 * is asked for. A secret is at least `shortest` long. Its tests read it alone, as no answer of a gate
 * tells a reading the text already was from one it never made.
 *
 * A reading that is what it was read from is left out: that was looked through, and is read deeper
 * than the reading would be. Nothing holds no secret.
 */
export function* readings(
    text: string,
    shortest: number,
    pass: Pass = STRICT,
): Generator<string, void> {
    for (const reading of everyReading(text, shortest, pass)) {
        if (reading !== '' && reading !== text) {
            yield reading;
        }
    }
}

function* everyReading(text: string, shortest: number, pass: Pass): Generator<string, void> {
    for (const [sign, reads] of pass.escapes) {
        if (text.includes(sign)) {
            yield decoded(text, sign, reads);
        }
    }
    const lines = pass.lines(text);
    const signs = lines.base64.replaceAll('-', '+').replaceAll('_', '/');
    const base64 = runs(signs, /[^A-Za-z0-9+/]/, shortest);
    for (const skip of [0, 1, 2, 3]) {
        yield fromBase64(base64, skip);
    }
    for (const one of new Set(lines.hexadecimal)) {
        const digits = runs(one, /[^0-9A-Fa-f]/, shortest);
        yield fromHex(digits, 0);
        yield fromHex(digits, 1);
    }
    for (const one of new Set(lines.utf16)) {
        yield* fromUtf16(one);
    }
}

/** `text` with its lines joined, without the blanks beside each break. */
function unfolded(text: string): string {
    const lines = text.split(/[\r\n]/);
    return lines.map((line) => line.slice(pastBlanks(line, 0), beforeBlanks(line))).join('');
}

/** `text` with what each of `joins` makes of an escape a break, and the blanks beside it, stood in. */
function mended(text: string, joins: Escapes): string {
    return /[\r\n]/.test(text)
        ? joins.reduce((joined, [sign, one]) => decoded(joined, sign, one), text)
        : text;
}

/** Where the signs of `blanks` that `text` has at `at` end. */
function pastBlanks(text: string, at: number, blanks = BLANKS): number {
    let end = at;
    while (end < text.length && blanks.includes(text.charAt(end))) {
        end++;
    }
    return end;
}

/** Where the blanks `line` ends with begin. */
function beforeBlanks(line: string): number {
    let end = line.length;
    while (end > 0 && ' \t'.includes(line.charAt(end - 1))) {
        end--;
    }
    return end;
}

/** `text` with what `one` reads in place of each escape it starts with at a `sign`. */
function decoded(text: string, sign: string, one: Reads): string {
    const parts: string[] = [];
    let from = 0;
    let at = text.indexOf(sign);
    while (at >= 0) {
        const read = one(text, at);
        if (read === undefined) {
            at = text.indexOf(sign, at + 1);
        } else {
            parts.push(text.slice(from, at), read[0]);
            from = at + read[1];
            at = text.indexOf(sign, from);
        }
    }
    parts.push(text.slice(from));
    return parts.join('');
}

/** How many signs the longest escape is of: `&#xFFFFF;`. */
const MOST_SIGNS = 9;

/**
 * The escape `one` reads in `text` at `at` as it is written in one piece, when a break and the blanks
 * beside it may stand between any two of its signs.
 */
function overBreaks(text: string, at: number, one: Reads): Escaped {
    let signs = '';
    const ends = [at];
    let end = at;
    while (signs.length < MOST_SIGNS && end < text.length) {
        const past = pastBlanks(text, end, GAP);
        const from = /[\r\n]/.test(text.slice(end, past)) ? past : end;
        signs += text.charAt(from);
        end = from + 1;
        ends.push(end);
    }
    const length = one(signs, 0)?.[1];
    return length === undefined ? undefined : [signs.slice(0, length), Number(ends[length]) - at];
}

/** The number the hexadecimal `digits` write, or nothing where one is none. */
function hex(digits: string): number | undefined {
    return /^[0-9A-Fa-f]*$/.test(digits) ? Number.parseInt(`0${digits}`, 16) : undefined;
}

/**
 * The UTF-8 of the character `code` is, or nothing where it is a surrogate, which is none. No code
 * is past Unicode's last: an escape writes four hexadecimal digits, and an entity's name is no
 * longer than seven, `#xFFFFF` or `#999999`.
 */
function character(code: number): string | undefined {
    const surrogate = code >= 0xd800 && code <= 0xdfff;
    return surrogate ? undefined : binary(utf8(String.fromCodePoint(code)));
}

/** `\/` and `/`, as JSON writes a character. */
function escape(text: string, at: number): Escaped {
    if (text.length - at >= 6 && text[at + 1] === 'u') {
        const code = hex(text.slice(at + 2, at + 6));
        const said = code === undefined ? undefined : character(code);
        return said === undefined ? undefined : [said, 6];
    }
    const sign = text[at + 1];
    return sign === undefined ? undefined : [{ n: '\n', r: '\r', t: '\t' }[sign] ?? sign, 2];
}

/** `%2F` and `=2F`: the two digits after a sign, which write a byte. */
function written(text: string, at: number): Escaped {
    const digits = text.slice(at + 1, at + 3);
    const byte = digits.length === 2 ? hex(digits) : undefined;
    return byte === undefined ? undefined : [String.fromCharCode(byte), 3];
}

/** `&amp;` and `&#x2F;`, as XML and HTML write a character. */
function entity(text: string, at: number): Escaped {
    const LONGEST = 8;
    // Where there is no `;`, the name is empty, and names nothing.
    const end = text.slice(at + 1, at + 1 + LONGEST).indexOf(';');
    const name = text.slice(at + 1, at + 1 + end);
    const said = XML_ENTITIES.get(name) ?? numbered(name);
    return said === undefined ? undefined : [said, end + 2];
}

/** The character `&#…;` names, as the bytes of its UTF-8. */
function numbered(name: string): string | undefined {
    if (/^#[xX][0-9A-Fa-f]*$/.test(name)) {
        return character(Number.parseInt(`0${name.slice(2)}`, 16));
    }
    return /^#\+?\d+$/.test(name) ? character(Number(name.slice(1))) : undefined;
}

/**
 * `=2F`, and a `=` that ends a line, as quoted-printable writes a byte and breaks a line that is too
 * long: nothing of the break is of the text. A mail may have put blanks before the break on its way
 * (RFC 2045, section 6.7).
 */
function printable(text: string, at: number): Escaped {
    const byte = written(text, at);
    if (byte !== undefined) {
        return byte;
    }
    const end = /=[ \t]*(?:\r\n|[\r\n])/y;
    end.lastIndex = at;
    const [found] = end.exec(text) ?? [];
    return found === undefined ? undefined : ['', found.length];
}

/**
 * As `printable`, with the break left where a line ends in a `=`: what stands between two signs may
 * hold any blanks beside a break, so the next line may be indented.
 */
function broken(text: string, at: number): Escaped {
    const read = printable(text, at);
    return read?.[0] === '' ? ['\n', read[1]] : read;
}

/** As `broken`, where the break a `=` stands before is one within an escape if digits are after it. */
function folded(text: string, at: number): Escaped {
    const [signs = '', length = 0] = overBreaks(text, at, written) ?? [];
    const read = written(signs, 0);
    return read === undefined ? broken(text, at) : [read[0], length];
}

/**
 * The runs in `text` between what is `other`, each of `shortest` signs or more: a shorter one says no
 * secret whole.
 */
function runs(text: string, other: RegExp, shortest: number): string[] {
    return text.split(other).filter((run) => run.length >= shortest);
}

/**
 * What the `runs` of Base64 say, read from the character `skip` of each: a run may start before the
 * secret's own does, as after a `/`, and one of four places is where that begins a byte. What each
 * says is read as one text, as the lines of a mail are.
 */
function fromBase64(runs: readonly string[], skip: number): string {
    return (
        runs
            .map((run) => run.slice(skip))
            // One character is not enough for a byte.
            .map((run) => run.slice(0, run.length - Number(run.length % 4 === 1)))
            // Read with or without its padding, and with bits set past the last byte: nobody knows who
            // wrote it. A run of Base64's characters that ends at a byte is never refused.
            .map((run) => binary(fromLenientBase64(run) as Uint8Array))
            .join('')
    );
}

/** What the `runs` of hexadecimal digits say, read from the digit `skip` of each. */
function fromHex(runs: readonly string[], skip: number): string {
    const pairs = runs.flatMap((run) =>
        Array.from(run.slice(skip).matchAll(/../g), ([pair]) => pair),
    );
    return pairs.map((pair) => String.fromCodePoint(Number.parseInt(pair, 16))).join('');
}

/**
 * How many characters of Latin in a row say that a text is of UTF-16: each has a zero for one of its
 * two bytes. Fewer are found in any bytes that say nothing, each of which would be read four times
 * more.
 */
const LATIN = 3;

/**
 * `text` read as UTF-16, in each order and from each of its first two bytes that its zeros allow. What
 * is no character reads as U+FFFD, so what stands before or after the UTF-16 takes nothing from it.
 */
function* fromUtf16(text: string): Generator<string, void> {
    for (const start of [0, 1]) {
        // The zero is the second byte of a character in the one order, and the first in the other.
        if (hasZeros(text, start)) {
            yield units(text, 1 - start, (first, second) => first + second * 0x1_00);
            yield units(text, start, (first, second) => first * 0x1_00 + second);
        }
    }
}

/** Whether every other byte of `text` from `start` on is zero {@link LATIN} times in a row. */
function hasZeros(text: string, start: number): boolean {
    let row = 0;
    for (let at = start; at < text.length && row < LATIN; at += 2) {
        row = text.charCodeAt(at) === 0 ? row + 1 : 0;
    }
    return row === LATIN;
}

/** What the units `text` holds from `start` on say, each of two bytes that `unit` puts together. */
function units(
    text: string,
    start: number,
    unit: (first: number, second: number) => number,
): string {
    const read: string[] = [];
    for (let at = start; at + 1 < text.length; at += 2) {
        read.push(String.fromCharCode(unit(text.charCodeAt(at), text.charCodeAt(at + 1))));
    }
    return binary(utf8(read.join('')));
}
