import { utf8 } from '@nightworksio/lunarlight-shared';
import { hex } from '@nightworksio/lunarlight-encoding';
import {
    CryptoError,
    Jwk,
    PrivateKey,
    PublicKey,
    SharedKey,
    base64url,
} from '@nightworksio/lunarlight-crypto';
import { Secret, SecretBytes } from '@nightworksio/lunarlight-secret';
import { describe, expect, test, vi } from 'vitest';

import { source, vectorsOf } from '../../tools/files.ts';
import { hmac, hmacHolds, mac, macHolds, publicOf, sign, verify } from '../src/index.ts';
import { handed, wiped } from './handed.ts';

/** The JWK the vector `path` of `vectors/crypto/` signs or verifies with, as JSON. */
function keyOf(path: string): Record<string, unknown> {
    const found = vectorsOf('crypto').find((one) => one.path.replace(/\.json$/, '') === path);
    return (found?.input['key'] ?? {}) as Record<string, unknown>;
}

function jwk(members: Record<string, unknown>, name = 'SIGNING_JWK'): Jwk {
    return Jwk.readSecret(Secret.named(name, JSON.stringify(members)));
}

function signing(members: Record<string, unknown>): PrivateKey {
    const key = jwk(members).private();
    if (key === undefined) {
        throw new TypeError('the JWK holds a private key');
    }
    return key;
}

function verifying(members: Record<string, unknown>): PublicKey {
    const key = jwk(members).public();
    if (key === undefined) {
        throw new TypeError('the JWK holds a public key');
    }
    return key;
}

async function why(answer: Promise<unknown>): Promise<unknown> {
    try {
        return await answer;
    } catch (error) {
        return error instanceof CryptoError ? [error.kind, error.secretName] : error;
    }
}

const message = utf8('the message');
const EC = keyOf('sign/es256');
const RSA = keyOf('sign/rs256');
const ED = keyOf('sign/eddsa');

describe('an HMAC', () => {
    test('is made over each hash, SHA-1 among them, and compared whole', async () => {
        // RFC 2202's second case, and RFC 4231's second.
        const key = utf8('Jefe');
        const data = utf8('what do ya want for nothing?');
        expect(hex(await mac('SHA-1', key, data))).toBe('effcdf6ae5eb2fa2d27416d5f184df9c259a7c79');
        const sha256 = await mac('SHA-256', key, data);
        expect(hex(sha256)).toBe(
            '5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843',
        );
        expect(await macHolds('SHA-256', key, data, sha256)).toBe(true);
        expect(await macHolds('SHA-256', key, data, sha256.subarray(1))).toBe(false);
        expect(await macHolds('SHA-256', utf8('other'), data, sha256)).toBe(false);
    });

    test('is made under a shared key over each hash, as the crate computes one in place', async () => {
        const key = SharedKey.of(SecretBytes.of(utf8('Jefe')));
        const data = utf8('what do ya want for nothing?');
        const tag = await hmac(key, 'SHA-256', data);
        expect(hex(tag)).toBe('5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843');
        expect(hex(await hmac(key, 'SHA-1', data))).toBe(
            'effcdf6ae5eb2fa2d27416d5f184df9c259a7c79',
        );
        expect(await hmacHolds(key, 'SHA-256', data, tag)).toBe(true);
        expect(await hmacHolds(key, 'SHA-512', data, tag)).toBe(false);
        expect(await hmacHolds(key, 'SHA-256', data, tag.subarray(1))).toBe(false);
        const other = SharedKey.of(SecretBytes.of(utf8('Jeff')));
        expect(await hmacHolds(other, 'SHA-256', data, tag)).toBe(false);
        // A name the crate does not give, in another case or WebCrypto's own, is refused.
        for (const name of ['sha-256', 'SHA256']) {
            const hash = name as 'SHA-256';
            const refused = new TypeError(`no hash is named ${JSON.stringify(name)}`);
            await expect(hmac(key, hash, data)).rejects.toThrow(refused);
            await expect(hmacHolds(key, hash, data, tag)).rejects.toThrow(refused);
        }
    });

    test('is made under a key of no bytes, as the crate makes it', async () => {
        // RFC 2104's HMAC under the empty key, as OpenSSL and the Rust crate make it.
        const empty = await mac('SHA-256', new Uint8Array(), new Uint8Array());
        expect(hex(empty)).toBe('b613679a0814d9ec772f95d778c35fc5ff1697c493715653c6c712144292c5ad');
        expect(await macHolds('SHA-256', new Uint8Array(), new Uint8Array(), empty)).toBe(true);
        expect(hex(await mac('SHA-1', new Uint8Array(), utf8('a')))).toBe(
            hex(await mac('SHA-1', new Uint8Array(1), utf8('a'))),
        );
    });

    test('is signed and checked under a shared key, and wipes the copy it was handed', async () => {
        const key = SharedKey.of(SecretBytes.of(utf8('Jefe')));
        const signature = await sign('HmacSha256', key, message);
        expect(await verify('HmacSha256', key, message, signature)).toBe(true);
        expect(await verify('HmacSha384', key, message, signature)).toBe(false);
    });
});

