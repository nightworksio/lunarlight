// The way a cassette reads bytes that is its own: the encoding of a form.

import { lossy, utf8 } from '@nightworksio/lunarlight-bytes';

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
function append(out: number[], bytes: Uint8Array): void {
    for (const byte of bytes) {
        out.push(byte);
    }
}
