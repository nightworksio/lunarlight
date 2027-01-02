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
    readonly #secrets: readonly Sought[];
    /** Each pass, and how many signs the shortest secret takes at the least in what it reads. */
    readonly #passes: readonly (readonly [pass: Pass, shortest: number])[];

    /** The secrets `values`, none of them blank. */
    constructor(values: readonly string[]) {
        this.#secrets = values.map(sought);
        this.#passes = PASSES.map((pass) => [pass, smallest(values.map(pass.least))]);
    }

    finds(text: Uint8Array): boolean {
        return (
            this.#secrets.length > 0 &&
            this.#passes.some(([pass, shortest]) => {
                const read = new Read(text.length);
                const plain = this.#secrets.some((secret) => secret.short);
                return this.#within(binary(text), shortest, MOST_LAYERS, pass, read, plain);
            })
        );
    }

    /**
     * Whether `text`, or a reading of it `depth` deep, holds a secret, each read as `pass` does. It is
     * `plain` where no more than escapes were read to come to it, and that makes a difference. Each
     * reading is made when the ones before it found nothing, so no more than one a layer is held
     * beside what was `read`.
     */
    #within(
        text: string,
        shortest: number,
        depth: number,
        pass: Pass,
        read: Read,
        plain: boolean,
    ): boolean {
        // Before its escapes are joined: a break is free in what stands between two signs, and what is
        // decoded may look like an escape that is broken.
        if (plain ? this.#holdsPlain(text) : this.#holds(text)) {
            return true;
        }
        if (depth === 0) {
            return false;
        }
        const joined = mended(text, pass.joins);
        for (const [reading, escaped] of readings(joined, shortest, pass)) {
            const still = plain && escaped;
            if (!read.holds(reading, depth - 1, still)) {
                if (this.#within(reading, shortest, depth - 1, pass, read, still)) {
                    return true;
                }
                read.keep(reading, depth - 1, still);
            }
        }
        return false;
    }

    /**
     * As `#holds`, where a few signs stand across the lines of `text` by chance, and no one who records
     * it can take them out: so within a word of a short secret each break is read alike.
     */
    #holdsPlain(text: string): boolean {
        return (
            PASSES.some(({ lines }) => this.#holds(lines(text).joined, (one) => one.short)) ||
            this.#holds(text, brokenAtBlanks)
        );
    }

    #holds(text: string, may?: May): boolean {
        const folded = new Folded(text);
        return this.#secrets.some((secret) => folded.holds(secret, may));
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

/** Of how many signs a secret is that may be folded anywhere in a text that is not decoded. */
const LONG = 6;

/** How many characters of `value` are signs. No encoding writes one in less than a sign. */
function signed(value: string): number {
    return Array.from(value.replaceAll(/[ \t\r\n]/g, '')).length;
}

/** A secret by its signs alone, and by what stands between them. */
export interface Sought {
    readonly signs: string;
    /** What is before each of the signs, and after the last. */
    readonly gaps: readonly string[];
    /** Before which of the signs, but for the first, it has a blank or a break of its own. */
    readonly within: readonly number[];
    readonly short: boolean;
}

/** `value` as it is looked for. */
export function sought(value: string): Sought {
    const { signs, gaps } = new Folded(binary(utf8(value)));
    const within = gaps.flatMap((gap, place) =>
        gap !== '' && place > 0 && place < signs.length ? [place] : [],
    );
    return { signs, gaps, within, short: signed(value) < LONG };
}

/** What stands between the signs of a text. */
export interface Between {
    readonly gaps: readonly string[];
    /** How many of the gaps before each are of blanks alone. */
    readonly blanks: readonly number[];
}

/** Whether a secret whose signs a text has from `at` on may be meant there. */
type May = (secret: Sought, between: Between, at: number) => boolean;

/** Whether `secret` is long, or the text has a break in it only where it has a blank of its own. */
function brokenAtBlanks(secret: Sought, { gaps }: Between, at: number): boolean {
    const within = secret.gaps.slice(1, -1);
    return (
        !secret.short ||
        within.every((own, place) => own !== '' || !isBroken(String(gaps[at + place + 1])))
    );
}

/**
 * A text by its signs alone, without its blanks and breaks: what a document folds is the same in them,
 * wherever a line of it is broken and however far the next is indented.
 */
