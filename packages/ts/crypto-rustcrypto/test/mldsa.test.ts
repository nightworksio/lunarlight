import type { Bytes } from '@nightworksio/lunarlight-shared';
import type { KeyKind } from '@nightworksio/lunarlight-crypto';
import { describe, expect, test } from 'vitest';

import { source } from '../../tools/files.ts';
import {
    fromThreeBytes,
    highBits,
    hintsOf,
    mlDsaHolds,
    mlDsaHoldsIn,
    responseOf,
} from '../src/mldsa.ts';

/**
 * Signatures of FIPS 204's own vectors (NIST's ACVP, the external, pure interface), and OpenSSL's
 * with an empty context, which the Rust adapter's tests check too.
 */
interface Case {
    readonly set: string;
    readonly from: string;
    readonly key: string;
    readonly context: string;
    readonly message: string;
    readonly signature: string;
    readonly holds: boolean;
}

const CASES = JSON.parse(
    source('crates/lunarlight-crypto-rustcrypto/fixtures/ml-dsa.json'),
) as readonly Case[];

const KINDS: Readonly<Record<string, KeyKind>> = {
    'ML-DSA-44': 'ml_dsa_44',
    'ML-DSA-65': 'ml_dsa_65',
    'ML-DSA-87': 'ml_dsa_87',
};

const bytes = (written: string): Bytes => new Uint8Array(Buffer.from(written, 'hex'));

function kindOf(set: string): KeyKind {
    const kind = KINDS[set];
    if (kind === undefined) {
        throw new TypeError(`${set} is no parameter set`);
    }
    return kind;
}

/** The signatures OpenSSL made, one of each parameter set, in the order 44, 65, 87. */
function made(): readonly Case[] {
    return CASES.filter((found) => found.from === 'openssl');
}

