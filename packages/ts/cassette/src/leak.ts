// The gate a cassette passes before anyone is handed it.
import { fromLenientBase64, same, textOf, utf8 } from '@nightworksio/lunarlight-bytes';

import { bytesOf } from './body.ts';
import { append, hexValue } from './bytes.ts';
import type { Header, Recording } from './cassette.ts';
import { carries, masked } from './credentials.ts';
import { type Rewrite, rewritten } from './json.ts';

/** How often a text is decoded again: a secret escaped in JSON that is Base64 in JSON is three deep. */
const DEPTH = 3;

/** `bytes` as a text of one character for each byte, which a text's own search reads quickly. */
function latin1(bytes: Uint8Array): string {
    let text = '';
    for (let at = 0; at < bytes.length; at += 0x2000) {
        text += String.fromCharCode(...bytes.subarray(at, at + 0x2000));
    }
    return text;
}

/**
 * What looks for known secrets.
 *
 * It has nothing in common with what removes them, and it reads a text in every way a secret may
 * have been written into it.
 */
export class Gate {
    readonly #secrets: readonly string[];
    /** The length of the shortest, in bytes, or nothing where there is none. */
    readonly #shortest: number | undefined;

    constructor(secrets: readonly string[]) {
        const values = secrets.map((secret) => utf8(secret));
        this.#secrets = values.map(latin1);
        const lengths = values.map((value) => value.length);
        this.#shortest = lengths.length === 0 ? undefined : Math.min(...lengths);
    }

    /** Whether `text` holds a secret, however it is written in it. */
    finds(text: Uint8Array): boolean {
        return this.#shortest !== undefined && this.#within(text, this.#shortest, DEPTH);
    }

    #within(text: Uint8Array, shortest: number, depth: number): boolean {
        const read = latin1(text);
        return (
            this.#secrets.some((secret) => read.includes(secret)) ||
            (depth > 0 &&
                readings(text, shortest).some((reading) =>
                    this.#within(reading, shortest, depth - 1),
                ))
        );
    }

    /** Each place in `recording` that holds one of the secrets, or a credential in the clear. */
    check(recording: Recording): string[] {
        const found: string[] = [];
        recording.exchanges.forEach(({ request, answer }, index) => {
            if (this.finds(utf8(request.url))) {
                found.push(`exchange ${index}, in the URL`);
            }
            const messages = typeof answer === 'string' ? [request] : [request, answer];
            messages.forEach(({ headers, body }, response) => {
                const of = response === 0 ? 'request' : 'response';
                for (const name of this.#held(headers)) {
                    found.push(`exchange ${index}, in a header of the ${of}: ${name}`);
                }
                const bytes = bytesOf(body) ?? new Uint8Array();
                if (inClear(bytes) || this.finds(bytes)) {
                    found.push(`exchange ${index}, in the body of the ${of}`);
                }
            });
        });
        return found;
    }

    /** The name of each of `headers` that holds a secret, or a credential in the clear. */
    #held(headers: readonly Header[]): string[] {
        return headers
            .filter(
                ([name, value]) =>
                    (carries(name) && masked(name, value) !== value) ||
                    this.finds(utf8(`${name}: ${value}`)),
            )
            .map(([name]) => name);
    }
}

/** What tells of a header in JSON and changes nothing else. */
const TOLD: Rewrite = {
    text: (text) => text,
    takes: () => false,
    announces: carries,
};

/** Whether `body` is JSON that tells of a header and holds its credential: `{"name": "Cookie", …}`. */
function inClear(body: Uint8Array): boolean {
    const text = textOf(body);
    const told = text === undefined ? undefined : rewritten(text, TOLD);
    return told !== undefined && told !== text;
}

/**
 * `text` read in each way a secret may be written in it, where that is another text. A secret is
 * at least `shortest` bytes long.
 */
function readings(text: Uint8Array, shortest: number): Uint8Array[] {
    const decodings = [
        decoded(text, escape),
        decoded(text, percent),
        decoded(text, entity),
        text.map((byte) => (byte === 0x2b ? 0x20 : byte)),
    ].filter((reading) => !same(reading, text));
    return [
        ...decodings,
        ...[0, 1, 2, 3].map((skip) => fromBase64(text, shortest, skip)),
        ...[0, 1].map((skip) => fromHex(text, shortest, skip)),
    ].filter((reading) => reading.length > 0);
}

/** What an escape says, and how many bytes it takes. */
type Escaped = readonly [said: Uint8Array, length: number] | undefined;