export class Folded {
    readonly signs: string;
    readonly #whole: string;

    constructor(whole: string) {
        this.#whole = whole;
        this.signs = whole.replaceAll(/[ \t\r\n]/g, '');
    }

    /** What is before each of the signs, and after the last. */
    get gaps(): readonly string[] {
        return this.#whole.split(/[^ \t\r\n]/);
    }

    /** Whether the text holds `secret`, as it is or folded, where it `may` stand. */
    holds(secret: Sought, may: May = () => true): boolean {
        const first = this.signs.indexOf(secret.signs);
        if (first < 0) {
            return false;
        }
        const { gaps } = this;
        let blank = 0;
        const blanks = gaps.map((gap) => {
            const before = blank;
            blank += Number(gap !== '' && !isBroken(gap));
            return before;
        });
        const between = { gaps, blanks };
        let wrong = 0;
        for (const at of places(this.signs, secret.signs, first)) {
            // Each place ends past the one before it, and so past that gap.
            if (wrong <= at || fits(secret, between, at, wrong - at)) {
                const found = wrongIn(secret, between, at);
                if (found === undefined && may(secret, between, at)) {
                    return true;
                }
                wrong = found ?? at;
            }
        }
        return false;
    }
}

/** Whether `gap` has a break in it. */
function isBroken(gap: string): boolean {
    return /[\r\n]/.test(gap);
}

/**
 * Each place `signs` has `secret` at, from the `first` on. A secret that repeats itself is at many, one
 * within another, and each sign is read once for all of them.
 */
function* places(signs: string, secret: string, first: number): Generator<number, void> {
    // How many signs at the start of the secret end again at each of its signs.
    const back: number[] = [0];
    const next = (from: number, sign: string): number => {
        let matched = from;
        while (matched > 0 && secret.charAt(matched) !== sign) {
            matched = Number(back[matched - 1]);
        }
        return secret.charAt(matched) === sign ? matched + 1 : 0;
    };
    for (let at = 1; at < secret.length; at++) {
        back.push(next(Number(back[at - 1]), secret.charAt(at)));
    }
    let matched = 0;
    for (let at = first; at < signs.length; at++) {
        matched = next(matched, signs.charAt(at));
        if (matched === secret.length) {
            yield at + 1 - matched;
            matched = Number(back[matched - 1]);
        }
    }
}

/**
 * Whether the gap a text has at the `place` of `secret`, whose signs it has from `at` on, may be the
 * secret's: a gap with a break in it may be a fold, at a blank of the secret or within a word, a break
 * of the secret's own may be left out, as where a value a file ends is written in a line, and any other
 * gap is the secret's own.
 */
function fits(
    secret: Sought,
    between: Between,
    at: number,
    place: number,
    as = (gap: string, own: string): boolean => gap === own,
): boolean {
    const [gap, own] = [String(between.gaps[at + place]), String(secret.gaps[place])];
    return isBroken(gap) || isBroken(own) || as(gap, own);
}

/**
 * Nothing where the signs of `secret`, which a text has from `at` on, are the secret, and otherwise the
 * gap of the text that is not the secret's, or `at` where it is none between the signs or not known.
 *
 * A stranger may write both the secret and the text, so that the signs stand at nearly every place. So
 * the blanks where the secret has none are counted and not looked for, which leaves a place to cost no
 * more than the secret has blanks; and the gap that was wrong is the first one looked at in the next.
 */
