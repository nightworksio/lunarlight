// The crypto twin's RSA, ECDSA and Ed25519 keys, a key read or made, and the key each cipher
// derives; the rest of its keys and algorithms are in `crypto.test.ts`.

import { type Bytes } from '@nightworksio/lunarlight-shared';
import { hex } from '@nightworksio/lunarlight-encoding';
import { Secret, SecretBytes } from '@nightworksio/lunarlight-secret';
import { describe, expect, test } from 'vitest';

import { CONTEXT_0, OCTET_STRING, P256, Reader, SEQUENCE, oid, write } from '../src/der.ts';
import { sealingInfo } from '../src/sealing.ts';
import {
    FEWEST_RSA_BITS,
    MOST_RSA_BITS,
    PrivateKey,
    PublicKey,
    VapidKey,
    base64url,
    fromBase64url,
    fromHex,
    signatureFromDer,
    signatureToDer,
} from '../src/index.ts';
import { leftovers } from '../../tools/leftovers.ts';
import { PKCS8, bytes, decoded, repeated } from './keys.ts';

describe('an RSA key', () => {
    /** The RSA key of `bits` bits, its modulus all ones but its last byte, which is `last`. */
    const sized = (bits: number, last = 0xff, exponent = bytes(1, 0, 1)) => {
        const modulus = repeated(0xff, Math.ceil(bits / 8));
        modulus[0] = 0xff >> ((8 - (bits % 8)) % 8);
        modulus[modulus.length - 1] = last;
        return PublicKey.rsa(modulus, exponent);
    };

    test('is taken within its bounds alone', () => {
        expect(sized(2048).takes()).toBe(true);
        expect(sized(8192).takes()).toBe(true);
        expect(sized(2047).takes()).toBe(false);
        expect(sized(8193).takes()).toBe(false);
        expect(sized(2048, 0xfe).takes()).toBe(false);
        expect(sized(2048, 0xff, bytes(3)).takes()).toBe(true);
        expect(sized(2048, 0xff, bytes(1, 0xff, 0xff, 0xff, 0xff)).takes()).toBe(true);
        for (const exponent of [
            bytes(1),
            bytes(2),
            bytes(1, 0, 0),
            bytes(2, 0, 0, 0, 1),
            bytes(1, 0, 0, 0, 0, 1),
        ]) {
            expect(sized(2048, 0xff, exponent).takes(), hex(exponent)).toBe(false);
        }
        expect(sized(1024).takesFrom(1024)).toBe(true);
        expect(sized(1023).takesFrom(1024)).toBe(false);
        expect(sized(2048).takesFrom(2049)).toBe(false);
        expect(PublicKey.ed25519(repeated(1, 32)).takes()).toBe(true);
        expect(
            PublicKey.ec('P-256', Uint8Array.from([4, ...repeated(1, 64)])).takesFrom(Infinity),
        ).toBe(true);
        expect([FEWEST_RSA_BITS, MOST_RSA_BITS]).toEqual([2048, 8192]);
    });
});

test('an ECDSA signature is written in both forms', () => {
    const fixed = Uint8Array.from([...repeated(0x80, 32), ...repeated(1, 32)]);
    const der = signatureToDer('P-256', fixed) ?? new Uint8Array();
    expect(hex(der)).toBe(`3045022100${'80'.repeat(32)}0220${'01'.repeat(32)}`);
    expect(signatureFromDer('P-256', der)).toEqual(fixed);
    expect(signatureFromDer('P-384', der)).not.toEqual(fixed);
    expect(signatureToDer('P-256', fixed.subarray(1))).toBeUndefined();
    // An `s` longer than the curve's numbers, after an `r` that is not.
    const longer = fromHex(`30450220${'01'.repeat(32)}0221${'01'.repeat(33)}`);
    expect(signatureFromDer('P-256', longer ?? new Uint8Array())).toBeUndefined();
});

