import type { Bytes } from './text.ts';
/** Standard Base64's 64 characters, each at the place of its value (RFC 4648, section 4). */
export declare const BASE64_ALPHABET = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
/** Base64url's 64 characters, each at the place of its value (RFC 4648, section 5). */
export declare const BASE64URL_ALPHABET = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
/** `bytes` in standard Base64, padded unless told otherwise. */
export declare function base64(bytes: Uint8Array, padded?: boolean): string;
/**
 * The bytes the standard Base64 `text` holds, or nothing where it is not written exactly as an
 * encoder writes it: padded, without a space, and with no bit left over that is set. Read any
 * looser, one signature or one body has many spellings.
 */
export declare function fromBase64(text: string): Bytes | undefined;
/**
 * The bytes the Base64 `text` holds, read as leniently as a secret may be hidden in it: padded or
 * not, with bits left over, and without a last character that is not enough for a byte. A
 * character that is no Base64, the padding among them, is passed over, and counts for nothing.
 */
export declare function fromLenientBase64(text: string): Bytes;
