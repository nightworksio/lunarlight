import { lossy } from '@nightworksio/lunarlight-shared';
import { fromBase64url } from '@nightworksio/lunarlight-encoding';
import { ALGORITHMS, type Algorithm, KeyError, jwsNameOf } from '@nightworksio/lunarlight-crypto';
import { Secret } from '@nightworksio/lunarlight-secret';
import { afterEach, describe, expect, test, vi } from 'vitest';

import { Assertion, JwkSigner, type Signer, Unsigned } from '../src/index.ts';

const subtle = crypto.subtle;

afterEach(() => {
    vi.restoreAllMocks();
});

/** A fresh private key of `algorithm`, as a JWK. */
async function jwk(
    algorithm: RsaHashedKeyGenParams | EcKeyGenParams | AlgorithmIdentifier,
): Promise<JsonWebKey> {
    const pair = (await subtle.generateKey(algorithm, true, ['sign', 'verify'])) as CryptoKeyPair;
    const written = await subtle.exportKey('jwk', pair.privateKey);
    delete written.key_ops;
    delete written.ext;
    delete written.alg;
    return written;
}

const rsa = (bits: number) =>
    jwk({
        name: 'RSASSA-PKCS1-v1_5',
        modulusLength: bits,
        publicExponent: new Uint8Array([1, 0, 1]),
        hash: 'SHA-256',
    });

/** Whether `signature` is the one `key`'s public half takes for `input` under `algorithm`. */
async function verified(
    key: JsonWebKey,
    algorithm: Algorithm,
    input: Uint8Array<ArrayBuffer>,
    signature: Uint8Array<ArrayBuffer>,
) {
    const jws = jwsNameOf(algorithm) ?? '';
    const bits = jws.slice(2);
    const schemes: Record<
        string,
        [Parameters<SubtleCrypto['importKey']>[2], Parameters<SubtleCrypto['verify']>[0]]
    > = {
        HS: [{ name: 'HMAC', hash: `SHA-${bits}` }, 'HMAC'],
        RS: [{ name: 'RSASSA-PKCS1-v1_5', hash: `SHA-${bits}` }, 'RSASSA-PKCS1-v1_5'],
        PS: [
            { name: 'RSA-PSS', hash: `SHA-${bits}` },
            { name: 'RSA-PSS', saltLength: Number(bits) / 8 },
        ],
        ES: [
            { name: 'ECDSA', namedCurve: `P-${bits}` },
            { name: 'ECDSA', hash: `SHA-${bits}` },
        ],
        Ed: ['Ed25519', 'Ed25519'],
    };
    const [imported, used] = schemes[jws.slice(0, 2)] ?? ['Ed25519', 'Ed25519'];
    const half = { ...key };
    if (half.kty !== 'oct') {
        delete half.d;
    }
    const verifying = await subtle.importKey('jwk', half, imported, false, ['verify']);
    return subtle.verify(used, verifying, signature, input);
}

const input = new Uint8Array([1, 2, 3]);
const failedWith = async (signing: Promise<unknown>) => {
    try {
        await signing;
    } catch (thrown) {
        return thrown instanceof Unsigned ? thrown.kind : String(thrown);
    }
    return undefined;
};

