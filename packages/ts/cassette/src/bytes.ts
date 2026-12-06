// The ways a cassette writes bytes that are its own: the encoding of a form, and a hexadecimal digit.

import { lossy, utf8 } from '@nightworksio/lunarlight-bytes';

/** Whether `byte` is written as itself in a form. */
function plain(byte: number): boolean {
    return (
        (byte >= 0x30 && byte <= 0x39) ||
        (byte >= 0x41 && byte <= 0x5a) ||
        (byte >= 0x61 && byte <= 0x7a) ||
        byte === 0x2a ||
        byte === 0x2d ||
        byte === 0x2e ||
        byte === 0x5f
    );
}

/** `text` as a form writes a value: a space as `+`, and every other byte that is no letter as `%2F`. */
export function formEncoded(text: string): string {
    let written = '';
    for (const byte of utf8(text)) {
        written +=
            byte === 0x20
                ? '+'
                : plain(byte)
                  ? String.fromCharCode(byte)
                  : `%${byte.toString(16).toUpperCase().padStart(2, '0')}`;
    }
    return written;
}

/** The pairs of the query or the form `text`, decoded, with what is no UTF-8 as U+FFFD. */
export function formPairs(text: string): [string, string][] {
    return text
        .split('&')
        .filter((pair) => pair !== '')
        .map((pair) => {
            const at = pair.indexOf('=');
            const [name, value] = at < 0 ? [pair, ''] : [pair.slice(0, at), pair.slice(at + 1)];
            return [formDecoded(name), formDecoded(value)];
        });
}

/** `text` with `+` as a space and each `%2F` as its byte. */
function formDecoded(text: string): string {
    const out: number[] = [];
    for (const [token] of text.replaceAll('+', ' ').matchAll(/%[0-9A-Fa-f]{2}|[^%]+|%/gu)) {
        if (token.length === 3 && token.startsWith('%')) {
            out.push(Number.parseInt(token.slice(1), 16));
        } else {
            append(out, utf8(token));
        }
    }
    return lossy(Uint8Array.from(out));
}

/**
 * `out` with `bytes` after what it holds. One at a time, since spreading a run as long as a body
 * into one call takes more arguments than a call can.
 */
export function append(out: number[], bytes: Uint8Array): void {
    for (const byte of bytes) {
        out.push(byte);
    }
}

/** The value of the hexadecimal digit `byte`, or nothing where it is none. */
export function hexValue(byte: number): number | undefined {
    const value = Number.parseInt(String.fromCharCode(byte), 16);
    return Number.isNaN(value) ? undefined : value;
}