export function wrongIn(secret: Sought, between: Between, at: number): number | undefined {
    const last = secret.signs.length;
    const wrong = secret.within.find((place) => !fits(secret, between, at, place));
    if (wrong !== undefined) {
        return at + wrong;
    }
    const before = (place: number) => Number(between.blanks[at + place]);
    const own = secret.within.filter((place) => before(place + 1) > before(place));
    return before(last) - before(1) === own.length &&
        fits(secret, between, at, 0, (gap, front) => gap.endsWith(front)) &&
        fits(secret, between, at, last, (gap, back) => gap.startsWith(back))
        ? undefined
        : at;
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
 * to be read deeper is read again. Less is looked for in a plain text than in what bytes say, so what
 * held nothing as the one holds nothing as the other, and not the other way round.
 */
export class Read {
    /** How many times the text's own length is kept at the most. */
    static readonly MOST = 16;

    /** How deep each was read as what bytes say, and as a plain text, or -1. */
    readonly #foundNothing = new Map<string, readonly [bytes: number, plain: number]>();
    /**
     * How many bytes more are kept. A reading past it is not kept, and is read again where it comes
     * again, which costs time and loses nothing.
     */
    #room: number;

    constructor(length: number) {
        this.#room = length * Read.MOST;
    }

    /** Whether `reading` was read `depth` deep or deeper, and for as much as one that is `plain` or not. */
    holds(reading: string, depth: number, plain = false): boolean {
        const [bytes, escaped] = this.#foundNothing.get(reading) ?? NEVER;
        return bytes >= depth || (plain && escaped >= depth);
    }

    /** Keeps `reading`, read `depth` deep, which it does not hold as deep. */
    keep(reading: string, depth: number, plain = false): void {
        const held = this.#foundNothing.get(reading);
        const room = held === undefined ? this.#room - reading.length : this.#room;
        if (room >= 0) {
            const [bytes, escaped] = held ?? NEVER;
            this.#room = room;
            this.#foundNothing.set(reading, plain ? [bytes, depth] : [depth, escaped]);
        }
    }
}

/** What was never read. */
const NEVER = [-1, -1] as const;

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
    /** As Base64 is read, which goes on over a break. */
    readonly joined: string;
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
    /** How many signs write `secret` at the least. */
    readonly least: (secret: string) => number;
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
        return { joined, hexadecimal: [text, joined], utf16: [text] };
    },
    least: (secret) => utf8(secret).length,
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
        return { joined, hexadecimal: [joined], utf16: [text, joined] };
    },
    // A blank may be left out where a line ends, and UTF-16 has less bytes for some characters.
    least: signed,
};

/**
 * A sign before a break may begin an escape a fold broke, and may be none, as in `100%` at the end of
 * a line. So a text is read twice, and in the same way in every layer: to choose in each would cost
 * twice as much for each.
 */
const PASSES: readonly Pass[] = [STRICT, MENDED];

/** What a text says another way, and whether only an escape was read for it. */
type Reading = readonly [said: string, escaped: boolean];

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
): Generator<Reading, void> {
    for (const [reading, escaped] of everyReading(text, shortest, pass)) {
        if (reading !== '' && reading !== text) {
            yield [reading, escaped];
        }
    }
}

function* everyReading(text: string, shortest: number, pass: Pass): Generator<Reading, void> {
    for (const [sign, reads] of pass.escapes) {
        if (text.includes(sign)) {
            yield [decoded(text, sign, reads), true];
        }
    }
    const lines = pass.lines(text);
    const signs = lines.joined.replaceAll('-', '+').replaceAll('_', '/');
    const base64 = runs(signs, /[^A-Za-z0-9+/]/, shortest);
    for (const skip of [0, 1, 2, 3]) {
        yield [fromBase64(base64, skip), false];
    }
    for (const one of new Set(lines.hexadecimal)) {
        const digits = runs(one, /[^0-9A-Fa-f]/, shortest);
        yield [fromHex(digits, 0), false];
        yield [fromHex(digits, 1), false];
    }
    for (const one of new Set(lines.utf16)) {
        for (const reading of fromUtf16(one)) {
            yield [reading, false];
        }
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
    let end = at;
    // Past the end of the text there is no sign, and nothing is added.
    const ends = Array.from({ length: MOST_SIGNS }, () => {
        const past = pastBlanks(text, end, GAP);
        const from = isBroken(text.slice(end, past)) ? past : end;
        signs += text.charAt(from);
        end = from + 1;
        return end;
    });
    const length = one(signs, 0)?.[1];
    return length === undefined
        ? undefined
        : [signs.slice(0, length), Number(ends[length - 1]) - at];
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
    return byte === undefined ? undefined : [String.fromCodePoint(byte), 3];
}

/** `&amp;` and `&#x2F;`, as XML and HTML write a character. */
function entity(text: string, at: number): Escaped {
    const MOST_ENTITY = 8;
    // Where there is no `;`, the name is empty, and names nothing.
    const end = text.slice(at + 1, at + 1 + MOST_ENTITY).indexOf(';');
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
