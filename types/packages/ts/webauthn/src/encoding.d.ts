import { type Algorithm, type CoseKey } from '../../crypto/src/index.ts';
import { type Kind } from './error.ts';
/**
 * The AAGUID the text of a UUID in lower case writes: the one spelling `bytes`' `uuidText` writes
 * it in, so that no AAGUID is kept as two texts.
 */
export declare function fromUuid(text: string): Uint8Array<ArrayBuffer> | undefined;
/** The bytes `value` writes in base64url without padding, where it is a text that does. */
export declare function decoded(value: unknown): Uint8Array<ArrayBuffer> | undefined;
/**
 * The `fewest` to `most` bytes `value` writes in base64url without padding, or a refusal of `kind`
 * where it is no text that writes them.
 */
export declare function bytesOf(value: unknown, kind: Kind, fewest?: number, most?: number): Uint8Array<ArrayBuffer>;
/** The passkey's key `bytes` hold in its COSE form, read, or `public_key` thrown with the key's refusal. */
export declare function coseKey(bytes: Uint8Array<ArrayBuffer>): CoseKey;
/** The least and the most an `i64` holds, which the Rust crate reads a signed integer as. */
export declare const I64: readonly [bigint, bigint];
/** The least and the most a `u64` holds, which the Rust crate reads an unsigned integer as. */
export declare const U64: readonly [bigint, bigint];
/**
 * `value` as an integer from `least` to `most`, where it is one: a `bigint`, as a JSON number written
 * as an integer is read exact, so that `1.0`, `1e3` and `-0` are none, as serde_json reads them.
 */
export declare function integer(value: unknown, [least, most]: readonly [bigint, bigint]): bigint | undefined;
/**
 * The algorithm the COSE number `number` names, where it names one: a number past 2⁵³ rounds to
 * another as large, which names none, as the exact one does.
 */
export declare function coseAlgorithm(number: bigint): Algorithm | undefined;
