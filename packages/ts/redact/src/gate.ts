// The gate a text passes before anyone is handed it, and the proof that it did.
//
// A redactor removes what it knows, and what it does not know stays. So a text that must not hold a
// secret is checked once more, for the secrets the caller holds, before it is written. The gate
// shares no code with the redactor: a fault in what removes a secret must not also hide it. And it
// reads a text in every way a secret may have been written into it.

import { fromLenientBase64, utf8 } from '@nightworksio/lunarlight-bytes';
import type { Secret } from '@nightworksio/lunarlight-secret';

import type { Redactor } from './redactor.ts';
import { isBlank } from './spelling.ts';

/**
 * How often a text is decoded again, and read once more: a secret that is escaped in JSON that is
 * Base64 in JSON is three deep.
 */
export const MOST_LAYERS = 3;

/** The one way to a {@link Checked}, which the gate holds and nothing else is handed. */
const PASSED: unique symbol = Symbol('checked');

/**
 * What looks for known secrets.
 *
 * It reads a text as it is, and as JSON, a URL, a form, XML and HTML, Base64 in either alphabet and
 * hexadecimal write one, each of them as many as {@link MOST_LAYERS} deep. A secret it was not
 * given, in a place nothing tells of, it does not find: it answers for the secrets it holds.
 *
 * Nothing about it shows a secret: what it holds is in fields of its own, which no inspection and
 * no JSON reaches.
 */
export class Gate {
    /** Each secret's UTF-8, one character for each byte, as the texts it reads are held. */
    readonly #secrets: readonly string[];
    /** The length of the shortest, in bytes. */
    readonly #shortest: number;

    /** A gate for `secrets`. A blank one is left out: it is in every text. */
    constructor(secrets: readonly Secret[]) {
        this.#secrets = secrets
            .map((secret) => secret.expose())
            .filter((value) => !isBlank(value))
            .map((value) => binary(utf8(value)));
        this.#shortest = Math.min(...this.#secrets.map((secret) => secret.length));
    }

    /** Whether `text` holds a secret, however it is written in it. */
    finds(text: string | Uint8Array): boolean {
        const bytes = binary(typeof text === 'string' ? utf8(text) : text);
        return this.#secrets.length > 0 && this.#within(bytes, MOST_LAYERS);
    }

    #within(text: string, depth: number): boolean {
        return (
            this.#secrets.some((secret) => text.includes(secret)) ||
            (depth > 0 &&
                readings(text, this.#shortest).some((reading) => this.#within(reading, depth - 1)))
        );
    }

    /**
     * `text`, as checked: the proof that the gate found no secret in it.
     *
     * @throws {@link Leak} where it holds one, which says nothing of which or where.
     */
    check(text: string): Checked {
        if (this.finds(text)) {
            throw new Leak();
        }
        return new Checked(PASSED, text);
    }

    /**
     * `text` as `redactor` writes it, and then checked: what a caller that writes a text where
     * others read it does.
     *
     * @throws {@link Leak} where the redactor left a secret in it.
     */
    redacted(redactor: Redactor, text: string): Checked {
        return this.check(redactor.text(text));
    }
}

/**
 * A text the {@link Gate} found no secret in.
 *
 * Only a gate makes one, so a type that holds its texts as `Checked` holds nothing that was not
 * checked. Its string and its JSON are the text.
 */
export class Checked {
    /** The text. */
    readonly text: string;

    /** @throws TypeError unless a gate makes it. */
    constructor(passed: typeof PASSED, text: string) {
        if (passed !== PASSED) {
            throw new TypeError('only a gate makes a checked text');
        }
        this.text = text;
    }

    /** The text. */
    toString(): string {
        return this.text;
    }

    /** The text. */
    toJSON(): string {
        return this.text;
    }
}

/**
 * Why a text is not {@link Checked}: the gate found a secret in it.
 *
 * It says neither which nor where, so that passing it on tells nobody what the secret is.
 */
export class Leak extends Error {
    override readonly name = 'Leak';
    /** The name it has in every language. */
    readonly kind = 'leak';

