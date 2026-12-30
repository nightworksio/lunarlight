import { type Bytes } from '@nightworksio/lunarlight-shared';
import { fromBase64 } from '@nightworksio/lunarlight-encoding';
import {
    CryptoError,
    Ed25519Pkcs8,
    PrivateKey,
    PublicKey,
    ed25519Weak,
    fromBase64url,
} from '@nightworksio/lunarlight-crypto';
import { SecretBytes } from '@nightworksio/lunarlight-secret';
import { describe, expect, test, vi } from 'vitest';

import { ed25519Signed, ed25519Verifies, publicOf, sign } from '../src/index.ts';

/** An Ed25519 key as PKCS#8, version 0. */
const PKCS8 = 'MC4CAQAwBQYDK2VwBCIEINTuctv5E1hK1bbY8fdp+K06/nwoy/HU++CXqI9EdVhC';
/** The same key of RFC 8410, section 10.3, version 1, with an attribute and its public key last. */
const V2 =
    'MHICAQEwBQYDK2VwBCIEINTuctv5E1hK1bbY8fdp+K06/nwoy/HU++CXqI9EdVhCoB8wHQYKKoZIhvcNAQkJFDEPDA1DdXJkbGUgQ2hhaXJzgSEAGb9ECWmEzf6FQbrBZ9w7lshQhqowtrbLDFw4rXAxZuE=';

const bytes = (...values: number[]): Bytes => Uint8Array.from(values);
const decoded = (text: string): Bytes => fromBase64(text) ?? new Uint8Array();

