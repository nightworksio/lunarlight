// How bytes are written as text, and read back as strictly as they were written.

/** Bytes that WebCrypto takes, which never are memory another thread can change. */
export type Bytes = Uint8Array<ArrayBuffer>;

const encoder = new TextEncoder();

export function utf8(text: string): Bytes {
    return encoder.encode(text);
}

/** The JSON `bytes` hold, or nothing where they hold none. */
export function json(bytes: Uint8Array | undefined): unknown {
    try {
        // Without `ignoreBOM` a mark in front is dropped, and the text is another.
        const decoder = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true });
        return JSON.parse(decoder.decode(bytes));
    } catch {
        return undefined;
    }
}

export function hex(bytes: Uint8Array): string {
    return Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('');
}

export function unhex(written: string): Bytes | undefined {
    if (written.length % 2 !== 0 || /[^0-9a-fA-F]/.test(written)) {
        return undefined;
    }
    return Uint8Array.from({ length: written.length / 2 }, (_, at) =>
        Number.parseInt(written.slice(2 * at, 2 * at + 2), 16),
    );
}

/** The bytes of padded, standard base64. */
export function unbase64(written: string): Bytes | undefined {
    try {
        const binary = atob(written);
        // `atob` also takes spaces, no padding and bits that mean nothing, and then one
        // signature has many spellings. Only one of them is what it is written as.
        return btoa(binary) === written
            ? Uint8Array.from(binary, (character) => character.charCodeAt(0))
            : undefined;
    } catch {
        return undefined;
    }
}

/** The bytes of base64 for a URL, without padding, as tokens and their keys write it. */
export function unbase64url(written: string | undefined): Bytes | undefined {
    if (written === undefined || /[+/=]/.test(written)) {
        return undefined;
    }
    const standard = written.replaceAll('-', '+').replaceAll('_', '/');
    return unbase64(standard.padEnd(Math.ceil(standard.length / 4) * 4, '='));
}

export function joined(parts: readonly Uint8Array[]): Bytes {
    const all = new Uint8Array(parts.reduce((length, part) => length + part.length, 0));
    let at = 0;
    for (const part of parts) {
        all.set(part, at);
        at += part.length;
    }
    return all;
}

/** What is before and after the first `separator` in `written`, if it has one. */
export function cut(written: string, separator: string): [string, string] | undefined {
    const at = written.indexOf(separator);
    return at < 0 ? undefined : [written.slice(0, at), written.slice(at + separator.length)];
}
