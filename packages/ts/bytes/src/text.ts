/**
 * Bytes in memory of their own, which is what WebCrypto takes: never memory another thread can
 * change.
 */
export type Bytes = Uint8Array<ArrayBuffer>;

const ENCODER = new TextEncoder();
// Without `ignoreBOM` a mark in front is dropped, and the text is another.
const STRICT = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true });
const LOSSY = new TextDecoder('utf-8', { ignoreBOM: true });

/** `text` as UTF-8. Half a character is written as U+FFFD, which is what a string of Rust holds. */
export function utf8(text: string): Bytes {
    return ENCODER.encode(text);
}

/** The text `bytes` are, or nothing where they are no UTF-8. */
export function textOf(bytes: Uint8Array): string | undefined {
    try {
        return STRICT.decode(bytes);
    } catch {
        return undefined;
    }
}

/** The text `bytes` are, with U+FFFD for what is no UTF-8, as Rust's lossy reading has it. */
export function lossy(bytes: Uint8Array): string {
    return LOSSY.decode(bytes);
}

/** `parts` one after another, as one run of bytes. */
export function joined(parts: readonly Uint8Array[]): Bytes {
    const all = new Uint8Array(parts.reduce((length, part) => length + part.length, 0));
    let at = 0;
    for (const part of parts) {
        all.set(part, at);
        at += part.length;
    }
    return all;
}

/** Whether `one` and `other` hold the same bytes. Not for a secret: it stops where they differ. */
export function same(one: Uint8Array, other: Uint8Array): boolean {
    return one.length === other.length && one.every((byte, at) => byte === other[at]);
}

/**
 * `text` with each ASCII capital as its small letter, and every other character as it is: the
 * Kelvin sign is no `k`.
 */
export function lower(text: string): string {
    return text.replace(/[A-Z]/g, (capital) => String.fromCharCode(capital.charCodeAt(0) + 32));
}