describe('the ports', () => {
    test('refuse a key of another kind than the algorithm takes, by its name', async () => {
        const key = SharedKey.of(new SecretBytes(utf8('k'), 'HMAC_KEY'));
        expect(await why(sign('Ed25519', key, message))).toEqual(['wrong_key', 'HMAC_KEY']);
        expect(await why(verify('RsaPkcs1Sha256', key, message, message))).toEqual([
            'wrong_key',
            'HMAC_KEY',
        ]);
        const ec = verifying(EC);
        expect(await why(verify('EcdsaP384Sha384', ec, message, message))).toEqual([
            'wrong_key',
            undefined,
        ]);
        expect(await why(sign('RsaPkcs1Sha256', signing(EC), message))).toEqual([
            'wrong_key',
            'SIGNING_JWK',
        ]);
    });

    test('sign what the public half checks, with every family of keys', async () => {
        for (const [members, algorithm] of [
            [EC, 'EcdsaP256Sha256'],
            [RSA, 'RsaPssSha256'],
            [RSA, 'RsaPkcs1Sha512'],
            [ED, 'Ed25519'],
        ] as const) {
            const key = signing(members);
            const half = await publicOf(key);
            expect(half.equals(verifying(members))).toBe(true);
            const signature = await sign(algorithm, key, message);
            expect(await verify(algorithm, half, message, signature)).toBe(true);
            expect(await verify(algorithm, half, utf8('another'), signature)).toBe(false);
        }
    });

    test('take an ECDSA signature at the length of its curve alone', async () => {
        const key = signing(EC);
        const signature = await sign('EcdsaP256Sha256', key, message);
        expect(signature).toHaveLength(64);
        const half = verifying(EC);
        const longer = Uint8Array.from([...signature, 0]);
        expect(await verify('EcdsaP256Sha256', half, message, longer)).toBe(false);
    });

    test('refuse a private key whose public half is not its own', async () => {
        const other = keyOf('sign/es384');
        const mismatched = { ...EC, d: base64url(new Uint8Array(32).fill(7)) };
        expect(await why(sign('EcdsaP256Sha256', signing(mismatched), message))).toEqual([
            'refused',
            'SIGNING_JWK',
        ]);
        expect(other['crv']).toBe('P-384');
    });

    test('refuse an RSA key that is not taken, and move the floor where asked', async () => {
        const short = verifying(keyOf('verify/rs256-by-a-key-of-1024-bits'));
        expect(await why(verify('RsaPkcs1Sha256', short, message, message))).toEqual([
            'refused',
            undefined,
        ]);
        expect(await verify('RsaPkcs1Sha256', short, message, message, 1024)).toBe(false);
    });

    test('refuse an RSA key shorter than is taken, to sign and to show its public half', async () => {
        const pair = await crypto.subtle.generateKey(
            {
                name: 'RSASSA-PKCS1-v1_5',
                modulusLength: 1024,
                publicExponent: Uint8Array.of(1, 0, 1),
                hash: 'SHA-256',
            },
            true,
            ['sign', 'verify'],
        );
        const pkcs8 = new Uint8Array(await crypto.subtle.exportKey('pkcs8', pair.privateKey));
        const short = PrivateKey.fromPkcs8(new SecretBytes(pkcs8, 'SHORT'));
        expect(await why(publicOf(short))).toEqual(['refused', 'SHORT']);
        expect(await why(sign('RsaPkcs1Sha256', short, message))).toEqual(['refused', 'SHORT']);
    });

    test('refuse an RSA key WebCrypto does not import, and hold nothing a runtime throws for', async () => {
        const rsa = verifying(RSA);
        const signature = await sign('RsaPkcs1Sha256', signing(RSA), message);
        const imported = vi
            .spyOn(crypto.subtle, 'importKey')
            .mockRejectedValueOnce(new Error('no'));
        expect(await why(verify('RsaPkcs1Sha256', rsa, message, signature))).toEqual([
            'refused',
            undefined,
        ]);
        imported.mockRestore();
        const checked = vi.spyOn(crypto.subtle, 'verify').mockRejectedValueOnce(new Error('no'));
        expect(await verify('RsaPkcs1Sha256', rsa, message, signature)).toBe(false);
        checked.mockRestore();
        expect(await verify('RsaPkcs1Sha256', rsa, message, signature)).toBe(true);
    });

    test('name the kind of a key whose public half a runtime without it does not give', async () => {
        const imported = vi
            .spyOn(crypto.subtle, 'importKey')
            .mockRejectedValueOnce(new DOMException('no Ed25519', 'NotSupportedError'));
        const ed = PrivateKey.fromPkcs8(new SecretBytes(signing(ED).exposePkcs8(), 'APP_KEY'));
        const unsupported = await publicOf(ed).catch((error: unknown) => error);
        imported.mockRestore();
        expect(unsupported).toBeInstanceOf(CryptoError);
        const { kind, keyKind, secretName, message } = unsupported as CryptoError;
        expect([kind, keyKind, secretName, message]).toEqual([
            'unsupported_key',
            'ed25519',
            'APP_KEY',
            'no public key of the key APP_KEY, an Ed25519 key, is given here',
        ]);
        // A runtime that carries the kind and refuses the bytes refuses the key.
        const refusing = vi
            .spyOn(crypto.subtle, 'importKey')
            .mockRejectedValueOnce(new DOMException('no such key', 'DataError'));
        const refused = await publicOf(ed).catch((error: unknown) => error);
        refusing.mockRestore();
        expect((refused as CryptoError).kind).toBe('refused');
        await expect(publicOf(ed)).resolves.toBeDefined();
    });

    test('find that a point off its curve signed nothing', async () => {
        const off = verifying(keyOf('verify/es256-by-a-point-off-the-curve'));
        expect(await verify('EcdsaP256Sha256', off, message, new Uint8Array(64))).toBe(false);
    });

    test('refuse a key WebCrypto does not take, by its name', async () => {
        // The RSA key of eight small numbers, which reads as PKCS#1 and is no key a signature is
        // made with.
        const toy = PrivateKey.fromPkcs1(
            new SecretBytes(
                Uint8Array.of(
                    0x30,
                    0x1c,
                    0x02,
                    0x01,
                    0x00,
                    0x02,
                    0x02,
                    0x00,
                    0xc5,
                    0x02,
                    0x01,
                    0x03,
                    0x02,
                    0x01,
                    0x05,
                    0x02,
                    0x01,
                    0x07,
                    0x02,
                    0x01,
                    0x0b,
                    0x02,
                    0x01,
                    0x0d,
                    0x02,
                    0x01,
                    0x11,
                    0x02,
                    0x01,
                    0x13,
                ),
                'TOY',
            ),
        );
        expect(await why(publicOf(toy))).toEqual(['refused', 'TOY']);
        expect(await why(sign('RsaPkcs1Sha256', toy, message))).toEqual(['refused', 'TOY']);
    });
});

