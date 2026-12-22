import { base64 } from '@nightworksio/lunarlight-encoding';
import { Secret } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { PublicKey, signing, signingJwk } from '../src/index.ts';
import { sign } from '../src/keys.ts';

/** `der` armoured as PEM under `label`. */
function pem(label: string, der: ArrayBuffer | Uint8Array): string {
    const lines = base64(new Uint8Array(der)).match(/.{1,64}/g) ?? [];
    return `-----BEGIN ${label}-----\n${lines.join('\n')}\n-----END ${label}-----\n`;
}

/** A key pair of `algorithm`: its PKCS #8 and SPKI PEM, and its private JWK. */
async function pair(
    algorithm: RsaHashedKeyGenParams | EcKeyGenParams | AlgorithmIdentifier,
): Promise<{ readonly private: string; readonly public: string; readonly jwk: JsonWebKey }> {
    const keys = (await crypto.subtle.generateKey(algorithm, true, [
        'sign',
        'verify',
    ])) as CryptoKeyPair;
    return {
        private: pem('PRIVATE KEY', await crypto.subtle.exportKey('pkcs8', keys.privateKey)),
        public: pem('PUBLIC KEY', await crypto.subtle.exportKey('spki', keys.publicKey)),
        jwk: await crypto.subtle.exportKey('jwk', keys.privateKey),
    };
}

const RSA = {
    name: 'RSASSA-PKCS1-v1_5',
    modulusLength: 2048,
    publicExponent: Uint8Array.from([1, 0, 1]),
    hash: 'SHA-256',
};

/** The element `der` wraps, where it is a SEQUENCE whose length takes `octets` more bytes. */
function inner(der: Uint8Array, at: number): Uint8Array {
    const first = der[at + 1] ?? 0;
    const octets = first & 0x80 ? first & 0x7f : 0;
    let length = octets === 0 ? first : 0;
    for (let index = 0; index < octets; index += 1) {
        length = length * 256 + (der[at + 2 + index] ?? 0);
    }
    const start = at + 2 + octets;
    return der.subarray(at, start + length);
}

test('a key of every kind signs, and its public key checks what it signs', async () => {
    for (const [algorithm, kind, bits] of [
        [RSA, 'rsa', 2048],
        ['Ed25519', 'ed25519', 256],
        [{ name: 'ECDSA', namedCurve: 'P-256' }, 'ec_p256', 256],
        [{ name: 'ECDSA', namedCurve: 'P-384' }, 'ec_p384', 384],
    ] as const) {
        const made = await pair(algorithm);
        const key = await signing(Secret.of(made.private));
        const fromJwk = await signingJwk(Secret.of(JSON.stringify(made.jwk)));
        expect([key.kind, fromJwk.kind]).toEqual([kind, kind]);
        const publicKey = PublicKey.fromPem(made.public);
        expect([publicKey.kind(), publicKey.bits()]).toEqual([kind, bits]);
        const message = new TextEncoder().encode('date: Fri, 15 Jan 2027 08:00:00 GMT');
        for (const signer of [key, fromJwk]) {
            const signature = await sign(signer, 'date: Fri, 15 Jan 2027 08:00:00 GMT');
            expect(await publicKey.verifies(message, signature)).toBe(true);
            expect(await publicKey.verifies(message.subarray(1), signature)).toBe(false);
        }
    }
});

