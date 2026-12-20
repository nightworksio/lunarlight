import { type Bytes } from '../../bytes/src/index.ts';
/** `bytes` in base64url without padding. */
export declare function base64url(bytes: Uint8Array): string;
/**
 * The bytes `text` writes, or nothing where it is not base64url without padding as an encoder
 * writes it: no other character, no length a byte cannot end at, and no bit left over set. A token
 * or a key with two spellings is two to whatever remembers the ones it has seen.
 */
export declare function fromBase64url(text: string): Bytes | undefined;
/**
 * The bytes `text` writes in base64url without padding, written at the start of `into`, and how
 * many there are, as the Rust crate's `decode_base64url_into` reads them: `undefined` where
 * {@link fromBase64url} reads nothing, or where the bytes do not fit. A buffer of exactly their
 * length is enough. Where the answer is `undefined`, `into` may hold part of the bytes, so nothing
 * is read from it then.
 */
export declare function fromBase64urlInto(text: string, into: Uint8Array): number | undefined;