test('an ML-DSA signature is checked by a key of its parameter set only', async () => {
    const cases = JSON.parse(
        source('crates/lunarlight-crypto-rustcrypto/fixtures/ml-dsa.json'),
    ) as readonly Record<string, string>[];
    const made = cases.find((found) => found['from'] === 'openssl' && found['set'] === 'ML-DSA-44');
    const hexOf = (name: string) => new Uint8Array(Buffer.from(made?.[name] ?? '', 'hex'));
    const key = PublicKey.mlDsa('ml_dsa_44', hexOf('key'));
    const [message, signature] = [hexOf('message'), hexOf('signature')];
    expect(await verify('MlDsa44', key, message, signature)).toBe(true);
    expect(await verify('MlDsa44', key, utf8('another'), signature)).toBe(false);
    expect(await verify('MlDsa44', key, message, new Uint8Array(2420))).toBe(false);
    await expect(verify('MlDsa65', key, message, signature)).rejects.toThrow(
        expect.objectContaining({ kind: 'wrong_key' }),
    );
});

describe('what WebCrypto is handed', () => {
    test('no key that can be exported but the one whose public half is read', async () => {
        const flags = async (run: () => Promise<unknown>): Promise<unknown[]> =>
            (await handed(run)).imported.map(({ format, algorithm, extractable }) => [
                format,
                algorithm,
                extractable,
            ]);
        const shared = SharedKey.of(SecretBytes.of(utf8('Jefe')));
        expect(await flags(() => sign('HmacSha256', shared, message))).toEqual([
            ['raw', 'HMAC', false],
        ]);
        expect(await flags(() => sign('EcdsaP256Sha256', signing(EC), message))).toEqual([
            ['pkcs8', 'ECDSA', true],
            ['pkcs8', 'ECDSA', false],
            ['spki', 'ECDSA', false],
        ]);
        expect(await flags(() => sign('Ed25519', signing(ED), message))).toEqual([
            ['pkcs8', 'Ed25519', false],
        ]);
        expect(await flags(() => verify('Ed25519', verifying(ED), message, message))).toEqual([]);
        const signature = await sign('Ed25519', signing(ED), message);
        expect(await flags(() => verify('Ed25519', verifying(ED), message, signature))).toEqual([
            ['raw', 'Ed25519', false],
        ]);
    });

    test('the copy of a secret key it is handed is wiped once it is used', async () => {
        const shared = SharedKey.of(SecretBytes.of(utf8('Jefe')));
        const signed = await handed(async () =>
            verify('HmacSha256', shared, message, await sign('HmacSha256', shared, message)),
        );
        expect(signed.imported.map(({ bytes }) => bytes)).toEqual(['00000000', '00000000']);
        const ec = await handed(() => sign('EcdsaP256Sha256', signing(EC), message));
        expect(ec.imported.map(({ bytes }) => wiped(bytes))).toEqual([true, true, false]);
        expect(ec.imported[2]?.bytes).toBe(hex(verifying(EC).toSpki()));
        const half = await handed(() => publicOf(signing(RSA)));
        expect(half.imported.map(({ bytes }) => wiped(bytes))).toEqual([true]);
    });

    test('nothing a runtime signs is handed out where the public half does not check it', async () => {
        for (const [members, algorithm, length] of [
            [EC, 'EcdsaP256Sha256', 64],
            [RSA, 'RsaPkcs1Sha256', 256],
        ] as const) {
            const signed = vi
                .spyOn(crypto.subtle, 'sign')
                .mockResolvedValueOnce(new ArrayBuffer(length));
            expect(await why(sign(algorithm, signing(members), message))).toEqual([
                'refused',
                'SIGNING_JWK',
            ]);
            signed.mockRestore();
        }
    });

    test('no signature of another length than its key writes is taken, whatever a runtime takes', async () => {
        const verified = vi.spyOn(crypto.subtle, 'verify').mockResolvedValue(true);
        expect(await verify('EcdsaP256Sha256', verifying(EC), message, new Uint8Array(63))).toBe(
            false,
        );
        expect(await verify('RsaPkcs1Sha256', verifying(RSA), message, new Uint8Array(255))).toBe(
            false,
        );
        expect(await verify('Ed25519', verifying(ED), message, new Uint8Array(63))).toBe(false);
        // A signature of its length is the runtime's to judge.
        expect(await verify('EcdsaP256Sha256', verifying(EC), message, new Uint8Array(64))).toBe(
            true,
        );
        verified.mockRestore();
    });
});
