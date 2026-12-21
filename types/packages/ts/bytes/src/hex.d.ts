import type { Bytes } from './text.ts';
/** `bytes` as hexadecimal digits in lower case, two to a byte, as a digest is written. */
export declare function hex(bytes: Uint8Array): string;
/**
 * The bytes `text` writes as hexadecimal digits, two to a byte, in either case, or nothing where it
 * holds anything else: an odd digit, `0x`, a space or a separator, as `base16ct::mixed` refuses
 * them. A value read in either case has two spellings, so whatever remembers the ones it has seen
 * keeps {@link hex} of what this reads.
 */
export declare function fromHex(text: string): Bytes | undefined;
/**
 * Whether every character of `text` is a hexadecimal digit in lower case, as {@link hex} writes
 * them, a digest's and a commit's names are written and W3C Trace Context writes a `traceparent`'s
 * fields: where a value has one spelling, a digit in upper case is another value's, or none. An
 * empty text is, as it holds no other; a caller that wants a length asks for it beside.
 */
export declare function isLowerHex(text: string): boolean;