/** `text` with what `one` reads in place of each escape it starts with. */
function decoded(text: Uint8Array, one: (text: Uint8Array, at: number) => Escaped): Uint8Array {
    const out: number[] = [];
    for (let at = 0; at < text.length;) {
        const escaped = one(text, at);
        if (escaped === undefined) {
            out.push(Number(text[at]));
            at += 1;
        } else {
            out.push(...escaped[0]);
            at += escaped[1];
        }
    }
    return Uint8Array.from(out);
}

/** The number the hexadecimal `digits` write, or nothing where one is no digit. */
function hex(digits: Uint8Array): number | undefined {
    let number = 0;
    for (const digit of digits) {
        const value = hexValue(digit);
        if (value === undefined) {
            return undefined;
        }
        number = number * 16 + value;
    }
    return number;
}

/** The character `code` as UTF-8, or nothing where it is none. */
function character(code: number | undefined): Uint8Array | undefined {
    return code === undefined || code > 0x10ffff || (code >= 0xd800 && code <= 0xdfff)
        ? undefined
        : utf8(String.fromCodePoint(code));
}

/** `\/` and `/`, as JSON writes a character. */
function escape(text: Uint8Array, at: number): Escaped {
    if (text[at] !== 0x5c || at + 1 >= text.length) {
        return undefined;
    }
    const sign = Number(text[at + 1]);
    if (sign === 0x75 && at + 6 <= text.length) {
        const said = character(hex(text.subarray(at + 2, at + 6)));
        return said === undefined ? undefined : [said, 6];
    }
    const SIGNS: Readonly<Record<number, number>> = { 0x6e: 0x0a, 0x72: 0x0d, 0x74: 0x09 };
    return [Uint8Array.of(SIGNS[sign] ?? sign), 2];
}

/** `%2F`, as a URL and a form write a byte. */
function percent(text: Uint8Array, at: number): Escaped {
    const number =
        text[at] === 0x25 && at + 3 <= text.length ? hex(text.subarray(at + 1, at + 3)) : undefined;
    return number === undefined ? undefined : [Uint8Array.of(number), 3];
}

/** The characters an entity names. */
const ENTITIES: Readonly<Record<string, string>> = {
    amp: '&',
    lt: '<',
    gt: '>',
    quot: '"',
    apos: "'",
};

/** `&amp;` and `&#x2F;`, as XML and HTML write a character. */
function entity(text: Uint8Array, at: number): Escaped {
    if (text[at] !== 0x26) {
        return undefined;
    }
    const end = text.subarray(at + 1, at + 9).indexOf(0x3b);
    const name = end < 0 ? undefined : textOf(text.subarray(at + 1, at + 1 + end));
    if (name === undefined) {
        return undefined;
    }
    const known = Object.hasOwn(ENTITIES, name) ? ENTITIES[name] : undefined;
    const said = known === undefined ? numbered(name) : utf8(known);
    return said === undefined ? undefined : [said, end + 2];
}

/** The character a numbered entity, without its `&` and `;`, names. */
function numbered(name: string): Uint8Array | undefined {
    const [, digits] = /^#[xX](.*)$/su.exec(name) ?? [];
    if (digits !== undefined) {
        return character(hex(utf8(digits)));
    }
    const [, decimal] = /^#\+?(\d+)$/u.exec(name) ?? [];
    return decimal === undefined ? undefined : character(Number(decimal));
}

/**
 * What the runs of Base64 in `text` say, read from the character `skip` of each: a run may start
 * before the secret's own does, as after a `/`, and one of four places is where that begins a byte.
 */
function fromBase64(text: Uint8Array, shortest: number, skip: number): Uint8Array {
    // A mail breaks its Base64 in lines, and a URL has signs of its own for it.
    const written = latin1(text)
        .replace(/[\r\n]/gu, '')
        .replaceAll('-', '+')
        .replaceAll('_', '/');
    const out: number[] = [];
    for (const run of written.split(/[^A-Za-z0-9+/]/u)) {
        if (run.length >= shortest && run.length >= skip) {
            append(out, fromLenientBase64(run.slice(skip)));
        }
    }
    return Uint8Array.from(out);
}

/** What the runs of hexadecimal digits in `text` say, read from the digit `skip` of each. */
function fromHex(text: Uint8Array, shortest: number, skip: number): Uint8Array {
    const out: number[] = [];
    for (const run of latin1(text).split(/[^0-9A-Fa-f]/u)) {
        if (run.length >= shortest) {
            for (let at = skip; at + 2 <= run.length; at += 2) {
                out.push(Number.parseInt(run.slice(at, at + 2), 16));
            }
        }
    }
    return Uint8Array.from(out);
}