test('an RSA key is read from PKCS #1 too, and an EC key from SEC 1', async () => {
    const rsa = await pair(RSA);
    const der = Uint8Array.from(atob(rsa.private.split('\n').slice(1, -2).join('')), (one) =>
        one.charCodeAt(0),
    );
    // PKCS #8 holds the PKCS #1 key in its last OCTET STRING, at the end.
    const pkcs1 = der.subarray(26);
    expect((await signing(Secret.of(pem('RSA PRIVATE KEY', inner(pkcs1, 0))))).kind).toBe('rsa');
    const spki = Uint8Array.from(atob(rsa.public.split('\n').slice(1, -2).join('')), (one) =>
        one.charCodeAt(0),
    );
    const publicPkcs1 = spki.subarray(24);
    expect(PublicKey.fromPem(pem('RSA PUBLIC KEY', publicPkcs1)).kind()).toBe('rsa');

    const ec = await pair({ name: 'ECDSA', namedCurve: 'P-256' });
    const jwk = ec.jwk;
    const bytes = (text: string | undefined): number[] =>
        Array.from(atob((text ?? '').replace(/-/g, '+').replace(/_/g, '/')), (one) =>
            one.charCodeAt(0),
        );
    const point = [4, ...bytes(jwk.x), ...bytes(jwk.y)];
    const sec1 = Uint8Array.from([
        0x30,
        0x77,
        0x02,
        0x01,
        0x01,
        0x04,
        0x20,
        ...bytes(jwk.d),
        0xa0,
        0x0a,
        0x06,
        0x08,
        0x2a,
        0x86,
        0x48,
        0xce,
        0x3d,
        0x03,
        0x01,
        0x07,
        0xa1,
        0x44,
        0x03,
        0x42,
        0x00,
        ...point,
    ]);
    expect((await signing(Secret.of(pem('EC PRIVATE KEY', sec1)))).kind).toBe('ec_p256');
});

test('what is no private key that signs a delivery is refused', async () => {
    const kinds = async (text: string, read = signing): Promise<string> =>
        read(Secret.of(text)).then(
            () => 'read',
            (error: unknown) => (error as { kind: string }).kind,
        );
    expect(await kinds('no PEM')).toBe('bad_key');
    expect(await kinds(pem('CERTIFICATE', Uint8Array.from([0x30, 0])))).toBe('bad_key');
    expect(await kinds(pem('PRIVATE KEY', Uint8Array.from([0x30, 0])))).toBe('bad_key');
    expect(await kinds(pem('EC PRIVATE KEY', Uint8Array.from([0x30, 0])))).toBe('bad_key');
    // A key that is read, of a private number of zero and a point not on the curve, which
    // WebCrypto imports no key of.
    const zero = Uint8Array.from([
        ...[0x30, 0x77, 0x02, 0x01, 0x01, 0x04, 0x20],
        ...new Uint8Array(32),
        ...[0xa0, 0x0a, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07],
        ...[0xa1, 0x44, 0x03, 0x42, 0x00, 0x04],
        ...new Uint8Array(64).fill(1),
    ]);
    expect(await kinds(pem('EC PRIVATE KEY', zero))).toBe('bad_key');
    const small = await pair({ ...RSA, modulusLength: 1024 });
    expect(await kinds(small.private)).toBe('crypto');
    expect(await kinds(JSON.stringify(small.jwk), signingJwk)).toBe('crypto');
    expect(await kinds('{', signingJwk)).toBe('bad_key');
    expect(await kinds('null', signingJwk)).toBe('bad_key');
    expect(await kinds('{"kty":"oct","k":"AA"}', signingJwk)).toBe('bad_key');
    expect(await kinds('{"kty":"OKP","crv":"X25519"}', signingJwk)).toBe('bad_key');
    expect(await kinds('{"kty":"OKP","crv":"Ed25519","x":"AA","d":"AA"}', signingJwk)).toBe(
        'bad_key',
    );
    expect(await kinds('{"kty":"EC","crv":"P-521"}', signingJwk)).toBe('bad_key');
    // An RSA key with none of its numbers is no key that is read.
    expect(await kinds('{"kty":"RSA"}', signingJwk)).toBe('bad_key');
    const ed = await pair('Ed25519');
    const tampered = ed.private.replace(/BCI/, 'BCJ');
    expect(['bad_key', 'read']).toContain(await kinds(tampered));
});

