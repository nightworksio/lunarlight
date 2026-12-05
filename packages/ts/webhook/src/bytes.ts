// How bytes are written as text, and read back as strictly as they were written.

/** Bytes that WebCrypto takes, which never are memory another thread can change. */
export type Bytes = Uint8Array<ArrayBuffer>;

const encoder = new TextEncoder();

export function utf8(text: string): Bytes {
    return encoder.encode(text);
}

/** The most lists and objects that one may be within, as the Rust implementation reads JSON. */
const DEEPEST = 127;

/** Half of a character, which the other half does not follow or precede. */
const HALF = /[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/;

/**
 * The JSON `bytes` hold, or nothing where they hold none.
 *
 * What the Rust implementation refuses is refused here too, where `JSON.parse` would take it: a
 * value deeper than {@link DEEPEST}, half a character, and a number past the largest there is.
 */
export function json(bytes: Uint8Array | undefined): unknown {
    try {
        // Without `ignoreBOM` a mark in front is dropped, and the text is another.
        const decoder = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true });
        const text = decoder.decode(bytes);
        return tooDeep(text)
            ? undefined
            : JSON.parse(text, (name, value: unknown) => {
                  if (
                      HALF.test(name) ||
                      (typeof value === 'string' && HALF.test(value)) ||
                      value === Infinity ||
                      value === -Infinity
                  ) {
                      // Stryker disable next-line StringLiteral: the error is caught below and its message is not read.
                      throw new RangeError('not JSON as the Rust implementation reads it');
                  }
                  return value;
              });
    } catch {
        return undefined;
    }
}

/** Whether `text` has a list or an object deeper than {@link DEEPEST}, outside of its strings. */
function tooDeep(text: string): boolean {
    let depth = 0;
    let within = false;
    let escaped = false;
    for (const character of text) {
        if (within) {
            // An escaped character is passed over, so an escaped quote ends nothing.
            within = escaped || character !== '"';
            escaped = !escaped && character === '\\';
        } else if (character === '"') {
            within = true;
        } else if (character === '[' || character === '{') {
            depth++;
            if (depth > DEEPEST) {
                return true;
            }
        } else if (character === ']' || character === '}') {
            depth--;
        }
    }
    return false;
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
            ? Uint8Array.from(binary, (character) => Number(character.codePointAt(0)))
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
