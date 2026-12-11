// An AAGUID written as the text of a UUID, in lower case, and an integer and a COSE algorithm read
// as the Rust crate reads them.

import { hex } from '@nightworksio/lunarlight-bytes';
import { type Algorithm, fromCose } from '@nightworksio/lunarlight-crypto';

/** Where the text of a UUID has its hyphens. */
const UUID = /^([0-9a-f]{8})-([0-9a-f]{4})-([0-9a-f]{4})-([0-9a-f]{4})-([0-9a-f]{12})$/u;

/** The AAGUID `bytes` as the text of a UUID, in lower case. */
export function uuid(bytes: Uint8Array): string {
    const digits = hex(bytes);
    return `${digits.slice(0, 8)}-${digits.slice(8, 12)}-${digits.slice(12, 16)}-${digits.slice(16, 20)}-${digits.slice(20)}`;
}

/** The AAGUID the text of a UUID in lower case writes, or nothing where it is not one. */
export function fromUuid(text: string): Uint8Array<ArrayBuffer> | undefined {
    const parts = UUID.exec(text);
    if (parts === null) {
        return undefined;
    }
    const digits = parts.slice(1).join('');
    return Uint8Array.from({ length: 16 }, (_, at) =>
        Number.parseInt(digits.slice(at * 2, at * 2 + 2), 16),
    );
}

/** The least and the most an `i64` holds, which the Rust crate reads a signed integer as. */
export const I64: readonly [bigint, bigint] = [-(2n ** 63n), 2n ** 63n - 1n];

/** The least and the most a `u64` holds, which the Rust crate reads an unsigned integer as. */
export const U64: readonly [bigint, bigint] = [0n, 2n ** 64n - 1n];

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
 * The algorithm the COSE number `number` names, where it names one: read exact, so that a number
 * past 2⁵³ names none, where a `number` would round it to one.
 */
export function coseAlgorithm(number: bigint): Algorithm | undefined {
    return number >= BigInt(Number.MIN_SAFE_INTEGER) && number <= BigInt(Number.MAX_SAFE_INTEGER)
        ? fromCose(Number(number))
        : undefined;
}