test('a public key the library would refuse is refused, and a signature not in its form is none', async () => {
    expect(() => PublicKey.fromPem('no PEM')).toThrow(expect.objectContaining({ kind: 'bad_key' }));
    const small = await pair({ ...RSA, modulusLength: 1024 });
    const message = new Uint8Array([1]);
    await expect(PublicKey.fromPem(small.public).verifies(message, message)).rejects.toMatchObject({
        kind: 'crypto',
    });
    // A modulus of 2048 bits with an even exponent is read, and no signature is checked with it.
    const even = Uint8Array.from([
        ...[0x30, 0x82, 0x01, 0x08, 0x02, 0x82, 0x01, 0x01, 0x00],
        ...new Uint8Array(256).fill(0xff),
        ...[0x02, 0x01, 0x04],
    ]);
    await expect(
        PublicKey.fromPem(pem('RSA PUBLIC KEY', even)).verifies(message, message),
    ).rejects.toMatchObject({ kind: 'crypto' });
    const ec = await pair({ name: 'ECDSA', namedCurve: 'P-384' });
    expect(await PublicKey.fromPem(ec.public).verifies(message, message)).toBe(false);
    const ed = await pair('Ed25519');
    const key = PublicKey.fromPem(ed.public);
    expect(await key.verifies(message, new Uint8Array(64))).toBe(false);
    expect(await key.verifies(message, new Uint8Array(63))).toBe(false);
});

test('a point that is not on its curve checks no signature', async () => {
    // A key on P-256 whose point is (1, 1), which the crypto package reads and WebCrypto refuses.
    const spki = Uint8Array.from([
        ...[0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01],
        ...[0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00, 0x04],
        ...new Uint8Array(64).fill(1),
    ]);
    const key = PublicKey.fromPem(pem('PUBLIC KEY', spki));
    const signature = Uint8Array.from([0x30, 0x06, 0x02, 0x01, 0x01, 0x02, 0x01, 0x01]);
    expect(await key.verifies(new Uint8Array([1]), signature)).toBe(false);
});

test('a signing key whose parts do not agree signs nothing', async () => {
    const rsa = await pair(RSA);
    const key = await signing(Secret.of(rsa.private));
    // An RSA key held as an Ed25519 key is.
    await expect(sign({ ...key, kind: 'ed25519' }, 'a')).rejects.toMatchObject({ kind: 'crypto' });
    // A key held as one of a kind no delivery is signed with is refused for its kind.
    await expect(sign({ ...key, kind: 'ml_dsa_44' }, 'a')).rejects.toMatchObject({
        kind: 'algorithm',
    });
    // A key on P-384 held as one on P-256 signs as long a signature as its own curve's.
    const larger = await signing(
        Secret.of((await pair({ name: 'ECDSA', namedCurve: 'P-384' })).private),
    );
    await expect(sign({ ...larger, kind: 'ec_p256' }, 'a')).rejects.toMatchObject({
        kind: 'crypto',
    });
});

