// What a redactor leaves where a text says where a secret lives, or shows one on purpose, and holds
// none it was not handed.
//
// A text that tells a person how to set a secret up names it: `secret = "NAME"`, a header shown as
// `Authorization: Bearer [REDACTED:NAME]`. And a program sometimes hands a person a value it made
// for them, a link signed for them or a token to paste elsewhere. Keys and shapes take all of these,
// as they cannot tell a name from a value or a value given away from one that leaked. So the caller
// says, and nothing is left on a guess: a reference is a name under a key the caller declares, or
// the marker that names one, and a name is held to a form no random value takes; a value handed is
// an exact one the caller passes, left where it stands alone and nowhere else. A known value is
// taken within a reference still: one that is held is a secret, whatever it is written beside.

import { utf8 } from '@nightworksio/lunarlight-bytes';

import { anyOf, has, isBlank, members } from './bytes.ts';
import { Exact } from './exact.ts';
import { ONE_WORD } from './fields.ts';
import { type Entry, position } from './keys.ts';
import type { Range } from './scan.ts';

/** The longest name a reference is, in bytes: as long as the longest name a marker shows. */
export const LONGEST_REFERENCE = 64;

/**
 * The longest word of a reference's name, in bytes. A value written in capitals alone is a Base32
 * secret, and the shortest that is kept for one, 80 bits, is 16 of them, so no such value is one
 * word of a name.
 */
export const LONGEST_WORD = 15;

/**
 * The signs that go on a value, beside the ASCII letters and digits: what a token, a path, Base64 in
 * either alphabet and percent-encoding are written with, and what joins a login to its host. A value
 * with one of them before it is the end of a longer one.
 */
export const GLUED = '%+-./:@_~';

/** The same after a value, with `=` too: Base64 pads with it, and before a value it ends the key. */
export const GLUED_AFTER = '%+-./:=@_~';

/** The marker that names a secret, up to its name. */
const OPENING = '[REDACTED:';

const isCapital = members((byte) => byte >= 0x41 && byte <= 0x5a);
const isDigit = members((byte) => byte >= 0x30 && byte <= 0x39);
const isLetter = members((byte) => isCapital(byte) || isCapital(byte - 0x20));
const isAlphanumeric = members((byte) => isLetter(byte) || isDigit(byte));
const isNameSign = members((byte) => isCapital(byte) || isDigit(byte) || byte === 0x5f);
const isSpace = anyOf(' \t');
const goesOnBefore = members((byte) => isAlphanumeric(byte) || utf8(GLUED).includes(byte));
const goesOnAfter = members((byte) => isAlphanumeric(byte) || utf8(GLUED_AFTER).includes(byte));
const isBreak = anyOf('\n\r');

/**
 * Whether `name` is plainly the name of a secret and no secret: words of capitals, each with digits
 * after it or none, or of digits alone, joined by `_`, beginning with a capital: `SERVER_TOKEN`,
 * `S3_KEY`, `DISCORD_2_WEBHOOK`. Each word is at most {@link LONGEST_WORD} long and the name at most
 * {@link LONGEST_REFERENCE}.
 */
export function isReference(name: Uint8Array): boolean {
    if (name.length > LONGEST_REFERENCE || !isCapital(name[0])) {
        return false;
    }
    let start = 0;
    for (let at = 0; at <= name.length; at++) {
        if (at === name.length || name[at] === 0x5f) {
            if (!isWord(name.subarray(start, at))) {
                return false;
            }
            start = at + 1;
        }
    }
    return true;
}

/** Whether `word` is one word of a reference's name. */
function isWord(word: Uint8Array): boolean {
    // Where the capitals end, which is nowhere where the word is all capitals.
    const letters = word.findIndex((byte) => !isCapital(byte));
    return (
        word.length >= 1 &&
        word.length <= LONGEST_WORD &&
        (letters < 0 || word.subarray(letters).every((byte) => isDigit(byte)))
    );
}

/** Whether `[start, end]` of `text` stands alone: neither the byte before it nor the one after it goes on a value. */
export function alone(text: Uint8Array, [start, end]: Range): boolean {
    // What is past either end of the text is undefined, which goes on nothing.
    return !goesOnBefore(text[start - 1]) && !goesOnAfter(text[end]);
}

/**
 * Where what is left at `[start, end]` of `text` begins, with the scheme of a header before it:
 * `Bearer ` and the value is left as the value is. One of {@link ONE_WORD}'s schemes, and spaces
 * between it and the value.
 */
