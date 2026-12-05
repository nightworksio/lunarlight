// Text as bytes, which is how every implementation reads it: a length, a class and half a
// character then mean the same in each of them.

/** Whether a byte is one of some. What is past an end of a text is none of any. */
export type Like = (byte: number | undefined) => boolean;

const encoder = new TextEncoder();
// Without `ignoreBOM` a mark in front is dropped, and the text is another.
const decoder = new TextDecoder('utf-8', { ignoreBOM: true });

export function utf8(text: string): Uint8Array {
    return encoder.encode(text);
}

/** The text `bytes` are, with a replacement character for what is none. */
export function text(bytes: Uint8Array): string {
    return decoder.decode(bytes);
}

export function anyOf(characters: string): Like {
    const bytes = utf8(characters);
    return members((byte) => bytes.includes(byte));
}

export function noneOf(characters: string): Like {
    const bytes = utf8(characters);
    return members((byte) => !bytes.includes(byte));
}

/** The bytes that are `like` that, looked up and not asked again. */
export function members(like: (byte: number) => boolean): Like {
    const table = Uint8Array.from({ length: 256 }, (_, byte) => Number(like(byte)));
    return (byte) => table[byte ?? 256] === 1;
}

/** Whether `characters`, which are ASCII, are in `text` at `at`. */
export function has(text: Uint8Array, characters: string, at: number): boolean {
    for (let index = 0; index < characters.length; index++) {
        if (text[at + index] !== characters.codePointAt(index)) {
            return false;
        }
    }
    return true;
}

/** `text` in lower case, of ASCII alone: the Kelvin sign is no `k`. */
export function lower(text: string): string {
    return text.replace(/[A-Z]/g, (capitals) => capitals.toLowerCase());
}

export function joined(parts: readonly Uint8Array[]): Uint8Array {
    const all = new Uint8Array(parts.reduce((length, part) => length + part.length, 0));
    let at = 0;
    for (const part of parts) {
        all.set(part, at);
        at += part.length;
    }
    return all;
}
