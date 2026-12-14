// Bytes as hexadecimal digits, and read back as strictly as they are written, as the Rust crates
// write and read them with `base16ct`: the one reader of hexadecimal every package calls, so that
// no two of them can come to refuse different texts.

import type { Bytes } from './text.ts';

/** `bytes` as hexadecimal digits in lower case, two to a byte, as a digest is written. */
export function hex(bytes: Uint8Array): string {
    return Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('');
}

/**
 * The bytes `text` writes as hexadecimal digits, two to a byte, in either case, or nothing where it
 * holds anything else: an odd digit, `0x`, a space or a separator, as `base16ct::mixed` refuses
 * them. A value read in either case has two spellings, so whatever remembers the ones it has seen
 * keeps {@link hex} of what this reads.
 */
export function fromHex(text: string): Bytes | undefined {
    if (text.length % 2 !== 0 || !/^[0-9A-Fa-f]*$/u.test(text)) {
        return undefined;
    }
    return Uint8Array.from({ length: text.length / 2 }, (_, at) =>
        Number.parseInt(text.slice(2 * at, 2 * at + 2), 16),
    );
}
