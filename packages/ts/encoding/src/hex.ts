// Bytes as hexadecimal digits, and read back as strictly as they are written, as the Rust crate
// `lunarlight-encoding` writes and reads them with `base16ct`.

/** Hexadecimal digits in either case, and nothing else. */
const EITHER = /^[0-9A-Fa-f]*$/u;
/** Hexadecimal digits in lower case, and nothing else. */
const LOWER = /^[0-9a-f]*$/u;

/** `bytes` as hexadecimal digits in lower case, two to a byte, as a digest is written. */
export function hex(bytes: Uint8Array): string {
    return Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('');
}

/** `bytes` as hexadecimal digits in upper case, two to a byte. */
export function hexUpper(bytes: Uint8Array): string {
    return hex(bytes).toUpperCase();
}

/** The bytes `text` writes two digits to a byte, where it is whole pairs that `digits` takes. */
function pairs(text: string, digits: RegExp): Uint8Array<ArrayBuffer> | undefined {
    if (text.length % 2 !== 0 || !digits.test(text)) {
        return undefined;
    }
    return Uint8Array.from({ length: text.length / 2 }, (_, at) =>
        Number.parseInt(text.slice(2 * at, 2 * at + 2), 16),
    );
}

/**
 * The bytes `text` writes as hexadecimal digits, two to a byte, in either case, or nothing where it
 * holds anything else: an odd digit, `0x`, a space or a separator, as `base16ct::mixed` refuses
 * them. A value read in either case has two spellings, so whatever remembers the ones it has seen
 * keeps {@link hex} of what this reads.
 */
export function fromHex(text: string): Uint8Array<ArrayBuffer> | undefined {
    return pairs(text, EITHER);
}

/**
 * The bytes `text` writes as hexadecimal digits in lower case alone, two to a byte, or nothing
 * where it holds anything else, a digit in upper case among it: where a value has one spelling.
 */
export function fromLowerHex(text: string): Uint8Array<ArrayBuffer> | undefined {
    return pairs(text, LOWER);
}

/**
 * The value of the hexadecimal digit `byte`, in either case, where it is one: one digit of an
 * escape, read where no byte may be missing or anything else.
 */
export function hexDigit(byte: number | undefined): number | undefined {
    if (byte === undefined) {
        return undefined;
    }
    if (byte >= 0x30 && byte <= 0x39) {
        return byte - 0x30;
    }
    // Only `A` to `F` and `a` to `f` fold to `a` to `f`.
    const lower = byte | 0x20;
    return lower >= 0x61 && lower <= 0x66 ? lower - 0x57 : undefined;
}