test('an ML-DSA key is read, and no delivery is checked with it', async () => {
    const key = PublicKey.fromPem(
        '-----BEGIN PUBLIC KEY-----\nMIIFMjALBglghkgBZQMEAxEDggUhALmSmAkZoU4+TBlKKLWhSmXz0v4LKXLpawdF\nQvtWrqH3KCxJof1pKiUsyU7zVNtsWHtkYm7NA9R79MMj0ygx5LSEfsNmOz4LT8Z9\nCCJKUT4SEGZmYPc9VRvC0NyVa+4PJ3a1ew7LCoSLkH9pcNEbABmH9/ZwPRwYk0CJ\nfh7AmgoUWAF0VVZwM5kTHO3ej6bTy5/fZytEvylcfdXzRK9wk5hT4Nstmmf31UaM\n7KldptSpcHtGbhZRjqhmKTImS33p4r4Mi329H4lpDBMzK9lULBWzUe2/6H2hBYl9\nnx1cCrY444MtLDnOsQdtiaKiRYJtZS4vbAFV/Vuhn4ilKKkObuq6mGRVXwPnRNGn\nu7N+sRcEpGu23i2g5PhEKIywPNkLsPHX6B8IlHl0ZWztXovFqs0h0t5MuoJIHAK0\nY17g4QkSE42YVGcqnRFphA2wKkFddBa1lzA7oWgDpUAbpOrqcFNQyzICr9e57/jD\nq9loJfDAdYRTQQZJw/YEfyDsqtcTMyfpvaDCz355dEzAG1qPjfMvAVHiBmBo3n1X\nL54DQqzgzOHTa/ff0Q0TxHqRsiSofx3cGItKNyKTyJ60izjrkJ4juEL401mLptvv\n1wTXiL/EN8/Kz4VPc6uZ6F+iBdtbgubD5k25PGBp2jxirPEC/bhVCR5C8MDm66dV\nQkhhxZsAzxsVX0nSdtWEGVVGYSV2YImpTviZ7N7xXSJOsS84yfuKvbooadBBDwSk\nIYu9wSXYrf+dgKyh/KoQ4mRvZ9p7YoDApCE9qshHD5TFimu83e9MfuL+A+SAQ56Y\nl+MCcUoLojUqm1SXZE/yU8YgMJ+G+g3/wOPkWvfLTDfTQ3isqS4ZQL06MPI4oN26\nGY/AAnqMcRRm2so4IIQDnnrQ5VahCDAgPAMCjL6p+XwCD7xx+5XiEo146k93aFNz\nwDM+y1CfI0+ScvXCgcC+XkAQr3Gx0fpIID2aEQGjk2pVC4Y6mKrlBu+WsJadVuEK\nWv8qtcKBXOdUtmj4mFQab6wTB5PHWupBFn36SaQArMjfzJ7xQchoTAXhmrraXEg7\niSInuOq1JQQdI8HWhjuAmOCBh8DWUQoTBb9rrYtUlPrsZE667gE5L1OqJL/0E2s1\n4sLzqBWQS7Fb45DpWtaER+F96APn5XatA9a7n4aSGMamOLMKthCWXmCntT6pOyx5\nCKOtNHJ7hrh0echLh37e0oNzrvqPK667HCAmhmqkJmOE1qIjgJdPBmUsTB0+30TU\nLamROjy/9gprzCGWTqM0wittOkMEDZc7LSC9du4PHNC4VAExe+UDOxQutQL19MGN\nTF3w+XSuZzHlvBg4XukNNyVlFgPx976e/2MjRa9H3wOCfMPfAwC4ERBTsoHzu4jd\ng9UUr4Y2n9gjxR5GLy6Q03XsaBwTc86M3QWGzRP+suQk5ZQTpvu789Fpa+icVbDu\nR9yjoNEV/QQrpk95zGNo1i6oKsyyEcxvPzlmKHvPJkz7CZZadua/zUw7NiJjbEkK\n7UCRVm+B6rVp6mGCBm+TQPitm6tbKnzUzW8fsHYN5mPXkVaAKHGZG9yWpn945MxR\nUMpfiVWDjh/Gc3nBPBBDPdNW3DjmH/tuv3F/zKpRHZ+McLZrK7pcpsIgtIOT5gsw\nt3a0gfANs5wFOZBn3x4zzvjDtcYL9aqvziNcvfs7lIrPmfobXuWXsWMZfBCOANBU\nRFa6q4U/d+GUlX1FUtbit15rBuf6Fy4DSIHtWkRh3wEHr/koDww=\n-----END PUBLIC KEY-----\n',
    );
    expect(key.kind()).toBe('ml_dsa_44');
    await expect(key.verifies(new Uint8Array(1), new Uint8Array(2420))).rejects.toThrow(
        expect.objectContaining({ kind: 'algorithm' }),
    );
});
