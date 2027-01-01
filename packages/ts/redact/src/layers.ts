// The package's own gate: a text read in each of the ways the crate's gate reads one, for a host that
// has no module, or a module of another version.
//
// Every reading is one more place to look, and none takes the place of another: a reading that is
// wrong of a text finds nothing in it, and the right one is made beside it. So a way more to read can
// only find more, and where two readings disagree the one that finds a secret is believed.

import { smallest, utf8, XML_ENTITIES } from '@nightworksio/lunarlight-shared';
import { fromLenientBase64, percentDecode } from '@nightworksio/lunarlight-encoding';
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
    /** Each secret's UTF-8, one character for each byte, as the texts it reads are held. */
    readonly #secrets: readonly string[];
    /** The length of the shortest, in bytes. */
    readonly #shortest: number;

    /** The secrets `values`, none of them blank. */
    constructor(values: readonly string[]) {
        this.#secrets = values.map((value) => binary(utf8(value)));
        this.#shortest = smallest(this.#secrets.map((secret) => secret.length));
    }

    finds(text: Uint8Array): boolean {
        return (
            this.#secrets.length > 0 &&
            this.#within(binary(text), MOST_LAYERS, new Read(text.length))
        );
    }

    /**
     * Whether `text`, or a reading of it `depth` deep, holds a secret. Each reading is made when the
     * ones before it found nothing, so no more than one a layer is held beside what was `read`.
     */
    #within(text: string, depth: number, read: Read): boolean {
        if (this.#holds(text) || unbroken(text).some((whole) => this.#holds(whole))) {
            return true;
        }
        if (depth === 0) {
            return false;
        }
        for (const reading of readings(text, this.#shortest)) {
            if (!read.holds(reading, depth - 1)) {
                if (this.#within(reading, depth - 1, read)) {
                    return true;
                }
                read.keep(reading, depth - 1);
            }
        }
        return false;
    }

    #holds(text: string): boolean {
        return this.#secrets.some((secret) => text.includes(secret));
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

/** An escape's bytes, and how many it took. */
type Escaped = readonly [said: string, length: number] | undefined;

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
 * Each escape, by the sign it starts with. A text without the sign has none of them and reads as it
 * is, so it is not read for it.
 */
const ESCAPES: readonly (readonly [sign: string, reads: (text: string) => string])[] = [
    ['\\', (text) => decodedBy(text, '\\', escape)],
    ['%', (text) => binary(percentDecode(Uint8Array.from(text, (one) => one.charCodeAt(0))))],
    ['&', (text) => decodedBy(text, '&', entity)],
    ['+', (text) => text.replaceAll('+', ' ')],
    ['=', (text) => decodedBy(text, '=', printable)],
];

/**
 * `text` read in each way a secret may be written in it, where that is another text, each made as it
 * is asked for. A secret is at least `shortest` long. Its tests read it alone, as no answer of a gate
 * tells a reading the text already was from one it never made.
 *
 * A reading that is the text itself is left out: the text was looked through, and is read deeper than
 * the reading would be. Nothing holds no secret.
 */
export function* readings(text: string, shortest: number): Generator<string, void> {
    for (const reading of everyReading(text, shortest)) {
        if (reading !== '' && reading !== text) {
            yield reading;
        }
    }
}

function* everyReading(text: string, shortest: number): Generator<string, void> {
    for (const [sign, reads] of ESCAPES) {
        if (text.includes(sign)) {
            yield reads(text);
        }
    }
    const whole = text.replace(/[\r\n]/g, '');
    const base64 = runs(
        whole.replaceAll('-', '+').replaceAll('_', '/'),
        /[^A-Za-z0-9+/]/,
        shortest,
    );
    for (const skip of [0, 1, 2, 3]) {
        yield fromBase64(base64, skip);
    }
    // Read line by line as well as across its lines: where several runs are read as one, each is read
    // from the same place of its own.
    for (const one of new Set([text, whole])) {
        const digits = runs(one, /[^0-9A-Fa-f]/, shortest);
        yield fromHex(digits, 0);
        yield fromHex(digits, 1);
    }
    yield* fromUtf16(text);
}

/**
 * `text` with its lines joined, as they are and without the blanks at the ends of each, for a secret
 * a mail, a terminal or a document folded over them. Nothing where it is of one line.
 *
 * They are looked through and read no deeper: an escape is read before the lines are joined as well
 * as after, and Base64, hexadecimal and quoted-printable join their own.
 */
export function unbroken(text: string): string[] {
    const lines = text.split(/[\r\n]/);
    return lines.length === 1
        ? []
        : [lines.join(''), lines.map((line) => trimmed(line, ' \t')).join('')];
}

/** `line` without the signs of `blanks` at either end. */
function trimmed(line: string, blanks: string): string {
    let [start, end] = [0, line.length];
    while (start < end && blanks.includes(line.charAt(start))) {
        start++;
    }
    while (end > start && blanks.includes(line.charAt(end - 1))) {
        end--;
    }
    return line.slice(start, end);
}

/** `text` with what `one` reads in place of each escape it starts with at a `sign`. */
function decodedBy(text: string, sign: string, one: (text: string, at: number) => Escaped): string {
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
    if (sign === undefined) {
        return undefined;
    }
    return [{ n: '\n', r: '\r', t: '\t' }[sign] ?? sign, 2];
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
    const digits = text.slice(at + 1, at + 3);
    const byte = digits.length === 2 ? hex(digits) : undefined;
    if (byte !== undefined) {
        return [String.fromCharCode(byte), 3];
    }
    const broken = /=[ \t]*(?:\r\n|[\r\n])/y;
    broken.lastIndex = at;
    const [found] = broken.exec(text) ?? [];
    return found === undefined ? undefined : ['', found.length];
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