export function withScheme(text: Uint8Array, [start]: Range): number {
    // What is before the text is undefined, which is neither a space, a letter nor a digit.
    let spaced = start;
    while (isSpace(text[spaced - 1])) {
        spaced--;
    }
    if (spaced === start) {
        return start;
    }
    let word = spaced;
    while (isLetter(text[word - 1])) {
        word--;
    }
    // A scheme is a word of its own: `9Bearer`, as `XBearer`, is none.
    const isAlone = !isDigit(text[word - 1]);
    const scheme = String.fromCharCode(...text.subarray(word, spaced)).toLowerCase();
    return isAlone && ONE_WORD.includes(scheme) ? word : start;
}

/** Whether `value`, under the key `key`, is a reference: a name, under one of `references`. */
export function isNamed(
    references: readonly Entry[] | undefined,
    key: string,
    value: Uint8Array,
): boolean {
    return references !== undefined && position(references, key) >= 0 && isReference(value);
}

/** What a redactor leaves: the references, where it reads them, and the values handed. */
export class Spared {
    /** The keys whose value is a reference where it is a name, where references are read at all. */
    readonly references: readonly Entry[] | undefined;
    /** The values handed, each of one line and not blank. */
    readonly #handed: readonly string[];
    readonly #exact: Exact | undefined;

    /**
     * Reading the references under `references` where they are given, and leaving `handed` where
     * each stands alone. A blank value is left out, as it would be found between every two signs,
     * and so is one of several lines, as a stream that holds back a line lets go of a text at its end.
     */
    constructor(references: readonly Entry[] | undefined, handed: readonly string[]) {
        this.references = references;
        this.#handed = handed.filter((value) => !isBlank(value) && !utf8(value).some(isBreak));
        this.#exact =
            this.#handed.length > 0
                ? new Exact(this.#handed.map((value) => utf8(value)))
                : undefined;
    }

    /** Whether any value is handed. */
    get hands(): boolean {
        return this.#exact !== undefined;
    }

    /**
     * Whether `value`, under `key` in a document, is left whole: a name under a key of the
     * references, or a value handed, or a marker that names a secret, with a scheme before it or
     * none.
     */
    spares(key: string, value: string): boolean {
        const bytes = utf8(value);
        return (
            isNamed(this.references, key, bytes) ||
            this.#handed.includes(value) ||
            this.names(bytes).some(([start, end]) => start === 0 && end === bytes.length)
        );
    }

    /** Where in `text` a value handed stands alone, each from the scheme before it. */
    handedIn(text: Uint8Array): Range[] {
        return (this.#exact?.found(text) ?? [])
            .map(({ range }) => range)
            .filter((range) => alone(text, range))
            .map((range): Range => [withScheme(text, range), range[1]]);
    }

    /**
     * Where in `text` a marker that names a secret stands alone, each from the scheme before it, in
     * order, where references are read: `[REDACTED:`, the capitals, digits and `_` of a name, and
     * `]`, as the Rust crate's `NAMED_MARKER` finds one.
     */
    names(text: Uint8Array): Range[] {
        if (this.references === undefined) {
            return [];
        }
        const names: Range[] = [];
        // Each `[` is where a marker may open.
        for (let at = text.indexOf(0x5b); at >= 0; at = text.indexOf(0x5b, at + 1)) {
            if (!has(text, OPENING, at)) {
                continue;
            }
            // The signs of a name, which no opening is of, so each is read once.
            const from = at + OPENING.length;
            let end = from;
            while (isNameSign(text[end])) {
                end++;
            }
            const marker: Range = [at, end + 1];
            if (
                has(text, ']', end) &&
                isReference(text.subarray(from, end)) &&
                alone(text, marker)
            ) {
                names.push([withScheme(text, marker), marker[1]]);
            }
        }
        return names;
    }
}

/**
 * Places in a text, which may overlap, put so that whether a range is within one of them is asked
 * once for each range and not once for each place: in the order they start, each reaching as far as
 * the furthest that starts before it.
 */
export class Places {
    readonly #places: Range[];

    constructor(places: readonly Range[]) {
        let furthest = 0;
        this.#places = [...places]
            .sort(([one], [other]) => one - other)
            .map(([start, end]): Range => {
                furthest = Math.max(furthest, end);
                return [start, furthest];
            });
    }

    /** Whether `[start, end]` is within one of the places. */
    hold([start, end]: Range): boolean {
        let low = 0;
        let high = this.#places.length;
        while (low < high) {
            const middle = (low + high) >>> 1;
            const place = this.#places[middle];
            if (place && place[0] <= start) {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        const last = this.#places[low - 1];
        return last !== undefined && last[1] >= end;
    }
}
