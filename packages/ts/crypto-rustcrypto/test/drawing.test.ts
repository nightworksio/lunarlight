import { type Bytes } from '@nightworksio/lunarlight-shared';
import { fromHex } from '@nightworksio/lunarlight-encoding';
import { type Algorithm, type KeyKind, Jwk, PrivateKey } from '@nightworksio/lunarlight-crypto';
import { Secret, SecretBytes } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { drawing } from '../../tools/vectors.ts';
import { coordinate, isScalar } from '../src/curves.ts';
import { drawnUntil } from '../src/drawing.ts';
import {
    DrawError,
    MOST_SCALAR_DRAWS,
    RSA_DRAWN_BITS,
    RSA_DRAWN_EXPONENT,
    drawn,
    drawnRsa,
    publicOf,
    sign,
    verify,
} from '../src/index.ts';

/** RFC 6979's private key on P-256, of appendix A.2.5, and its point. */
const P256_KEY = 'c9afa9d845ba75166b5c215767b1d6934e50c3db36e89b127b8a622b120f6721';
const P256_POINT =
    '0460fed4ba255a9d31c961eb74c6356d68c049b8923b61fa6ce669622e60f29fb6' +
    '7903fe1008b8bc99a41ae9e95628bc64f2f1b20c2d7e9f5177a3c294d4462299';

/** RFC 6979's private key on P-384, of appendix A.2.6. */
const P384_KEY =
    '6b9d3dad2e1b8c1c05b19875b6659f4de23c3b667bf297ba9aa47740787137d8' +
    '96d5724e4c70a825f872c9ea60d2edf5';

/** The order of each curve, which is no scalar of it. */
const P256_ORDER = 'ffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632551';
const P384_ORDER =
    'ffffffffffffffffffffffffffffffffffffffffffffffffc7634d81f4372ddf' +
    '581a0db248b0a77aecec196accc52973';

/** RFC 8032's first seed, which RFC 8037's key is too. */
const SEED = '9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60';

function bytes(text: string): Bytes {
    return fromHex(text) ?? new Uint8Array();
}

/** The PKCS#8 a JWK of RFC 8037's key, read by the crypto package, holds. */
function rfc8037(): Bytes {
    const jwk = JSON.stringify({
        kty: 'OKP',
        crv: 'Ed25519',
        d: 'nWGxne_9WmC6hEr0kuwsxERJxWl7MmkZcDusAxyuf2A',
        x: '11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo',
    });
    return Jwk.readSecret(Secret.of(jwk)).private()?.exposePkcs8() ?? new Uint8Array();
}

test('a key drawn is written as OpenSSL writes it, an EC key with its point', async () => {
    const ec = await drawn('ec_p256', drawing(P256_KEY));
    expect(ec.exposePkcs8()).toEqual(
        bytes(
            `308187020100301306072a8648ce3d020106082a8648ce3d030107046d306b0201010420${P256_KEY}` +
                `a14403420004${P256_POINT.slice(2)}`,
        ),
    );
    expect(ec.ecPoint()).toEqual(bytes(P256_POINT));
    expect([ec.kind(), ec.name()]).toEqual(['ec_p256', undefined]);
    const ed = await drawn('ed25519', drawing(SEED));
    expect(ed.exposePkcs8()).toEqual(bytes(`302e020100300506032b657004220420${SEED}`));
    expect(ed.exposePkcs8()).toEqual(rfc8037());
    expect(ed.kind()).toBe('ed25519');
    // Every 32 bytes are a seed, zeros among them.
    expect((await drawn('ed25519', drawing('00'.repeat(32)))).kind()).toBe('ed25519');
});

test('a key drawn signs what its public half checks', async () => {
    const cases: [KeyKind, string, Algorithm][] = [
        ['ec_p256', P256_KEY, 'EcdsaP256Sha256'],
        ['ec_p384', P384_KEY, 'EcdsaP384Sha384'],
        ['ed25519', SEED, 'Ed25519'],
    ];
    for (const [kind, drawnBytes, algorithm] of cases) {
        const key = await drawn(kind, drawing(drawnBytes));
        const message = Uint8Array.of(1, 2, 3);
        const signature = await sign(algorithm, key, message);
        expect(await verify(algorithm, await publicOf(key), message, signature)).toBe(true);
    }
});

test('a draw that is no scalar is drawn again, one draw at a time, four at most', async () => {
    const expected = (await drawn('ec_p256', drawing(P256_KEY))).exposePkcs8();
    for (const before of [
        P256_ORDER,
        '00'.repeat(32),
        P256_ORDER + 'ff'.repeat(32) + '00'.repeat(32),
    ]) {
        const random = drawing(before + P256_KEY + 'ab');
        expect((await drawn('ec_p256', random)).exposePkcs8()).toEqual(expected);
        // The one byte after the scalar is still there to draw, and nothing past it.
        const left = new Uint8Array(1);
        random(left);
        expect(left).toEqual(Uint8Array.of(0xab));
        expect(() => {
            random(new Uint8Array(1));
        }).toThrow(RangeError);
    }
    const wide = await drawn('ec_p384', drawing(P384_ORDER + P384_KEY));
    expect(wide.exposePkcs8()).toEqual((await drawn('ec_p384', drawing(P384_KEY))).exposePkcs8());
    const random = drawing(P384_ORDER + 'ff'.repeat(48) + '00'.repeat(48) + P384_ORDER + P384_KEY);
    await expect(drawn('ec_p384', random)).rejects.toMatchObject({ kind: 'out_of_range' });
    // The fifth draw is not made.
    const fifth = new Uint8Array(48);
    random(fifth);
    expect(fifth).toEqual(bytes(P384_KEY));
});