    constructor() {
        super('the text holds a known secret');
    }
}

/** `bytes` as a text of one character for each byte, which the searches of a text read fast. */
function binary(bytes: Uint8Array): string {
    let text = '';
    for (let at = 0; at < bytes.length; at += 0x8000) {
        text += String.fromCharCode(...bytes.subarray(at, at + 0x8000));
    }
    return text;
}

/** An escape's bytes, and how many it took. */
type Escaped = readonly [said: string, length: number] | undefined;

/**
 * `text` read in each way a secret may be written in it, where that is another text. A secret is
 * at least `shortest` long.
 */
function readings(text: string, shortest: number): string[] {
    const decoded = [
        decodedBy(text, '\\', escape),
        decodedBy(text, '%', percent),
        decodedBy(text, '&', entity),
        text.replaceAll('+', ' '),
    ].filter((reading) => reading !== text);
    return [
        ...decoded,
        ...[0, 1, 2, 3].map((skip) => fromBase64(text, shortest, skip)),
        ...[0, 1].map((skip) => fromHex(text, shortest, skip)),
    ].filter((reading) => reading !== '');
}

/** `text` with what `one` reads in place of each escape it starts with at a `sign`. */
function decodedBy(text: string, sign: string, one: (text: string, at: number) => Escaped): string {
    let out = '';
    let from = 0;
    let at = text.indexOf(sign);
    while (at >= 0) {
        const read = one(text, at);
        if (read === undefined) {
            at = text.indexOf(sign, at + 1);
        } else {
            out += text.slice(from, at) + read[0];
            from = at + read[1];
            at = text.indexOf(sign, from);
        }
    }
    return out + text.slice(from);
}

/** The number the hexadecimal `digits` write, or nothing where one is none. */
function hex(digits: string): number | undefined {
    return /^[0-9A-Fa-f]*$/.test(digits) ? Number.parseInt(`0${digits}`, 16) : undefined;
}

/** The UTF-8 of the character `code` is, or nothing where it is none. */
function character(code: number): string | undefined {
    const surrogate = code >= 0xd800 && code <= 0xdfff;
    return surrogate || code > 0x10ffff ? undefined : binary(utf8(String.fromCodePoint(code)));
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

/** `%2F`, as a URL and a form write a byte. */
function percent(text: string, at: number): Escaped {
    const digits = text.slice(at + 1, at + 3);
    const byte = digits.length === 2 ? hex(digits) : undefined;
    return byte === undefined ? undefined : [String.fromCharCode(byte), 3];
}

/** What each entity XML and HTML write by a name stands for. */
const NAMED: Readonly<Record<string, string>> = {
    amp: '&',
    lt: '<',
    gt: '>',
    quot: '"',
    apos: "'",
};

/** `&amp;` and `&#x2F;`, as XML and HTML write a character. */
function entity(text: string, at: number): Escaped {
    const LONGEST = 8;
    const end = text.slice(at + 1, at + 1 + LONGEST).indexOf(';');
    if (end < 0) {
        return undefined;
    }
    const name = text.slice(at + 1, at + 1 + end);
    const said = Object.hasOwn(NAMED, name) ? NAMED[name] : numbered(name);
    return said === undefined ? undefined : [said, end + 2];
}

/** The character `&#…;` names, as the bytes of its UTF-8. */
function numbered(name: string): string | undefined {
    if (/^#[xX][0-9A-Fa-f]*$/.test(name)) {
        return character(Number.parseInt(`0${name.slice(2)}`, 16));
    }
    return /^#\+?[0-9]+$/.test(name) ? character(Number(name.slice(1))) : undefined;
}

/**
 * What the runs of Base64 in `text` say, read from the character `skip` of each: a run may start
 * before the secret's own does, as after a `/`, and one of four places is where that begins a
 * byte.
 */
function fromBase64(text: string, shortest: number, skip: number): string {
    // A mail breaks its Base64 in lines, and a URL has signs of its own for it.
    const written = text
        .replace(/[\r\n]/g, '')
        .replaceAll('-', '+')
        .replaceAll('_', '/');
    let out = '';
    for (const run of written.split(/[^A-Za-z0-9+/]/)) {
        if (run.length >= shortest && run.length >= skip) {
            out += binary(fromLenientBase64(run.slice(skip)));
        }
    }
    return out;
}

/** What the runs of hexadecimal digits in `text` say, read from the digit `skip` of each. */
function fromHex(text: string, shortest: number, skip: number): string {
    let out = '';
    for (const run of text.split(/[^0-9A-Fa-f]/)) {
        if (run.length >= shortest) {
            for (let at = skip; at + 2 <= run.length; at += 2) {
                out += String.fromCharCode(Number.parseInt(run.slice(at, at + 2), 16));
            }
        }
    }
    return out;
}