describe('ML-DSA', () => {
    test("every signature of FIPS 204's vectors holds where they say it does", () => {
        expect(CASES).toHaveLength(22);
        for (const found of CASES) {
            const holds = mlDsaHoldsIn(
                kindOf(found.set),
                bytes(found.key),
                bytes(found.context),
                bytes(found.message),
                bytes(found.signature),
            );
            expect([found.from, holds]).toEqual([found.from, found.holds]);
        }
    });

    test('a signature is checked with an empty context', () => {
        const empty = CASES.filter((found) => found.context === '');
        expect(empty.some((found) => found.holds)).toBe(true);
        expect(empty.some((found) => !found.holds)).toBe(true);
        for (const found of empty) {
            const [kind, key, message] = [
                kindOf(found.set),
                bytes(found.key),
                bytes(found.message),
            ];
            const signature = bytes(found.signature);
            expect([found.from, mlDsaHolds(kind, key, message, signature)]).toEqual([
                found.from,
                found.holds,
            ]);
            // In any other context, it is another message.
            expect(mlDsaHoldsIn(kind, key, Uint8Array.of(0x78), message, signature)).toBe(false);
        }
    });

    test('a key or a signature of another parameter set signed nothing', () => {
        const [ml44, ml65] = made();
        if (ml44 === undefined || ml65 === undefined) {
            throw new TypeError('one signature of each parameter set');
        }
        const message = bytes(ml44.message);
        const [key, signature] = [bytes(ml44.key), bytes(ml44.signature)];
        expect(mlDsaHolds('ml_dsa_44', key, message, signature)).toBe(true);
        expect(mlDsaHolds('ml_dsa_65', key, message, signature)).toBe(false);
        expect(mlDsaHolds('ml_dsa_44', bytes(ml65.key), message, signature)).toBe(false);
        expect(mlDsaHolds('ml_dsa_44', key, message, bytes(ml65.signature))).toBe(false);
        expect(mlDsaHolds('ed25519', key, message, signature)).toBe(false);
    });

    test('a key or a signature a byte short or a byte long signed nothing', () => {
        for (const found of made()) {
            const [kind, key, message] = [
                kindOf(found.set),
                bytes(found.key),
                bytes(found.message),
            ];
            const signature = bytes(found.signature);
            expect(mlDsaHolds(kind, key, message, signature)).toBe(true);
            expect(mlDsaHolds(kind, key.subarray(1), message, signature)).toBe(false);
            expect(mlDsaHolds(kind, Uint8Array.of(...key, 0), message, signature)).toBe(false);
            expect(mlDsaHolds(kind, key, message, signature.subarray(1))).toBe(false);
            expect(mlDsaHolds(kind, key, message, Uint8Array.of(...signature, 0))).toBe(false);
        }
    });

    test('a context of more than 255 bytes is none FIPS 204 takes', () => {
        const [found] = made();
        if (found === undefined) {
            throw new TypeError('a signature OpenSSL made');
        }
        const [key, message, signature] = [
            bytes(found.key),
            bytes(found.message),
            bytes(found.signature),
        ];
        expect(mlDsaHoldsIn('ml_dsa_44', key, new Uint8Array(256), message, signature)).toBe(false);
        // Taken, a context 256 bytes longer would be written with the same byte of length, and the
        // first bytes of the message after it would read as the rest of a context that holds.
        const signed = CASES.find(
            (one) => one.holds && one.context !== '' && one.message.length >= 2 * 256,
        );
        if (signed === undefined) {
            throw new TypeError('a signature in a context, of a message of 256 bytes or more');
        }
        const [kind, held, context, whole, sealed] = [
            kindOf(signed.set),
            bytes(signed.key),
            bytes(signed.context),
            bytes(signed.message),
            bytes(signed.signature),
        ];
        const longer = Uint8Array.of(...context, ...whole.subarray(0, 256));
        expect(mlDsaHoldsIn(kind, held, context, whole, sealed)).toBe(true);
        expect(mlDsaHoldsIn(kind, held, longer, whole.subarray(256), sealed)).toBe(false);
    });

    test('the hints are read in their one way only', () => {
        const read = (...written: number[]) =>
            hintsOf(Uint8Array.from(written), written.length - 4, 4)?.map((row) => [...row]);
        expect(read(1, 3, 0, 0, 2, 2)).toEqual([[1, 3], []]);
        expect(read(1, 3, 2, 0, 2, 3)).toEqual([[1, 3], [2]]);
        // Each row rises on its own: the next row may start below where the last one ended.
        expect(read(5, 9, 1, 0, 2, 3)).toEqual([[5, 9], [1]]);
        expect(read(1, 2, 3, 4, 2, 4)).toEqual([
            [1, 2],
            [3, 4],
        ]);
        // Places that do not rise, an end before the one ahead of it, and a place past the last.
        expect(read(3, 1, 0, 0, 2, 2)).toBeUndefined();
        expect(read(1, 1, 0, 0, 2, 2)).toBeUndefined();
        expect(read(1, 3, 0, 0, 2, 1)).toBeUndefined();
        expect(read(1, 0, 7, 0, 1, 1)).toBeUndefined();
        // An end past the most hints a signature carries, though the places it would read rise.
        expect(read(1, 2, 3, 4, 4)).toEqual([[1, 2, 3, 4]]);
        expect(read(1, 2, 3, 4, 5)).toBeUndefined();
    });

    test('a response is kept below γ1 - β either way', () => {
        // ML-DSA-44: γ1 is 2^17 and β 78; each coefficient is written as γ1 - z.
        const gamma1 = 1 << 17;
        const bound = gamma1 - 78;
        const response = (z: number) => {
            const written = new Int32Array(256).fill(gamma1);
            written[0] = gamma1 - z;
            return responseOf(written, 17, 78)?.[0];
        };
        expect(response(0)).toBe(0);
        expect(response(bound - 1)).toBe(bound - 1);
        expect(response(1 - bound)).toBe(8_380_417 + 1 - bound);
        expect(response(bound)).toBeUndefined();
        expect(response(-bound)).toBeUndefined();
    });

    test('three bytes draw a coefficient below Q, the top bit of the third dropped', () => {
        expect(fromThreeBytes(0x01, 0x02, 0x03)).toBe(0x03_02_01);
        expect(fromThreeBytes(0x00, 0xe0, 0x7f)).toBe(8_380_416);
        expect(fromThreeBytes(0x00, 0xe0, 0xff)).toBe(8_380_416);
        expect(fromThreeBytes(0x01, 0xe0, 0x7f)).toBeUndefined();
        expect(fromThreeBytes(0xff, 0xff, 0x7f)).toBeUndefined();
    });

    test('the high bits are moved by a hint as the remainder leans', () => {
        // ML-DSA-44: γ2 is (Q - 1) / 88, so there are 44 steps of 2γ2.
        const gamma2 = (8_380_417 - 1) / 88;
        const high = (r: number, hint: boolean) => highBits(r, hint, gamma2);
        expect([high(0, false), high(0, true)]).toEqual([0, 43]);
        expect([high(1, false), high(1, true)]).toEqual([0, 1]);
        // A remainder of γ2 is the last one of its step, and one more the first of the next.
        expect([high(gamma2, false), high(gamma2, true)]).toEqual([0, 1]);
        expect([high(gamma2 + 1, false), high(gamma2 + 1, true)]).toEqual([1, 0]);
        expect([
            high(43 * 2 * gamma2 + gamma2, false),
            high(43 * 2 * gamma2 + gamma2, true),
        ]).toEqual([43, 0]);
        // The step that would reach Q - 1 is taken as zero.
        expect([high(8_380_416, false), high(8_380_416, true)]).toEqual([0, 43]);
        expect([high(8_380_417 - gamma2, false), high(8_380_417 - gamma2, true)]).toEqual([0, 43]);
        // ML-DSA-65 and -87: γ2 is (Q - 1) / 32, so there are 16 steps.
        const wider = (8_380_417 - 1) / 32;
        expect([highBits(8_380_416, true, wider), highBits(1, true, wider)]).toEqual([15, 1]);
        expect(highBits(3 * wider, false, wider)).toBe(1);
    });
});