test('a source that runs out draws no key', async () => {
    for (const [kind, drawnBytes] of [
        ['ec_p256', P256_KEY.slice(2)],
        ['ec_p384', P256_KEY],
        ['ec_p384', P384_ORDER + P384_KEY.slice(2)],
        ['ed25519', SEED.slice(2)],
    ] as const) {
        const refused = drawn(kind, drawing(drawnBytes));
        await expect(refused).rejects.toBeInstanceOf(DrawError);
        await expect(refused).rejects.toMatchObject({
            kind: 'unavailable',
            name: 'DrawError',
            message: 'no key was drawn: the host gave no random bytes',
        });
    }
});

test('a key of another kind is not drawn, and nothing is drawn for it', async () => {
    for (const kind of ['shared', 'rsa', 'ml_dsa_44', 'ml_dsa_65', 'ml_dsa_87'] as const) {
        const random = drawing('07');
        await expect(drawn(kind, random)).rejects.toMatchObject({
            kind: 'unsupported',
            message: 'no key of the kind is drawn here',
        });
        const left = new Uint8Array(1);
        random(left);
        expect(left).toEqual(Uint8Array.of(7));
    }
    expect(new DrawError('out_of_range').message).toBe(
        'no key was drawn: none of 4 draws was a scalar of the curve',
    );
});

test('a key is drawn from the host where no source is given', async () => {
    for (const kind of ['ec_p256', 'ec_p384', 'ed25519'] as const) {
        const key = await drawn(kind);
        expect(key.kind()).toBe(kind);
        await expect(publicOf(key)).resolves.toBeDefined();
    }
});

test("the draws a scalar takes are the Rust crate's, and each refused is wiped", () => {
    expect(tables('crypto-rustcrypto')['DRAWN']).toEqual({
        most_scalar_draws: MOST_SCALAR_DRAWS,
        rsa_bits: RSA_DRAWN_BITS,
        rsa_exponent: RSA_DRAWN_EXPONENT,
    });
    const handed: Uint8Array[] = [];
    const random = (into: Uint8Array): void => {
        into.fill(0xff);
        handed.push(into);
    };
    expect(() => drawnUntil(random, 32, (scalar) => isScalar('P-256', scalar))).toThrow(DrawError);
    expect(handed).toHaveLength(MOST_SCALAR_DRAWS);
    for (const draw of handed) {
        expect(draw).toEqual(new Uint8Array(32));
    }
});

test('an RSA key drawn is of its size and exponent, reads back as itself and signs', async () => {
    const key = await drawnRsa(2048);
    expect(key.kind()).toBe('rsa');
    expect(key.name()).toBeUndefined();
    const half = await publicOf(key);
    expect(half.bits()).toBe(2048);
    expect(half.material()).toMatchObject({ kind: 'rsa', exponent: Uint8Array.of(1, 0, 1) });
    expect(half.takes()).toBe(true);
    const again = PrivateKey.fromPkcs8(SecretBytes.of(key.exposePkcs8()));
    expect(again.exposePkcs8()).toEqual(key.exposePkcs8());
    const message = new TextEncoder().encode('a message');
    const signature = await sign('RsaPssSha256', key, message);
    expect(await verify('RsaPssSha256', half, message, signature)).toBe(true);
    // Two keys drawn are two keys.
    expect((await drawnRsa(2048)).exposePkcs8()).not.toEqual(key.exposePkcs8());
});

test('an RSA key of a size that is not drawn is refused', async () => {
    for (const bits of [0, 1024, 2047, 2049, 6144, 16384, 2048.5]) {
        await expect(drawnRsa(bits)).rejects.toMatchObject({
            name: 'DrawError',
            kind: 'unsupported_bits',
            message:
                'an RSA key of that size is not drawn: one of 2048, 3072, 4096 or 8192 bits is',
        });
    }
});

test('a number of a JWK is read as base64url without padding, and is none otherwise', () => {
    expect(coordinate('-_8')).toEqual(Uint8Array.of(0xfb, 0xff));
    expect(coordinate('AQAB')).toEqual(Uint8Array.of(1, 0, 1));
    for (const wrong of ['+/8', '-_8=', '-_9', 'AQ AB', undefined, 7]) {
        expect(coordinate(wrong), String(wrong)).toEqual(new Uint8Array());
    }
});