describe('a key read or made', () => {
    /** How many of the buffers `run` leaves hold `secret`. */
    const copies = (secret: Bytes, run: () => void): number =>
        leftovers(run).filter((left) => left.includes(hex(secret))).length;

    test('keeps one copy of its secret, and leaves no other', async () => {
        const seed = repeated(7, 32);
        expect(copies(seed, () => PrivateKey.ed25519(seed, undefined))).toBe(1);
        const pkcs8 = SecretBytes.of(decoded(PKCS8));
        expect(copies(decoded(PKCS8).subarray(-32), () => PrivateKey.fromPkcs8(pkcs8))).toBe(1);

        const ec = await crypto.subtle.generateKey({ name: 'ECDSA', namedCurve: 'P-256' }, true, [
            'sign',
        ]);
        const jwk = (await crypto.subtle.exportKey('jwk', ec.privateKey)) as Record<string, string>;
        const number = (name: string): Bytes => fromBase64url(jwk[name] ?? '') ?? bytes();
        const point = Uint8Array.from([4, ...number('x'), ...number('y')]);
        const scalar = number('d');
        const written = base64url(point);
        // A VAPID key holds its secret as the private key it carries does.
        expect(
            copies(scalar, () => VapidKey.fromBase64url(written, Secret.of(jwk['d'] ?? ''))),
        ).toBe(2);
        const sec1 = SecretBytes.of(
            write(
                SEQUENCE,
                bytes(0x02, 0x01, 0x01),
                write(OCTET_STRING, scalar),
                write(CONTEXT_0, oid(P256)),
            ),
        );
        expect(copies(scalar, () => PrivateKey.fromSec1(sec1))).toBe(1);

        const rsa = await crypto.subtle.generateKey(
            {
                name: 'RSASSA-PKCS1-v1_5',
                modulusLength: 2048,
                publicExponent: bytes(1, 0, 1),
                hash: 'SHA-256',
            },
            true,
            ['sign'],
        );
        const rsaJwk = (await crypto.subtle.exportKey('jwk', rsa.privateKey)) as Record<
            string,
            string
        >;
        const rsaNumber = (name: string): Bytes => fromBase64url(rsaJwk[name] ?? '') ?? bytes();
        const numbers = ['n', 'e', 'd', 'p', 'q', 'dp', 'dq', 'qi'].map(rsaNumber);
        const exponent = rsaNumber('d');
        expect(copies(exponent, () => PrivateKey.rsaNumbers(numbers, undefined))).toBe(1);
        const info = new Reader(
            new Reader(
                new Uint8Array(await crypto.subtle.exportKey('pkcs8', rsa.privateKey)),
            ).element(SEQUENCE),
        );
        info.version();
        info.element(SEQUENCE);
        const pkcs1 = SecretBytes.of(info.element(OCTET_STRING) ?? bytes());
        expect(copies(exponent, () => PrivateKey.fromPkcs1(pkcs1))).toBe(1);
    });
});

describe('an EC key', () => {
    test('hands out its point as a copy of its own, and an Ed25519 key none', async () => {
        const ec = await crypto.subtle.generateKey({ name: 'ECDSA', namedCurve: 'P-256' }, true, [
            'sign',
        ]);
        const pkcs8 = new Uint8Array(await crypto.subtle.exportKey('pkcs8', ec.privateKey));
        const other = PrivateKey.fromPkcs8(SecretBytes.of(pkcs8));
        // The point is a copy of its own, which holds nothing of the rest of the key.
        expect(other.ecPoint()?.buffer.byteLength).toBe(65);
        const key = PrivateKey.fromPkcs8(SecretBytes.of(decoded(PKCS8)));
        expect(key.ecPoint()).toBeUndefined();
    });

    test('read from a bound secret, is bound to its hosts, and so is its PEM block', () => {
        const der = new SecretBytes(decoded(PKCS8), 'SIGNING_KEY').onlyTo(['sign.example']);
        const key = PrivateKey.fromPkcs8(der);
        expect(key.bound()?.hosts().map(String)).toEqual(['sign.example']);
        expect(key.toPem().bound?.hosts().map(String)).toEqual(['sign.example']);
        expect(key.toPem().name).toBe('SIGNING_KEY');
        const free = PrivateKey.fromPkcs8(new SecretBytes(decoded(PKCS8), 'SIGNING_KEY'));
        expect([free.bound(), free.toPem().bound]).toEqual([undefined, undefined]);
        expect(free.toPem().expose()).toBe(key.toPem().expose());
    });
});

test('each cipher a value is sealed with derives a key of its own', () => {
    const text = (bytes: Bytes) => new TextDecoder().decode(bytes);
    expect(text(sealingInfo('token', 'AES-256-GCM'))).toBe('token');
    expect(text(sealingInfo('token', 'ChaCha20-Poly1305'))).toBe('token\0ChaCha20-Poly1305');
    expect(sealingInfo('', 'AES-256-GCM')).toEqual(new Uint8Array());
});