describe('a JWK signer', () => {
    test('signs with each algorithm', async () => {
        const keys = {
            oct: { kty: 'oct', k: 'c2VjcmV0LWtleS1vZi10aGlydHktdHdvLWJ5dGVzISE' },
            RSA: await rsa(2048),
            'P-256': await jwk({ name: 'ECDSA', namedCurve: 'P-256' }),
            'P-384': await jwk({ name: 'ECDSA', namedCurve: 'P-384' }),
            Ed25519: await jwk({ name: 'Ed25519' }),
        };
        // An algorithm JWS does not name signs no token.
        for (const algorithm of ALGORITHMS.filter((one) => jwsNameOf(one) !== undefined)) {
            const jws = jwsNameOf(algorithm) ?? '';
            const key = jws.startsWith('HS')
                ? keys.oct
                : jws.startsWith('ES')
                  ? keys[`P-${jws.slice(2)}` as 'P-256']
                  : algorithm === 'Ed25519'
                    ? keys.Ed25519
                    : keys.RSA;
            const signature = await JwkSigner.of(Secret.of(JSON.stringify(key))).sign(
                algorithm,
                input,
            );
            expect([
                algorithm,
                await verified(key, algorithm, input, new Uint8Array(signature)),
            ]).toEqual([algorithm, true]);
            if (algorithm === 'EcdsaP384Sha384') {
                expect(signature).toHaveLength(96);
            }
        }
    });

    test('is made of a JWK read as the Rust crate reads it', () => {
        for (const [written, kind] of [
            ['', 'json'],
            ['null', 'json'],
            ['[]', 'json'],
            ['{}', 'json'],
            ['{"kty":"oct"}', 'json'],
            ['{"kty":"oct","k":1}', 'json'],
            ['{"kty":"oct","k":"a2V5","use":1}', 'json'],
            ['{"kty":"no","k":"a"}', 'unsupported'],
            ['{"kty":"oct","k":"!"}', 'encoding'],
            ['{"kty":"RSA","n":"AQ","e":"AQAB","d":"AQ"}', 'invalid'],
            ['{"kty":"RSA","n":"A","e":"AQAB","d":"AQ"}', 'encoding'],
        ]) {
            expect(() => JwkSigner.of(Secret.named('SIGNING_JWK', written ?? '')), written).toThrow(
                expect.objectContaining({ kind, secretName: 'SIGNING_JWK' }),
            );
        }
        expect(() => JwkSigner.of(Secret.of('{}'))).toThrow(KeyError);
        expect(() => JwkSigner.of(Secret.of('{}'))).toThrow(TypeError);
    });

    test('is made of a key that signs', async () => {
        const half = await jwk({ name: 'ECDSA', namedCurve: 'P-256' });
        delete half.d;
        expect(() => JwkSigner.of(Secret.of(JSON.stringify(half)))).toThrow(
            new TypeError('the JWK is a public key, which signs nothing'),
        );
    });

    test('refuses a key of another kind than the algorithm takes', async () => {
        const oct = JwkSigner.of(Secret.of('{"kty":"oct","k":"a2V5"}'));
        expect(await failedWith(oct.sign('RsaPkcs1Sha256', input))).toBe('wrong_key');
        await expect(oct.sign('RsaPkcs1Sha256', input)).rejects.toMatchObject({
            name: 'Unsigned',
            message: 'the key is not a key RS256 signs with',
        });
        const p256 = JwkSigner.of(
            Secret.of(JSON.stringify(await jwk({ name: 'ECDSA', namedCurve: 'P-256' }))),
        );
        expect(await failedWith(p256.sign('EcdsaP384Sha384', input))).toBe('wrong_key');
        expect(await failedWith(p256.sign('Ed25519', input))).toBe('wrong_key');
    });

    test('refuses a key that is of the kind and is not one it signs with', async () => {
        expect(
            await failedWith(
                JwkSigner.of(Secret.of(JSON.stringify(await rsa(1024)))).sign(
                    'RsaPkcs1Sha256',
                    input,
                ),
            ),
        ).toBe('refused');
        await expect(
            JwkSigner.of(Secret.of(JSON.stringify(await rsa(1024)))).sign('RsaPkcs1Sha256', input),
        ).rejects.toMatchObject({
            message:
                'the key is refused here: its size, or a number in it, is not one this implementation signs with',
        });
        // Past 4096 bits a key is taken, as every implementation takes one up to 8192.
        expect(
            await JwkSigner.of(Secret.of(JSON.stringify(await rsa(4104)))).sign(
                'RsaPssSha256',
                input,
            ),
        ).toHaveLength(513);
        const one = await jwk({ name: 'ECDSA', namedCurve: 'P-256' });
        const other = await jwk({ name: 'ECDSA', namedCurve: 'P-256' });
        const mixed = JwkSigner.of(Secret.of(JSON.stringify({ ...one, x: other.x, y: other.y })));
        expect(await failedWith(mixed.sign('EcdsaP256Sha256', input))).toBe('refused');
        const ed = await jwk({ name: 'Ed25519' });
        const another = await jwk({ name: 'Ed25519' });
        const swapped = JwkSigner.of(Secret.of(JSON.stringify({ ...ed, x: another.x })));
        expect(await failedWith(swapped.sign('Ed25519', input))).toBe('refused');
    });

    test('refuses a key of a curve whose public half does not verify what it signed', async () => {
        const key = JwkSigner.of(Secret.of(JSON.stringify(await jwk({ name: 'Ed25519' }))));
        const p256 = JwkSigner.of(
            Secret.of(JSON.stringify(await jwk({ name: 'ECDSA', namedCurve: 'P-256' }))),
        );
        vi.spyOn(subtle, 'verify').mockResolvedValue(false);
        expect(await failedWith(key.sign('Ed25519', input))).toBe('refused');
        expect(await failedWith(p256.sign('EcdsaP256Sha256', input))).toBe('refused');
    });
});

