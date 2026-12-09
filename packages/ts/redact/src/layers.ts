// The package's own gate: a text read in every way a secret may have been written into it, for a
// host that has no module, or a module of another version.

import { fromLenientBase64, utf8 } from '@nightworksio/lunarlight-bytes';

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
        this.#shortest = Math.min(...this.#secrets.map((secret) => secret.length));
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

Object.defineProperty(Layers.prototype, Symbol.for('nodejs.util.inspect.custom'), {
    value(this: Layers): string {
        return `Layers { secrets: ${String(this.toJSON().secrets)} }`;
    },
});

/** `bytes` as a text of one character for each byte, which the searches of a text read fast. */
function binary(bytes: Uint8Array): string {
    let text = '';
    for (let at = 0; at < bytes.length; at += 0x8000) {
        text += String.fromCodePoint(...bytes.subarray(at, at + 0x8000));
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
    return byte === undefined ? undefined : [String.fromCodePoint(byte), 3];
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
                out += String.fromCodePoint(Number.parseInt(run.slice(at, at + 2), 16));
            }
        }
    }
    return out;
}