describe('Ed25519', () => {
    test('a key made from a Buffer signs again and again, and leaves the Buffer as it was', async () => {
        // `slice` of a Node Buffer is a view of its memory, so a key that took one by `slice` would
        // be wiped with the seed after its first signature, and the caller's Buffer with it.
        const given = Buffer.from(decoded(PKCS8));
        const key = PrivateKey.fromPkcs8(SecretBytes.of(given));
        const message = new TextEncoder().encode('the message');
        const pair = await crypto.subtle.importKey('pkcs8', decoded(PKCS8), 'Ed25519', true, [
            'sign',
        ]);
        const x = String(((await crypto.subtle.exportKey('jwk', pair)) as { x?: string }).x);
        const public_ = PublicKey.ed25519(fromBase64url(x) ?? new Uint8Array());
        for (let round = 0; round < 2; round += 1) {
            const signature = (await ed25519Signed(key, message)) ?? new Uint8Array();
            expect(await ed25519Verifies(public_, message, signature)).toBe(true);
        }
        expect(new Uint8Array(given)).toEqual(decoded(PKCS8));
    });

    test('the key as it was read, the seed, and the PKCS#8 it is written into, are wiped once it has signed', async () => {
        const importKey = vi.spyOn(crypto.subtle, 'importKey');
        const key = PrivateKey.fromPkcs8(SecretBytes.of(decoded(PKCS8)));
        const read = vi.spyOn(PrivateKey.prototype, 'exposePkcs8');
        const exposed = vi.spyOn(Ed25519Pkcs8.prototype, 'exposeSeed');
        expect(await ed25519Signed(key, new TextEncoder().encode('the message'))).toHaveLength(64);
        const written = importKey.mock.calls.map(([, data]) => new Uint8Array(data as Bytes));
        importKey.mockRestore();
        expect(written).toEqual([new Uint8Array(decoded(PKCS8).length)]);
        expect(read.mock.results.map(({ value }) => value as unknown)).toEqual([
            new Uint8Array(decoded(PKCS8).length),
        ]);
        read.mockRestore();
        expect(exposed.mock.results.map(({ value }) => value as unknown)).toEqual([
            new Uint8Array(32),
        ]);
        exposed.mockRestore();
    });

    test('a key that carries its own public key signs, and one that carries another is refused', async () => {
        const message = new TextEncoder().encode('the message');
        const alone = PrivateKey.fromPkcs8(SecretBytes.of(decoded(PKCS8)));
        const own = PrivateKey.fromPkcs8(SecretBytes.of(decoded(V2)));
        const half = await publicOf(own);
        expect(half.equals(await publicOf(alone))).toBe(true);
        const signature = await sign('Ed25519', own, message);
        expect(await ed25519Verifies(half, message, signature)).toBe(true);

        const other = decoded(V2);
        other.fill(9, other.length - 32);
        const mismatched = PrivateKey.fromPkcs8(new SecretBytes(other, 'APP_KEY'));
        for (const answer of [publicOf(mismatched), sign('Ed25519', mismatched, message)]) {
            const error: unknown = await answer.catch((thrown: unknown) => thrown);
            expect(error).toBeInstanceOf(CryptoError);
            expect([(error as CryptoError).kind, (error as CryptoError).secretName]).toEqual([
                'refused',
                'APP_KEY',
            ]);
        }
        // A key the crypto package reads and its PKCS#8 reader refuses, its public key written
        // with bits unused, is refused too.
        const unused = decoded(V2);
        unused[unused.length - 33] = 1;
        const odd = PrivateKey.fromPkcs8(SecretBytes.of(unused));
        await expect(publicOf(odd)).rejects.toBeInstanceOf(CryptoError);
        expect(await ed25519Signed(odd, message)).toBeUndefined();
    });

    test('signs and verifies strictly', async () => {
        const key = PrivateKey.fromPkcs8(SecretBytes.of(decoded(PKCS8)));
        const message = new TextEncoder().encode('the message');
        const signature = (await ed25519Signed(key, message)) ?? new Uint8Array();
        const pair = await crypto.subtle.importKey('pkcs8', decoded(PKCS8), 'Ed25519', true, [
            'sign',
        ]);
        const x = String(((await crypto.subtle.exportKey('jwk', pair)) as { x?: string }).x);
        const public_ = PublicKey.ed25519(fromBase64url(x) ?? new Uint8Array());
        expect(await ed25519Verifies(public_, message, signature)).toBe(true);
        expect(await ed25519Verifies(public_, new TextEncoder().encode('another'), signature)).toBe(
            false,
        );
        expect(await ed25519Verifies(public_, message, signature.subarray(1))).toBe(false);
        expect(await ed25519Verifies(PublicKey.rsa(bytes(1), bytes(1)), message, signature)).toBe(
            false,
        );

        // The identity, which every signature of the identity's scalar fits.
        const identity = Uint8Array.from([1, ...new Uint8Array(31)]);
        expect(ed25519Weak(identity)).toBe(true);
        expect(ed25519Weak(Uint8Array.from([1, ...new Uint8Array(30), 0x80]))).toBe(true);
        expect(ed25519Weak(fromBase64url(x) ?? new Uint8Array())).toBe(false);
        expect(ed25519Weak(Uint8Array.from([...identity, 0]))).toBe(false);
        expect(
            await ed25519Verifies(
                PublicKey.ed25519(identity),
                message,
                Uint8Array.from([...identity, ...new Uint8Array(32)]),
            ),
        ).toBe(false);
        expect(
            await ed25519Verifies(
                public_,
                message,
                Uint8Array.from([...identity, ...signature.subarray(32)]),
            ),
        ).toBe(false);
    });

    test('signs nothing with a key of another kind', async () => {
        const ec = await crypto.subtle.generateKey({ name: 'ECDSA', namedCurve: 'P-256' }, true, [
            'sign',
        ]);
        const pkcs8 = new Uint8Array(await crypto.subtle.exportKey('pkcs8', ec.privateKey));
        const message = new TextEncoder().encode('the message');
        expect(
            await ed25519Signed(PrivateKey.fromPkcs8(SecretBytes.of(pkcs8)), message),
        ).toBeUndefined();
    });

    test('signs with a key of version 1 as with one of version 0', async () => {
        const der = decoded(PKCS8);
        // Version 1, which carries the public key after the seed.
        const own = decoded(V2).subarray(-32);
        const v1 = bytes(0x30, 0x51, 0x02, 0x01, 0x01, ...der.subarray(5), 0x81, 0x21, 0, ...own);
        const message = new TextEncoder().encode('the message');
        const one = await ed25519Signed(PrivateKey.fromPkcs8(SecretBytes.of(v1)), message);
        expect(one).toEqual(
            await ed25519Signed(PrivateKey.fromPkcs8(SecretBytes.of(der)), message),
        );
        // One whose public key is no 32 bytes is no key the crypto package's reader reads.
        const empty = bytes(0x30, 0x31, 0x02, 0x01, 0x01, ...der.subarray(5), 0x81, 0x01, 0x00);
        expect(
            await ed25519Signed(PrivateKey.fromPkcs8(SecretBytes.of(empty)), message),
        ).toBeUndefined();
    });

    test('verifies to nothing where the runtime refuses the key', async () => {
        // A point that is not on the curve, which some runtimes refuse to import.
        const notAPoint = Uint8Array.from([2, ...new Uint8Array(31)]);
        const message = new TextEncoder().encode('m');
        expect(
            await ed25519Verifies(PublicKey.ed25519(notAPoint), message, new Uint8Array(64)),
        ).toBe(false);
        // Node imports it and finds that nothing verifies; a runtime that refuses it is the same.
        const refusing = vi
            .spyOn(crypto.subtle, 'importKey')
            .mockRejectedValueOnce(new DOMException('no point', 'DataError'));
        const signature = new Uint8Array(64).fill(5);
        expect(await ed25519Verifies(PublicKey.ed25519(notAPoint), message, signature)).toBe(false);
        expect(refusing).toHaveBeenCalledOnce();
        refusing.mockRestore();
    });
});