describe('an assertion', () => {
    const at = new Date('2027-01-15T08:00:00.900Z');
    const made = Assertion.of('app', 'app', 'https://login.example/token', at, 300);
    const decoded = (part: string | undefined) =>
        lossy(fromBase64url(part ?? '') ?? new Uint8Array());

    test('is written in one order, with no space', () => {
        const [header, claims] = made
            .id('j1')
            .keyId('k1')
            .claim('scope', 'a "b"\\\n\u0001é')
            .claim('x', '\b\t\f\r')
            .signingInput('RsaPkcs1Sha256')
            .split('.');
        expect(decoded(header)).toBe('{"alg":"RS256","typ":"JWT","kid":"k1"}');
        expect(decoded(claims)).toBe(
            '{"iss":"app","sub":"app","aud":"https://login.example/token","iat":1800000000,"exp":1800000300,' +
                '"jti":"j1","scope":"a \\"b\\"\\\\\\n\\u0001é","x":"\\b\\t\\f\\r"}',
        );
        expect(decoded(made.signingInput('HmacSha256').split('.')[0])).toBe(
            '{"alg":"HS256","typ":"JWT"}',
        );
    });

    test('is written in the order its caller names', () => {
        const ordered = Assertion.of(
            'robot',
            'user',
            'https://oauth2.example/token',
            at,
            3600,
        ).claim('scope', 'mail.send');
        const claims = (assertion: Assertion) =>
            decoded(assertion.signingInput('RsaPkcs1Sha256').split('.')[1]);
        expect(claims(ordered.order(['iss', 'scope', 'aud', 'exp', 'iat', 'sub']))).toBe(
            '{"iss":"robot","scope":"mail.send","aud":"https://oauth2.example/token",' +
                '"exp":1800003600,"iat":1800000000,"sub":"user"}',
        );
        // What the order does not name follows it as it was, and a name it does not write is passed over.
        expect(claims(ordered.order(['scope', 'jti', 'exp']))).toBe(
            '{"scope":"mail.send","exp":1800003600,"iss":"robot","sub":"user",' +
                '"aud":"https://oauth2.example/token","iat":1800000000}',
        );
        expect(() => ordered.order(['iss', 'sub', 'iss']).signingInput('RsaPkcs1Sha256')).toThrow(
            expect.objectContaining({ kind: 'bad_setting' }),
        );
    });

    test('counts its seconds down before 1970 too', () => {
        const claims = (when: Date) =>
            decoded(Assertion.of('a', 'b', 'c', when, 0).signingInput('HmacSha256').split('.')[1]);
        expect(claims(new Date(-1500))).toContain('"iat":-2,');
        expect(claims(new Date(-500))).toContain('"iat":-1,');
        expect(claims(new Date(-0))).toContain('"iat":0,');
        expect(claims(new Date(500))).toContain('"iat":0,');
    });

    test('is refused where it cannot be written', () => {
        const kind = (written: () => unknown) => {
            try {
                written();
            } catch (failed) {
                return (failed as { kind?: unknown }).kind;
            }
            return undefined;
        };
        const of = (issuer: string, lasts: number, when = at) =>
            Assertion.of(issuer, 'b', 'c', when, lasts);
        expect(kind(() => of('', 1).signingInput('HmacSha256'))).toBe('bad_setting');
        expect(kind(() => Assertion.of('a', '', 'c', at, 1).signingInput('HmacSha256'))).toBe(
            'bad_setting',
        );
        expect(kind(() => Assertion.of('a', 'b', '', at, 1).signingInput('HmacSha256'))).toBe(
            'bad_setting',
        );
        for (const written of ['iss', 'sub', 'aud', 'iat', 'exp', 'jti']) {
            expect(kind(() => of('a', 1).claim(written, '1').signingInput('HmacSha256'))).toBe(
                'bad_setting',
            );
        }
        // An algorithm JWS gives no name is refused as a setting.
        expect(kind(() => of('a', 1).signingInput('RsaPkcs1Sha1'))).toBe('bad_setting');
        expect(
            kind(() => of('a', 1).claim('x', '1').claim('x', '2').signingInput('HmacSha256')),
        ).toBe('bad_setting');
        expect(kind(() => of('a', -1).signingInput('HmacSha256'))).toBe('bad_setting');
        expect(kind(() => of('a', 1.5).signingInput('HmacSha256'))).toBe('bad_setting');
        expect(kind(() => of('a', 1, new Date(Number.NaN)).signingInput('HmacSha256'))).toBe(
            'bad_setting',
        );
        expect(
            kind(() => of('a', 1, new Date(253_402_207_200_000)).signingInput('HmacSha256')),
        ).toBe('bad_setting');
        expect(
            kind(() => of('a', 0, new Date(253_402_207_200_000)).signingInput('HmacSha256')),
        ).toBeUndefined();
        expect(
            kind(() => of('a', 0, new Date(-377_705_023_202_000)).signingInput('HmacSha256')),
        ).toBe('bad_setting');
        expect(
            kind(() => of('a', 1, new Date(-377_705_023_202_000)).signingInput('HmacSha256')),
        ).toBeUndefined();
    });

    test('is signed, or names why it is not', async () => {
        const signed = await made.sign(
            JwkSigner.of(Secret.of('{"kty":"oct","k":"a2V5"}')),
            'HmacSha256',
        );
        expect(signed.expose().split('.')).toHaveLength(3);
        expect(signed.toString()).toBe('[REDACTED]');
        const throwing = (thrown: Error): Signer => ({
            sign: () => Promise.reject(thrown),
        });
        await expect(
            made.sign(throwing(new Unsigned('unsupported', 'no')), 'HmacSha256'),
        ).rejects.toMatchObject({
            kind: 'unsigned',
            crypto: 'unsupported',
        });
        await expect(
            made.sign(throwing(new Error('the key store at secret-host said no')), 'HmacSha256'),
        ).rejects.toMatchObject({
            kind: 'unsigned',
            crypto: undefined,
            message: 'the assertion could not be signed',
        });
        await expect(made.sign(throwing(new Error('x')), 'HmacSha256')).rejects.not.toHaveProperty(
            'message',
            'x',
        );
    });
});
