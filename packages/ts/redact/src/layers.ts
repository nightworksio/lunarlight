// The package's own gate: a text read in every way a secret may have been written into it, for a
// host that has no module, or a module of another version.

import { utf8, XML_ENTITIES } from '@nightworksio/lunarlight-shared';
import { fromLenientBase64 } from '@nightworksio/lunarlight-encoding';
import { percentDecode } from '@nightworksio/lunarlight-http';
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
        // A fold, not a spread: a spread of more values than the engine takes as arguments throws.
        this.#shortest = this.#secrets.reduce(
            (shortest, secret) => Math.min(shortest, secret.length),
            Infinity,
        );
    }

    finds(text: Uint8Array): boolean {
        return this.#secrets.length > 0 && this.#within(binary(text), MOST_LAYERS);
    }

    #within(text: string, depth: number): boolean {
        return (
            this.#secrets.some((secret) => text.includes(secret)) ||
            (depth > 0 &&
                readings(text, this.#shortest).some((reading) => this.#within(reading, depth - 1)))
        );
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
 * `text` read in each way a secret may be written in it, where that is another text. A secret is
 * at least `shortest` long. Its tests read it alone, as no answer of a gate tells a reading the
 * text already was from one it never made.
 */
export function readings(text: string, shortest: number): string[] {
    const found = new Set([
        decodedBy(text, '\\', escape),
        binary(percentDecode(Uint8Array.from(text, (one) => one.charCodeAt(0)))),
        decodedBy(text, '&', entity),
        text.replaceAll('+', ' '),
        ...[0, 1, 2, 3].map((skip) => fromBase64(text, shortest, skip)),
        ...[0, 1].map((skip) => fromHex(text, shortest, skip)),
    ]);
    // The text itself is read already, and nothing holds no secret: each is no other reading.
    found.delete(text);
    found.delete('');
    return [...found];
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
    // A run shorter than a secret says none whole, and what each run says is read as one text, as
    // the lines of a mail are.
    return (
        written
            .split(/[^A-Za-z0-9+/]/)
            .filter((run) => run.length >= shortest)
            .map((run) => run.slice(skip))
            // One character is not enough for a byte.
            .map((run) => run.slice(0, run.length - Number(run.length % 4 === 1)))
            // Read with or without its padding, and with bits set past the last byte: nobody knows who
            // wrote it. A run of Base64's characters that ends at a byte is never refused.
            .map((run) => binary(fromLenientBase64(run) as Uint8Array))
            .join('')
    );
}

/** What the runs of hexadecimal digits in `text` say, read from the digit `skip` of each. */
function fromHex(text: string, shortest: number, skip: number): string {
    const pairs = text
        .split(/[^0-9A-Fa-f]/)
        .filter((run) => run.length >= shortest)
        .flatMap((run) => Array.from(run.slice(skip).matchAll(/../g), ([pair]) => pair));
    return pairs.map((pair) => String.fromCodePoint(Number.parseInt(pair, 16))).join('');
}
