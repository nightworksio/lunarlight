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
    readonly short: boolean;
}

/** `value` as it is looked for. */
export function sought(value: string): Sought {
    const { signs, gaps } = new Folded(binary(utf8(value)));
    return { signs, gaps, short: signed(value) < LONG };
}

/** Whether a secret whose signs a text with these `gaps` has from `at` on may be meant there. */
type May = (secret: Sought, gaps: readonly string[], at: number) => boolean;

/** Whether `secret` is long, or the text has a break in it only where it has a blank of its own. */
function brokenAtBlanks(secret: Sought, gaps: readonly string[], at: number): boolean {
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

    /**
     * Whether the text holds `secret`, as it is or folded, where it `may` stand.
     *
     * A stranger may write both, so that the signs of a secret that repeats itself stand at nearly every
     * place. What keeps the secret from standing at one is then in the text, or in the secret, and does
     * so at the next place too: so the gap that was wrong is asked first, by where it is in either, and
     * the whole secret only where both are right.
     */
    holds(secret: Sought, may: May = () => true): boolean {
        if (!this.signs.includes(secret.signs)) {
            return false;
        }
        const { gaps } = this;
        let inText = 0;
        let inSecret = 0;
        for (const at of places(this.signs, secret.signs)) {
            const isRight = (place: number): boolean => fits(secret, gaps, at, place);
            if (isRight(inSecret) && isRight(inText - at)) {
                const wrong = secret.gaps.findIndex((_, place) => !isRight(place));
                if (wrong < 0 && may(secret, gaps, at)) {
                    return true;
                }
                inText = at + wrong;
                inSecret = wrong;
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
 * Each place `signs` has `secret` at. A secret that repeats itself is at many, one within another, and
 * each sign is read once for all of them (Knuth, Morris and Pratt).
 */
export function* places(signs: string, secret: string): Generator<number, void> {
    // For each count of signs that are matched, how many are where the next is another: one less than
    // none, where it is the first that is.
    const back = [-1];
    const next = (from: number, sign: string): number => {
        let matched = from;
        while (matched >= 0 && secret.charAt(matched) !== sign) {
            matched = Number(back[matched]);
        }
        return matched + 1;
    };
    for (const sign of secret) {
        back.push(next(Number(back.at(-1)), sign));
    }
    let [end, matched] = [0, 0];
    for (const sign of signs) {
        end++;
        matched = next(matched, sign);
        if (matched === secret.length) {
            yield end - matched;
        }
    }
}

/**
 * Whether the gap a text has at the `place` of `secret`, whose signs it has from `at` on, may be the
 * secret's, or is none of it: a gap with a break in it may be a fold, at a blank of the secret or within
 * a word, a break of the secret's own may be left out, as where a value a file ends is written in a line,
 * and any other gap is the secret's own, where what is before and after the secret may add to it.
 */
function fits(secret: Sought, gaps: readonly string[], at: number, place: number): boolean {
    const own = secret.gaps[place];
    const gap = String(gaps[at + place]);
    return (
        own === undefined ||
        gap === own ||
        isBroken(gap) ||
        isBroken(own) ||
        (place === 0 && gap.endsWith(own)) ||
        (place === secret.signs.length && gap.startsWith(own))
    );
}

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
        ['\\', joining(escape)],
        ['%', joining(written)],
        ['&', joining(entity)],
        [
            '=',
            (text, at) =>
                /[ \t\r\n]/.test(text.charAt(at + 1)) ? undefined : joining(written)(text, at),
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
        yield [decoded(text, sign, reads), true];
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
    return text.replaceAll(/[ \t\r\n]+/g, (gap) => (isBroken(gap) ? '' : gap));
}

/** `text` with what each of `joins` makes of an escape a break, and the blanks beside it, stood in. */
function mended(text: string, joins: Escapes): string {
    return joins.reduce((joined, [sign, one]) => decoded(joined, sign, one), text);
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

/** A break, and the blanks beside it, as a pattern writes them. */
const FOLD = String.raw`[ \t]*[\r\n][ \t\r\n]*`;

/**
 * The `most` signs `text` has from `at` on, or what there are, as they are written in it: each with a
 * {@link FOLD} before it or none.
 */
function signsAt(text: string, at: number, most: number): string {
    const signs = new RegExp(String.raw`(?:(?:${FOLD})?[^ \t\r\n]|[ \t]){0,${String(most)}}`, 'y');
    signs.lastIndex = at;
    return String(signs.exec(text));
}

/** An escape a break may stand in: what it says, as it is written in one piece, and how long it is. */
interface Mended {
    readonly said: string;
    readonly signs: string;
    readonly length: number;
}

/**
 * The escape `one` reads in `text` at `at`, when a break and the blanks beside it may stand between any
 * two of its signs.
 */
function overBreaks(text: string, at: number, one: Reads): Mended | undefined {
    const signs = unfolded(signsAt(text, at, MOST_SIGNS));
    const found = one(signs, 0);
    return (
        found && {
            said: found[0],
            signs: signs.slice(0, found[1]),
            length: signsAt(text, at, found[1]).length,
        }
    );
}

/** What joins an escape `one` reads that a break stands in. */
function joining(one: Reads): Reads {
    return (text, at) => {
        const read = overBreaks(text, at, one);
        return read && [read.signs, read.length];
    };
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
function printable(text: string, at: number, left = ''): Escaped {
    const end = /=[ \t]*(?:\r\n|[\r\n])/y;
    end.lastIndex = at;
    const [found] = end.exec(text) ?? [];
    return found === undefined ? written(text, at) : [left, found.length];
}

/**
 * As `printable`, with the break left where a line ends in a `=`: what stands between two signs may
 * hold any blanks beside a break, so the next line may be indented.
 */
function broken(text: string, at: number): Escaped {
    return printable(text, at, '\n');
}

/** As `broken`, where the break a `=` stands before is one within an escape if digits are after it. */
function folded(text: string, at: number): Escaped {
    const read = overBreaks(text, at, written);
    return read === undefined ? broken(text, at) : [read.said, read.length];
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
    const everyOther = text.slice(start).replaceAll(/(.)./gs, '$1');
    return everyOther.includes('\0'.repeat(LATIN));
}

/**
 * What the units `text` holds from `start` on say, each of two bytes that `unit` puts together. A
 * character of `text` is a byte, and two units that are the halves of a pair are one once joined.
 */
function units(
    text: string,
    start: number,
    unit: (first: number, second: number) => number,
): string {
    const pairs = Array.from(text.slice(start).matchAll(/../gs), ([pair]) =>
        unit(Number(pair.codePointAt(0)), Number(pair.codePointAt(1))),
    );
    return binary(utf8(pairs.map((code) => String.fromCodePoint(code)).join('')));
}
