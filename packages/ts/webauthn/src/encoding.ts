// What the JSON and the CBOR a browser and an authenticator write hold, read as the Rust crate
// reads it: bytes in base64url, an AAGUID as the text of a UUID in lower case, an integer, a COSE
// algorithm and a passkey's key.

import { LEAST_I64, MOST_I64, MOST_U64 } from '@nightworksio/lunarlight-shared';
import {
    type Algorithm,
    type CoseKey,
    KeyError,
    PublicKey,
    fromCose,
} from '@nightworksio/lunarlight-crypto';
import { uuidBytes, uuidText } from '@nightworksio/lunarlight-http';

import { type Kind, WebAuthnError, refuse } from './error.ts';
import { fromBase64url } from '@nightworksio/lunarlight-encoding';

/**
 * The AAGUID the text of a UUID in lower case writes: the one spelling `http`'s `uuidText` writes
 * it in, so that no AAGUID is kept as two texts.
 */
export function fromUuid(text: string): Uint8Array<ArrayBuffer> | undefined {
    const bytes = uuidBytes(text);
    return bytes !== undefined && uuidText(bytes) === text ? bytes : undefined;
}

/** The bytes `value` writes in base64url without padding, where it is a text that does. */
export function decoded(value: unknown): Uint8Array<ArrayBuffer> | undefined {
    return typeof value === 'string' ? fromBase64url(value) : undefined;
}

/**
 * The `fewest` to `most` bytes `value` writes in base64url without padding, or a refusal of `kind`
 * where it is no text that writes them.
 */
export function bytesOf(
    value: unknown,
    kind: Kind,
    fewest = 0,
    most: number = Number.POSITIVE_INFINITY,
): Uint8Array<ArrayBuffer> {
    const bytes = decoded(value) ?? refuse(kind);
    return bytes.length < fewest || bytes.length > most ? refuse(kind) : bytes;
}

/** The passkey's key `bytes` hold in its COSE form, read, or `public_key` thrown with the key's refusal. */
export function coseKey(bytes: Uint8Array<ArrayBuffer>): CoseKey {
    try {
        return PublicKey.fromCose(bytes);
    } catch (error) {
        throw error instanceof KeyError ? new WebAuthnError('public_key', error) : error;
    }
}

/** The least and the most an `i64` holds, which the Rust crate reads a signed integer as. */
export const I64: readonly [bigint, bigint] = [LEAST_I64, MOST_I64];

/** The least and the most a `u64` holds, which the Rust crate reads an unsigned integer as. */
export const U64: readonly [bigint, bigint] = [0n, MOST_U64];

/**
 * `value` as an integer from `least` to `most`, where it is one: a `bigint`, as a JSON number written
 * as an integer is read exact, so that `1.0`, `1e3` and `-0` are none, as serde_json reads them.
 */
export function integer(
    value: unknown,
    [least, most]: readonly [bigint, bigint],
): bigint | undefined {
    return typeof value === 'bigint' && value >= least && value <= most ? value : undefined;
}

/**
 * The algorithm the COSE number `number` names, where it names one: a number past 2⁵³ rounds to
 * another as large, which names none, as the exact one does.
 */
export function coseAlgorithm(number: bigint): Algorithm | undefined {
    return fromCose(Number(number));
}
