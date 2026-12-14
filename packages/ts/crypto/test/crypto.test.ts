import { inspect } from 'node:util';

import { type Bytes, fromBase64, hex } from '@nightworksio/lunarlight-bytes';
import { Secret, SecretBytes } from '@nightworksio/lunarlight-secret';
import { describe, expect, test } from 'vitest';

import {
    BIT_STRING,
    CONTEXT_0,
    CONTEXT_1,
    EC_PUBLIC_KEY,
    ED25519,
    NULL,
    OCTET_STRING,
    P256,
    P384,
    RSA_ENCRYPTION,
    Reader,
    SEQUENCE,
    armour,
    integer,
    oid,
    write,
} from '../src/der.ts';
import { naming } from '../src/error.ts';
import { sealingInfo } from '../src/sealing.ts';
import {
    ALGORITHMS,
    FEWEST_RSA_BITS,
    coseOf,
    fromCose,
    nameOf,
    signs,
    Jwk,
    KeyError,
    MOST_KEY_BYTES,
    MOST_RSA_BITS,
    MOST_TEXT_BYTES,
    PrivateKey,
    PublicKey,
    SharedKey,
    VapidKey,
    base64url,
    curveLength,
    curveOf,
    fits,
    fromBase64url,
    fromHex,
    fromHttp,
    fromJws,
    hashOf,
    httpNameOf,
    jwsNameOf,
    keyOf,
    kindOf,
    signatureFromDer,
    signatureToDer,
} from '../src/index.ts';
import { leftovers } from '../../tools/leftovers.ts';

/** RFC 8037's key, appendix A. */
const SEED = 'nWGxne_9WmC6hEr0kuwsxERJxWl7MmkZcDusAxyuf2A';
const X = '11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo';
/** RFC 8410's key, section 10.3, as PKCS#8. */
const PKCS8 = 'MC4CAQAwBQYDK2VwBCIEINTuctv5E1hK1bbY8fdp+K06/nwoy/HU++CXqI9EdVhC';

const okp = (more: object = {}) => JSON.stringify({ kty: 'OKP', crv: 'Ed25519', x: X, ...more });
const bytes = (...values: number[]): Bytes => Uint8Array.from(values);
const repeated = (value: number, length: number): Bytes => new Uint8Array(length).fill(value);
const decoded = (text: string): Bytes => fromBase64(text) ?? new Uint8Array();
const sequence = (...parts: Bytes[]): Bytes => write(SEQUENCE, ...parts);

/** What `read` throws, by its kind, or nothing where it reads. */
function refused(read: () => unknown): string | undefined {
    try {
        read();
    } catch (error) {
        if (error instanceof KeyError) {
            return error.kind;
        }
        throw error;
    }
    return undefined;
}

describe('algorithms', () => {
    test('an algorithm is named as JWS and HTTP Message Signatures name it', () => {
        expect(fromJws('Ed25519')).toBe('Ed25519');
        expect(fromJws('EdDSA')).toBe('Ed25519');
        expect(ALGORITHMS.flatMap((algorithm) => jwsNameOf(algorithm) ?? [])).toEqual([
            'HS256',
            'HS384',
            'HS512',
            'RS256',
            'RS384',
            'RS512',
            'PS256',
            'PS384',
            'PS512',
            'ES256',
            'ES384',
            'EdDSA',
        ]);
        for (const algorithm of ALGORITHMS) {
            const named = jwsNameOf(algorithm);
            expect(named === undefined ? undefined : fromJws(named)).toBe(
                named === undefined ? undefined : algorithm,
            );
        }
        expect(ALGORITHMS.filter((algorithm) => jwsNameOf(algorithm) === undefined)).toEqual([
            'RsaPkcs1Sha1',
            'EcdsaP256Sha384',
            'EcdsaP384Sha256',
            'MlDsa44',
            'MlDsa65',
            'MlDsa87',
        ]);
        expect(ALGORITHMS.map(nameOf).slice(-6)).toEqual(
            ['ES256', 'ES384 on P-256', 'ES256 on P-384', 'ES384', 'EdDSA', 'ML-DSA-44']
                .concat(['ML-DSA-65', 'ML-DSA-87'])
                .slice(-6),
        );
        expect(nameOf('RsaPkcs1Sha1')).toBe('RS1');
        for (const name of ['RS1', 'ML-DSA-44', 'ES384 on P-256']) {
            expect(fromJws(name)).toBeUndefined();
        }
        expect(fromJws('eddsa')).toBeUndefined();
        const named = ALGORITHMS.flatMap((algorithm) => httpNameOf(algorithm) ?? []);
        expect(named).toEqual([
            'hmac-sha256',
            'rsa-v1_5-sha256',
            'rsa-pss-sha512',
            'ecdsa-p256-sha256',
            'ecdsa-p384-sha384',
            'ed25519',
        ]);
        for (const name of named) {
            expect(httpNameOf(fromHttp(name) ?? 'HmacSha384')).toBe(name);
        }
        expect(fromHttp('rsa-pss-sha256')).toBeUndefined();
    });

    test('an algorithm takes one kind of key and hashes with one hash', () => {
        expect(ALGORITHMS.map(keyOf)).toEqual([
            'shared',
            'shared',
            'shared',
            'rsa',
            'rsa',
            'rsa',
            'rsa',
            'rsa',
            'rsa',
            'rsa',
            'ec_p256',
            'ec_p256',
            'ec_p384',
            'ec_p384',
            'ed25519',
            'ml_dsa_44',
            'ml_dsa_65',
            'ml_dsa_87',
        ]);
        expect(ALGORITHMS.map(hashOf).join()).toBe(
            'SHA-256,SHA-384,SHA-512,SHA-256,SHA-384,SHA-512,SHA-1,SHA-256,SHA-384,SHA-512,SHA-256,SHA-384,SHA-256,SHA-384,SHA-512,SHAKE256,SHAKE256,SHAKE256',
        );
        expect(fits('EcdsaP384Sha256', 'ec_p384')).toBe(true);
        expect(fits('MlDsa44', 'ml_dsa_65')).toBe(false);
        expect(fits('EcdsaP384Sha384', 'ec_p384')).toBe(true);
        expect(fits('EcdsaP384Sha384', 'ec_p256')).toBe(false);
    });

    test('an algorithm COSE registers is numbered as it numbers it', () => {
        const numbered = ALGORITHMS.flatMap((algorithm) => {
            const number = coseOf(algorithm);
            return number === undefined ? [] : [[algorithm, number] as const];
        });
        expect(numbered.map(([, number]) => number)).toEqual([
            5, 6, 7, -257, -258, -259, -65535, -37, -38, -39, -7, -35, -8, -48, -49, -50,
        ]);
        for (const [algorithm, number] of numbered) {
            expect(fromCose(number)).toBe(algorithm);
        }
        expect([fromCose(-9), fromCose(-51), fromCose(-19)]).toEqual([
            'EcdsaP256Sha256',
            'EcdsaP384Sha384',
            'Ed25519',
        ]);
        for (const number of [0, -1, -36, -47, -52, -260, -65534, 1, 4, 8]) {
            expect(fromCose(number)).toBeUndefined();
        }
        expect(ALGORITHMS.filter((algorithm) => !signs(algorithm))).toEqual([
            'RsaPkcs1Sha1',
            'MlDsa44',
            'MlDsa65',
            'MlDsa87',
        ]);
    });

    test('a kind names its curve', () => {
        expect(kindOf('P-256')).toBe('ec_p256');
        expect(kindOf('P-384')).toBe('ec_p384');
        expect(curveOf('ec_p256')).toBe('P-256');
        expect(curveOf('ec_p384')).toBe('P-384');
        expect(curveOf('rsa')).toBeUndefined();
        expect(curveLength('P-256')).toBe(32);
        expect(curveLength('P-384')).toBe(48);
    });
});

test('base64url is read in the one spelling an encoder writes', () => {
    expect(base64url(bytes(0xfb, 0xff))).toBe('-_8');
    expect(fromBase64url('-_8')).toEqual(bytes(0xfb, 0xff));
    expect(fromBase64url('')).toEqual(new Uint8Array());
    for (const written of ['-_8=', '+/8', '-_9', 'A', 'AA A', 'AA\n']) {
        expect(fromBase64url(written), written).toBeUndefined();
    }
});

test('an error says why and names the secret but never the key', () => {
    const error = new KeyError('armour', 'SIGNING_KEY');
    expect(error).toBeInstanceOf(TypeError);
    expect(error.name).toBe('KeyError');
    expect(error.message).toBe(
        'the key SIGNING_KEY cannot be read: it is not one PEM block of a key, with nothing around it but whitespace',
    );
    expect(new KeyError('too_large').message).toBe(
        'the key cannot be read: it is larger than a key is read',
    );
    // Each reason, as the crate's `Reason` says it.
    for (const [reason, says] of [
        ['encoding', 'its bytes are not written as the structure of a key is'],
        ['json', 'it is not a JWK of a key type with every member that type needs'],
        ['unsupported', 'it is of an algorithm, a curve or a type that is not read here'],
        ['invalid', 'a value in it has a length or a size that no key of its type has'],
    ] as const) {
        expect(new KeyError(reason).message).toBe(`the key cannot be read: ${says}`);
    }
    try {
        PrivateKey.fromPem(Secret.named('SIGNING_KEY', 'no key'));
        expect.unreachable();
    } catch (refusal) {
        expect(refusal).toBeInstanceOf(KeyError);
        expect((refusal as KeyError).secretName).toBe('SIGNING_KEY');
        expect(String(refusal)).not.toContain('no key');
    }
});

test('only a refusal of the key is named after its secret, and any other error is thrown as it is', () => {
    const other = new RangeError('not about the key');
    expect(() =>
        naming('SIGNING_KEY', () => {
            throw other;
        }),
    ).toThrow(other);
    expect(naming('SIGNING_KEY', () => 1)).toBe(1);
});

describe('secrets', () => {
    test('a private key is never shown', () => {
        const der = decoded(PKCS8);
        const key = PrivateKey.fromPkcs8(SecretBytes.named('SIGNING_KEY', der));
        const seed = hex(der.subarray(-32));
        for (const shown of [
            String(key),
            JSON.stringify(key),
            inspect(key),
            inspect(key, { showHidden: true, customInspect: false }),
        ]) {
            expect(shown).not.toContain(seed);
            expect(shown).not.toContain(PKCS8.slice(-20));
        }
        expect(String(key)).toBe('[REDACTED:SIGNING_KEY]');
        expect(JSON.stringify({ key })).toBe('{"key":"[REDACTED:SIGNING_KEY]"}');
        expect(inspect(key)).toBe('[REDACTED:SIGNING_KEY]');
        expect(Object.keys(key)).toEqual([]);
        expect(key.name()).toBe('SIGNING_KEY');
        expect(key.toPem().name).toBe('SIGNING_KEY');
        expect(String(PrivateKey.fromPkcs8(SecretBytes.of(der)))).toBe('[REDACTED]');
        expect(hex(key.exposePkcs8())).toBe(hex(der));
        // What is handed out is a copy, which wiping does not reach the key through.
        key.exposePkcs8().fill(0);
        expect(hex(key.exposePkcs8())).toBe(hex(der));
        der.fill(0);
        expect(hex(key.exposePkcs8())).not.toBe(hex(der));
    });

    test('a shared key is never shown and is never empty', () => {
        const key = SharedKey.fromText(Secret.named('HMAC_KEY', 'hunter2'));
        for (const shown of [String(key), JSON.stringify(key), inspect(key)]) {
            expect(shown).not.toContain('hunter2');
        }
        expect(String(key)).toBe('[REDACTED:HMAC_KEY]');
        expect(JSON.stringify(key)).toBe('"[REDACTED:HMAC_KEY]"');
        expect(inspect(key)).toBe('[REDACTED:HMAC_KEY]');
        expect(key.name()).toBe('HMAC_KEY');
        expect(new TextDecoder().decode(key.exposeBytes())).toBe('hunter2');
        key.exposeBytes().fill(0);
        expect(new TextDecoder().decode(key.exposeBytes())).toBe('hunter2');
        expect(refused(() => SharedKey.of(SecretBytes.of(new Uint8Array())))).toBe('invalid');
        expect(() => SharedKey.fromText(Secret.named('EMPTY', ''))).toThrow(
            expect.objectContaining({ secretName: 'EMPTY' }),
        );
    });

    test('a JWK with a private key shows its kind and never its key', () => {
        const jwk = Jwk.readSecret(Secret.named('JWK', okp({ d: SEED, kid: 'one' })));
        for (const shown of [String(jwk), JSON.stringify(jwk), inspect(jwk)]) {
            expect(shown).not.toContain(SEED);
        }
        expect(String(jwk)).toBe('Jwk { kind: ed25519, id: one }');
        expect(String(Jwk.read(okp()))).toBe('Jwk { kind: ed25519, id: - }');
        expect(jwk.private()?.name()).toBe('JWK');
        expect(jwk.signing()).toBe(jwk.private());
        expect(jwk.verifying()).toBe(jwk.public());
        expect(jwk.shared()).toBeUndefined();
        expect(jwk.kind()).toBe('ed25519');
    });
});

describe('a JWK', () => {
    test('says what it is for', () => {
        const jwk = Jwk.read(okp({ kid: 'one', alg: 'EdDSA', use: 'sig' }));
        expect([jwk.id(), jwk.algorithm(), jwk.usage()]).toEqual(['one', 'EdDSA', 'sig']);
        expect(jwk.private()).toBeUndefined();
        expect(jwk.signing()).toBeUndefined();
        expect(jwk.fits('Ed25519')).toBe(true);
        expect(jwk.fits('EcdsaP256Sha256')).toBe(false);
        expect(Jwk.read(okp({ alg: 'Ed25519' })).fits('Ed25519')).toBe(true);
        expect(Jwk.read(okp({ alg: 'RS256' })).fits('Ed25519')).toBe(false);
        expect(Jwk.read(okp({ use: 'enc' })).fits('Ed25519')).toBe(false);
        expect(Jwk.read(new TextEncoder().encode(okp())).fits('Ed25519')).toBe(true);
        expect(Jwk.read(okp()).id()).toBeUndefined();

        const shared = Jwk.readSecret(Secret.named('HMAC', '{"kty":"oct","k":"aHVudGVyMg"}'));
        expect(shared.kind()).toBe('shared');
        expect(new TextDecoder().decode(shared.shared()?.exposeBytes())).toBe('hunter2');
        expect(shared.shared()?.name()).toBe('HMAC');
        expect(shared.signing()).toBe(shared.shared());
        expect(shared.verifying()).toBe(shared.shared());
        expect(shared.public()).toBeUndefined();
        expect(shared.fits('HmacSha384')).toBe(true);
    });

    const p256 = (more: object) =>
        JSON.stringify({
            kty: 'EC',
            crv: 'P-256',
            x: base64url(repeated(1, 32)),
            y: base64url(repeated(1, 32)),
            ...more,
        });

    test.each([
        ['json', '[]'],
        ['json', 'null'],
        ['json', '{'],
        ['json', '{"kty":"oct","k":"AA","kid":"\\ud800"}'],
        ['json', '{"kty":"oct","k":"AA","kid":"\\udc00"}'],
        ['json', '{"kty":"oct","k":"AA","n":1e400}'],
        ['json', '{"kty":"oct","k":"AA","n":-1e400}'],
        ['json', `{"kty":"oct","k":"AA","x":${'['.repeat(127)}${']'.repeat(127)}}`],
        ['json', okp({ kid: 1 })],
        ['json', okp({ alg: null })],
        ['json', okp({ use: [] })],
        ['json', '{"x":"AA"}'],
        ['unsupported', '{"kty":"oops"}'],
        ['json', '{"kty":"OKP","x":"AA"}'],
        ['unsupported', '{"kty":"OKP","crv":"X25519","x":"AA"}'],
        ['invalid', '{"kty":"OKP","crv":"Ed25519","x":"AA"}'],
        ['encoding', '{"kty":"OKP","crv":"Ed25519","x":"A+"}'],
        ['invalid', okp({ d: 'AA' })],
        ['json', '{"kty":"EC","x":"AA","y":"AA"}'],
        ['unsupported', '{"kty":"EC","crv":"P-521","x":"AA","y":"AA"}'],
        ['json', '{"kty":"EC","crv":"P-256","x":"AA"}'],
        ['invalid', p256({ y: 'AA' })],
        ['invalid', p256({ x: 'AA' })],
        ['invalid', p256({ d: 'AA' })],
        ['invalid', '{"kty":"oct","k":""}'],
        ['json', '{"kty":"oct","k":1}'],
        ['json', '{"kty":"RSA","n":"AQ"}'],
        ['unsupported', '{"kty":"RSA","n":"AQAB","e":"AQ","d":"AQ","oth":[]}'],
        [
            'encoding',
            '{"kty":"RSA","n":"AQAB","e":"AQ","d":"AQ","p":"=","q":"AQ","dp":"AQ","dq":"AQ","qi":"AQ"}',
        ],
        [
            'unsupported',
            '{"kty":"RSA","n":"AQAB","e":"AQ","d":"AQ","p":"AQ","q":"AQ","dp":"AQ","dq":"AQ"}',
        ],
        ['invalid', '{"kty":"RSA","n":"AA","e":"AQ"}'],
        ['too_large', okp().padEnd(MOST_TEXT_BYTES + 1)],
        ['json', '﻿{"kty":"oct","k":"AA"}'],
    ])('that is no key is refused as %s: %#', (kind, json) => {
        expect(refused(() => Jwk.read(json))).toBe(kind);
        expect(() => Jwk.readSecret(Secret.named('JWK', json))).toThrow(
            expect.objectContaining({ secretName: 'JWK' }),
        );
    });

    test('of no UTF-8 is refused', () => {
        expect(refused(() => Jwk.read(bytes(0x7b, 0xff, 0x7d)))).toBe('json');
    });

    test('nested as deep as the Rust crate reads is read', () => {
        const deep = `{"kty":"oct","k":"AA","x":${'['.repeat(126)}"]}"${']'.repeat(126)},"y":"\\"["}`;
        expect(Jwk.read(deep).kind()).toBe('shared');
    });

    test('of an RSA key with zeros for its numbers is read as PKCS#1 writes them', () => {
        const jwk = Jwk.read(
            '{"kty":"RSA","n":"AQAB","e":"AQ","d":"","p":"AA","q":"AQ","dp":"AQ","dq":"AQ","qi":"AQ"}',
        );
        expect(jwk.private()?.kind()).toBe('rsa');
        expect(jwk.public()?.bits()).toBe(17);
    });

    test('of as many bytes as are read is read', () => {
        expect(Jwk.read(okp().padEnd(MOST_TEXT_BYTES)).kind()).toBe('ed25519');
    });
});

describe('a public key', () => {
    test('is refused where its numbers are none', () => {
        expect(refused(() => PublicKey.ed25519(repeated(1, 31)))).toBe('invalid');
        expect(refused(() => PublicKey.rsa(repeated(1, 2049), bytes(1)))).toBe('too_large');
        expect(
            PublicKey.rsa(Uint8Array.from([0, 0, ...repeated(0xff, 2048)]), bytes(0, 1)).bits(),
        ).toBe(16384);
        expect(refused(() => PublicKey.rsa(bytes(1), bytes(1, 1)))).toBe('invalid');
        expect(refused(() => PublicKey.rsa(bytes(1), bytes(0)))).toBe('invalid');
        expect(refused(() => PublicKey.ec('P-256', Uint8Array.from([2, ...repeated(1, 32)])))).toBe(
            'unsupported',
        );
        expect(refused(() => PublicKey.ec('P-256', Uint8Array.from([3, ...repeated(1, 32)])))).toBe(
            'unsupported',
        );
        expect(refused(() => PublicKey.ec('P-256', Uint8Array.from([2, ...repeated(1, 31)])))).toBe(
            'invalid',
        );
        expect(refused(() => PublicKey.ec('P-256', new Uint8Array()))).toBe('invalid');
        expect(refused(() => PublicKey.ec('P-256', Uint8Array.from([4, ...repeated(1, 63)])))).toBe(
            'invalid',
        );
        expect(refused(() => PublicKey.fromSpki(new Uint8Array(MOST_KEY_BYTES + 1)))).toBe(
            'too_large',
        );
        expect(refused(() => PublicKey.fromPkcs1(new Uint8Array(MOST_KEY_BYTES + 1)))).toBe(
            'too_large',
        );
        // As many bytes as a key may be are read, and are no key here.
        expect(refused(() => PublicKey.fromSpki(new Uint8Array(MOST_KEY_BYTES)))).toBe('encoding');
        expect(refused(() => PublicKey.fromPkcs1(new Uint8Array(MOST_KEY_BYTES)))).toBe('encoding');
        expect(
            refused(() => PrivateKey.fromPkcs1(SecretBytes.of(new Uint8Array(MOST_KEY_BYTES)))),
        ).toBe('encoding');
        // A point that opens with neither 4 nor a compressed point's sign, at either length.
        for (const length of [64, 32]) {
            expect(
                refused(() => PublicKey.ec('P-256', Uint8Array.from([5, ...repeated(1, length)]))),
            ).toBe('invalid');
        }
        expect(refused(() => PublicKey.fromPem(' '.repeat(MOST_TEXT_BYTES + 1)))).toBe('too_large');
        expect(refused(() => PublicKey.fromPem('é'.repeat(MOST_TEXT_BYTES / 2 + 1)))).toBe(
            'too_large',
        );
    });

    test('made from a Buffer holds a copy of it', () => {
        // `slice` of a Node Buffer is a view of its memory, not a copy.
        const written = decoded('11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=');
        const given = Buffer.from(written);
        const key = PublicKey.ed25519(given);
        given.fill(0);
        expect(key.material()).toEqual({ kind: 'ed25519', key: written });
    });

    test('says what it is made of', () => {
        const key = decoded('11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=');
        const ed25519 = PublicKey.ed25519(key);
        expect(ed25519.material()).toEqual({ kind: 'ed25519', key });
        expect(ed25519.toPkcs1()).toBeUndefined();
        expect(String(ed25519)).toBe('PublicKey { kind: ed25519, bits: 256 }');
        expect(ed25519.equals(PublicKey.rsa(bytes(1), bytes(1)))).toBe(false);
        expect(ed25519.equals(PublicKey.ed25519(repeated(1, 32)))).toBe(false);
        expect(ed25519.equals(PublicKey.ed25519(key))).toBe(true);
        // What is handed in and out is a copy, which changing does not reach the key through.
        key.fill(0);
        expect(ed25519.material()).not.toEqual({ kind: 'ed25519', key });
        const handed = ed25519.material();
        if (handed.kind === 'ed25519') {
            handed.key.fill(0);
        }
        expect(
            ed25519.equals(
                PublicKey.ed25519(decoded(X.replace(/-/g, '+').replace(/_/g, '/') + '=')),
            ),
        ).toBe(true);

        const point = Uint8Array.from([4, ...repeated(1, 48), ...repeated(2, 48)]);
        const ec = PublicKey.ec('P-384', point);
        expect(ec.material()).toEqual({ kind: 'ec', curve: 'P-384', point });
        expect(ec.bits()).toBe(384);
        expect(PublicKey.rsa(bytes(0, 1, 0), bytes(0, 3)).material()).toEqual({
            kind: 'rsa',
            modulus: bytes(1, 0),
            exponent: bytes(3),
        });
    });

    const ed25519 = [0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70];
    const key = [0x03, 0x21, 0x00, ...repeated(1, 32)];
    const rsa = [0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01];
    const ec = [0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01];
    // The RSA key of 11 and 3 in PKCS#1, as a key's BIT STRING.
    const pkcs1 = [0x03, 0x09, 0x00, 0x30, 0x06, 0x02, 0x01, 0x0b, 0x02, 0x01, 0x03];
    const info = (...parts: number[][]): number[] =>
        Array.from(sequence(...parts.map((part) => bytes(...part))));

    test.each([
        ['encoding', info(ed25519, key, [0])],
        ['encoding', info(ed25519, [0x03, 0x21, 0x01, ...repeated(1, 32)])],
        ['encoding', info(info([0x06, 0x03, 0x2b, 0x65, 0x70, 0x05, 0x00]), key)],
        ['encoding', info(ed25519, key, [0x05, 0x00])],
        ['encoding', info(key)],
        ['encoding', info([0x30, 0x05, 0x05, 0x03, 0x2b, 0x65, 0x70], key)],
        ['encoding', info(info(rsa, [0x05, 0x02, 0, 0]), pkcs1)],
        ['encoding', info(info(rsa, [0x05, 0x00, 0x05, 0x00]), pkcs1)],
        ['encoding', info(info(ec), [0x03, 0x01, 0x00])],
        ['encoding', info(info(ec, Array.from(oid(P384)), [0x05, 0x00]), [0x03, 0x01, 0x00])],
        [
            'unsupported',
            info(info(ec, [0x06, 0x05, 0x2b, 0x81, 0x04, 0x00, 0x23]), [0x03, 0x01, 0x00]),
        ],
        ['encoding', [0x30, 0x81, 0x2a, ...ed25519, ...key]],
        ['encoding', [0x30, 0x85, 0, 0, 0, 0, 0x2a, ...ed25519, ...key]],
        ['encoding', [0x30, 0x82, 0x00, 0x80]],
        ['encoding', [0x30, 0x80, ...ed25519, ...key, 0, 0]],
        ['encoding', [0x3f, 0x01, 0x00]],
        ['encoding', [0x30, 0x82, 0x01, 0x00, ...ed25519]],
        ['encoding', [0x30, 0x82, 0x01]],
        ['encoding', [0x30]],
        ['encoding', []],
    ])('that is no SubjectPublicKeyInfo is refused as %s: %#', (kind, der) => {
        expect(refused(() => PublicKey.fromSpki(Uint8Array.from(der)))).toBe(kind);
    });

    test('of RSA without parameters is the same key, and PKCS#1 is read strictly', () => {
        const pkcs1 = [0x30, 0x06, 0x02, 0x01, 0x0b, 0x02, 0x01, 0x03];
        const without = Uint8Array.from([
            0x30,
            0x18,
            0x30,
            0x0b,
            ...rsa,
            0x03,
            0x09,
            0x00,
            ...pkcs1,
        ]);
        const read = PublicKey.fromSpki(without);
        expect(read.equals(PublicKey.rsa(bytes(0x0b), bytes(3)))).toBe(true);
        expect(read.bits()).toBe(4);
        for (const der of [
            [...pkcs1, 0],
            [0x30, 0x03, 0x02, 0x01, 0x0b],
            [0x30, 0x09, 0x02, 0x01, 0x0b, 0x02, 0x01, 0x03, 0x02, 0x01, 0x01],
            [0x30, 0x07, 0x02, 0x02, 0x00, 0x0b, 0x02, 0x01, 0x03],
            [0x30, 0x06, 0x02, 0x01, 0x8b, 0x02, 0x01, 0x03],
            [0x30, 0x05, 0x02, 0x00, 0x02, 0x01, 0x03],
        ]) {
            expect(
                refused(() => PublicKey.fromPkcs1(Uint8Array.from(der))),
                hex(Uint8Array.from(der)),
            ).toBe('encoding');
        }
        const padded = PublicKey.fromPkcs1(
            Uint8Array.from([0x30, 0x07, 0x02, 0x02, 0x00, 0x8b, 0x02, 0x01, 0x03]),
        );
        expect(padded.equals(PublicKey.rsa(bytes(0x8b), bytes(3)))).toBe(true);
        expect(hex(padded.toPkcs1() ?? new Uint8Array())).toBe('30070202008b020103');
    });

    const body = 'MCowBQYDK2VwAyEA11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=';
    test.each([
        `a\n-----BEGIN PUBLIC KEY-----\n${body}\n-----END PUBLIC KEY-----`,
        `-----BEGIN PUBLIC KEY-----\n${body}\n-----END PUBLIC KEY-----\na`,
        `-----BEGIN PUBLIC KEY-----\n${body}\n-----END PRIVATE KEY-----`,
        `-----BEGIN PUBLIC KEY-----\n${body}\n`,
        `-----BEGIN PUBLIC KEY-----\n${body}\n-----END PUBLIC KEY`,
        '-----BEGIN PUBLIC KEY',
        `-----BEGIN PUBLIC KEY-----\nProc-Type: 4,ENCRYPTED\n${body}\n-----END PUBLIC KEY-----`,
        `-----BEGIN PUBLIC KEY-----\n-----\n${body}\n-----END PUBLIC KEY-----`,
        '-----BEGIN PUBLIC KEY-----\nAA==AAAA\n-----END PUBLIC KEY-----',
        '-----BEGIN PUBLIC KEY-----\nAAA\n-----END PUBLIC KEY-----',
        '-----BEGIN PUBLIC KEY-----\nAB==\n-----END PUBLIC KEY-----',
        '-----BEGIN PUBLIC KEY-----\né\n-----END PUBLIC KEY-----',
        `-----BEGIN CERTIFICATE-----\n${body}\n-----END CERTIFICATE-----`,
        '',
    ])('in a PEM block that is not one block of a key is refused: %#', (text) => {
        expect(refused(() => PublicKey.fromPem(text))).toBe('armour');
    });

    test('in a PEM block is read across its white space and written in lines', () => {
        const key = PublicKey.fromPem(
            ` \n-----BEGIN PUBLIC KEY-----\r\n MCowBQYDK2VwAyEA11qYAYKxCrfV\tS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=\f\n-----END PUBLIC KEY----- `,
        );
        expect(key.toJwk()).toContain(X);
        expect(key.toPem()).toBe(`-----BEGIN PUBLIC KEY-----\n${body}\n-----END PUBLIC KEY-----\n`);
        expect(
            refused(() =>
                PublicKey.fromPem('-----BEGIN PUBLIC KEY-----\n-----END PUBLIC KEY-----'),
            ),
        ).toBe('encoding');
        expect(
            refused(() => PublicKey.fromPem('-----BEGIN PUBLIC KEY----------END PUBLIC KEY-----')),
        ).toBe('encoding');
        const long = PublicKey.rsa(repeated(0xff, 256), bytes(1, 0, 1))
            .toPem()
            .split('\n');
        expect(long.slice(1, -3).every((line) => line.length === 64)).toBe(true);
    });
});

describe('a private key', () => {
    const algorithm = [0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70];
    const seed = [0x04, 0x22, 0x04, 0x20, ...repeated(1, 32)];
    const version = (number: number): Bytes => bytes(0x02, 0x01, number);
    const octets = (...parts: Bytes[]): Bytes => write(OCTET_STRING, ...parts);
    const ed25519 = sequence(oid(ED25519));
    const seeded = octets(octets(repeated(1, 32)));
    const ec = sequence(oid(EC_PUBLIC_KEY), oid(P256));
    const sec1 = (...parts: Bytes[]): Bytes => sequence(version(0), ec, octets(sequence(...parts)));
    const secret = octets(bytes(1));
    // A key each structure around it takes: the RSA key of eight small numbers, and an EC key of
    // a private value alone.
    const toy = bytes(
        ...[0x30, 0x1c, 0x02, 0x01, 0x00, 0x02, 0x02, 0x00, 0xc5, 0x02, 0x01, 0x03, 0x02, 0x01],
        ...[0x05, 0x02, 0x01, 0x07, 0x02, 0x01, 0x0b, 0x02, 0x01, 0x0d, 0x02, 0x01, 0x11, 0x02],
        ...[0x01, 0x13],
    );
    const scalar = octets(repeated(1, 32));

    test.each([
        ['encoding', sequence(version(2), ed25519, seeded)],
        ['encoding', sequence(ed25519, seeded)],
        ['encoding', sequence(bytes(0x02, 0x02, 0x00, 0x00), ed25519, seeded)],
        ['encoding', sequence(version(0), seeded)],
        ['encoding', sequence(version(0), ed25519)],
        ['encoding', sequence(version(0), ed25519, seeded, bytes(0x05, 0x00))],
        ['encoding', sequence(version(0), ed25519, seeded, bytes(0x81, 0x00))],
        ['invalid', sequence(version(0), ed25519, octets(octets(repeated(1, 31))))],
        ['encoding', sequence(version(0), ed25519, octets(write(NULL, repeated(1, 32))))],
        [
            'encoding',
            sequence(version(0), ed25519, octets(octets(repeated(1, 32)), bytes(0x05, 0x00))),
        ],
        ['encoding', sequence(version(0), sequence(oid(ED25519), bytes(0x05, 0x00)), seeded)],
        ['encoding', sequence(version(0), sequence(write(NULL, ED25519)), seeded)],
        ['unsupported', sequence(version(0), sequence(oid(bytes(0x2b, 0x65, 0x6e))), seeded)],
        [
            'encoding',
            sequence(
                version(0),
                sequence(oid(RSA_ENCRYPTION), bytes(0x05, 0x02, 0, 0)),
                octets(toy),
            ),
        ],
        [
            'encoding',
            sequence(
                version(0),
                sequence(oid(RSA_ENCRYPTION), bytes(0x05, 0x00, 0x05, 0x00)),
                octets(toy),
            ),
        ],
        [
            'encoding',
            sequence(version(0), sequence(oid(RSA_ENCRYPTION), bytes(0x05, 0x00)), octets()),
        ],
        ['encoding', sequence(version(0), sequence(oid(EC_PUBLIC_KEY)), octets())],
        [
            'encoding',
            sequence(
                version(0),
                sequence(oid(EC_PUBLIC_KEY), oid(P256), bytes(0x05, 0x00)),
                octets(sequence(version(1), scalar)),
            ),
        ],
        [
            'unsupported',
            sequence(
                version(0),
                sequence(oid(EC_PUBLIC_KEY), oid(bytes(0x2b, 0x81, 0x04, 0x00, 0x23))),
                octets(),
            ),
        ],
        ['encoding', sequence(version(0), ec, octets())],
        ['encoding', sec1(version(0), secret)],
        ['encoding', sec1(secret)],
        ['encoding', sec1(version(1), bytes(0x02, 0x01, 0x01))],
        ['invalid', sec1(version(1), secret)],
        ['invalid', sec1(version(1), secret, write(CONTEXT_0, oid(P384)))],
        ['invalid', sec1(version(1), scalar, write(CONTEXT_0, oid(P384)))],
        ['encoding', sec1(version(1), secret, write(CONTEXT_0, bytes(0x05, 0x00)))],
        ['encoding', sec1(version(1), secret, write(CONTEXT_0, oid(P256), bytes(0x05, 0x00)))],
        ['encoding', sec1(version(1), secret, write(CONTEXT_1, bytes(0x05, 0x00)))],
        ['encoding', sec1(version(1), secret, write(CONTEXT_1, bytes(0x03, 0x02, 0x01, 0x04)))],
        ['invalid', sec1(version(1), secret, write(CONTEXT_1, bytes(0x03, 0x02, 0x00, 0x04)))],
        ['encoding', sec1(version(1), secret, bytes(0x05, 0x00))],
        ['too_large', new Uint8Array(MOST_KEY_BYTES + 1)],
        ['encoding', new Uint8Array(MOST_KEY_BYTES)],
    ])('that is no PKCS#8 key is refused as %s: %#', (kind, der) => {
        expect(refused(() => PrivateKey.fromPkcs8(SecretBytes.of(der)))).toBe(kind);
        expect(() => PrivateKey.fromPkcs8(SecretBytes.named('KEY', der))).toThrow(
            expect.objectContaining({ secretName: 'KEY' }),
        );
    });

    test('of PKCS#8 version 1 is read with its attributes and public key', () => {
        for (const more of [
            [0x81, 0x02, 0x00, 0x01],
            [0xa1, 0x02, 0x03, 0x00],
            [0xa0, 0x00, 0x81, 0x02, 0x00, 0x01],
            [0xa0, 0x00],
            [],
        ]) {
            const der = write(SEQUENCE, bytes(0x02, 0x01, 0x01, ...algorithm, ...seed, ...more));
            expect(PrivateKey.fromPkcs8(SecretBytes.of(der)).kind(), hex(bytes(...more))).toBe(
                'ed25519',
            );
        }
        expect(
            PrivateKey.fromPkcs8(
                SecretBytes.of(
                    write(SEQUENCE, bytes(0x02, 0x01, 0x00, ...algorithm, ...seed, 0xa0, 0x00)),
                ),
            ).kind(),
        ).toBe('ed25519');
    });

    test('of RSA is read from PKCS#1 and refused where it is none', async () => {
        const pair = await crypto.subtle.generateKey(
            {
                name: 'RSASSA-PKCS1-v1_5',
                modulusLength: 2048,
                publicExponent: bytes(1, 0, 1),
                hash: 'SHA-256',
            },
            true,
            ['sign', 'verify'],
        );
        const jwk = await crypto.subtle.exportKey('jwk', pair.privateKey);
        const numbers = ['n', 'e', 'd', 'p', 'q', 'dp', 'dq', 'qi'].map(
            (name) =>
                fromBase64url(String((jwk as Record<string, unknown>)[name])) ?? new Uint8Array(),
        );
        const integers = numbers.map(integer);
        const pkcs1 = write(SEQUENCE, bytes(0x02, 0x01, 0x00), ...integers);
        const key = PrivateKey.fromPkcs1(SecretBytes.named('RSA', pkcs1));
        expect([key.kind(), key.name()]).toEqual(['rsa', 'RSA']);
        const pem = Secret.of(armour(pkcs1, 'RSA PRIVATE KEY'));
        expect(hex(PrivateKey.fromPem(pem).exposePkcs8())).toBe(hex(key.exposePkcs8()));
        const exported = new Uint8Array(await crypto.subtle.exportKey('pkcs8', pair.privateKey));
        expect(PrivateKey.fromPkcs8(SecretBytes.of(exported)).kind()).toBe('rsa');

        const cases: [string, Bytes][] = [
            ['unsupported', write(SEQUENCE, bytes(0x02, 0x01, 0x01), ...integers)],
            ['encoding', write(SEQUENCE, bytes(0x02, 0x01, 0x02), ...integers)],
            ['encoding', write(SEQUENCE, ...integers)],
            ['encoding', write(SEQUENCE, bytes(0x02, 0x01, 0x00), ...integers.slice(0, 7))],
            [
                'encoding',
                write(SEQUENCE, bytes(0x02, 0x01, 0x00), ...integers, bytes(0x02, 0x01, 0x01)),
            ],
            ['encoding', write(SEQUENCE, bytes(0x02, 0x01, 0x00, 0x05, 0x00))],
            ['encoding', write(SEQUENCE, bytes(0x02, 0x01, 0x00, 0x02, 0x01, 0x01))],
            [
                'too_large',
                write(
                    SEQUENCE,
                    bytes(0x02, 0x01, 0x00),
                    integer(repeated(1, 2049)),
                    ...Array.from({ length: 7 }, () => bytes(0x02, 0x01, 0x01)),
                ),
            ],
            [
                'invalid',
                write(
                    SEQUENCE,
                    bytes(0x02, 0x01, 0x00),
                    ...Array.from({ length: 8 }, () => bytes(0x02, 0x01, 0x00)),
                ),
            ],
            ['too_large', new Uint8Array(MOST_KEY_BYTES + 1)],
            ['encoding', bytes(0x05, 0x00)],
        ];
        for (const [kind, der] of cases) {
            expect(
                refused(() => PrivateKey.fromPkcs1(SecretBytes.of(der))),
                hex(der.subarray(0, 8)),
            ).toBe(kind);
        }
        expect(() => PrivateKey.fromPkcs1(SecretBytes.named('RSA', bytes(0x05, 0x00)))).toThrow(
            expect.objectContaining({ secretName: 'RSA' }),
        );
    });

    test('of EC is read from SEC1 and refused where it names no curve', async () => {
        for (const [namedCurve, kind] of [
            ['P-256', 'ec_p256'],
            ['P-384', 'ec_p384'],
        ] as const) {
            const pair = await crypto.subtle.generateKey({ name: 'ECDSA', namedCurve }, true, [
                'sign',
                'verify',
            ]);
            const pkcs8 = new Uint8Array(await crypto.subtle.exportKey('pkcs8', pair.privateKey));
            expect(
                PrivateKey.fromPem(Secret.named('EC', armour(pkcs8, 'PRIVATE KEY'))).kind(),
            ).toBe(kind);
            const jwk = (await crypto.subtle.exportKey('jwk', pair.privateKey)) as Record<
                string,
                string
            >;
            const number = (name: string) => fromBase64url(jwk[name] ?? '') ?? new Uint8Array();
            const curve =
                namedCurve === 'P-256'
                    ? [0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07]
                    : [0x2b, 0x81, 0x04, 0x00, 0x22];
            const sec1 = write(
                SEQUENCE,
                bytes(0x02, 0x01, 0x01),
                write(OCTET_STRING, number('d')),
                write(CONTEXT_0, oid(bytes(...curve))),
                write(CONTEXT_1, write(BIT_STRING, bytes(0, 4, ...number('x'), ...number('y')))),
            );
            expect(PrivateKey.fromSec1(SecretBytes.of(sec1)).kind()).toBe(kind);
            expect(PrivateKey.fromPem(Secret.of(armour(sec1, 'EC PRIVATE KEY'))).kind()).toBe(kind);
        }
        const cases: [string, number[]][] = [
            ['encoding', [0x30, 0x06, 0x02, 0x01, 0x01, 0x04, 0x01, 0x01]],
            [
                'unsupported',
                [
                    0x30, 0x0f, 0x02, 0x01, 0x01, 0x04, 0x01, 0x01, 0xa0, 0x07, 0x06, 0x05, 0x2b,
                    0x81, 0x04, 0x00, 0x23,
                ],
            ],
            ['encoding', [0x30, 0x0a, 0x02, 0x01, 0x01, 0x04, 0x01, 0x01, 0xa0, 0x02, 0x05, 0x00]],
            ['encoding', [0x30, 0x07, 0x02, 0x01, 0x01, 0xa0, 0x02, 0x05, 0x00]],
            ['encoding', [0x30, 0x03, 0x04, 0x01, 0x01]],
            ['encoding', [0x05, 0x00]],
        ];
        for (const [kind, der] of cases) {
            expect(
                refused(() => PrivateKey.fromSec1(SecretBytes.of(Uint8Array.from(der)))),
                hex(Uint8Array.from(der)),
            ).toBe(kind);
        }
        expect(() => PrivateKey.fromSec1(SecretBytes.named('EC', bytes(0x05, 0x00)))).toThrow(
            expect.objectContaining({ secretName: 'EC' }),
        );
    });

    test('is not read from text longer than a key is, nor from a public key', () => {
        expect(refused(() => PrivateKey.fromPem(Secret.of(' '.repeat(MOST_TEXT_BYTES + 1))))).toBe(
            'too_large',
        );
        const pem = PublicKey.ed25519(repeated(1, 32)).toPem();
        expect(refused(() => PrivateKey.fromPem(Secret.of(pem)))).toBe('armour');
    });
});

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

describe('an Ed25519 key', () => {
    test('exposes its seed alone, as a copy', async () => {
        const der = decoded(PKCS8);
        const key = PrivateKey.fromPkcs8(SecretBytes.of(der));
        const seed = key.exposeEd25519Seed() ?? new Uint8Array();
        expect(seed).toEqual(der.subarray(-32));
        seed.fill(0);
        expect(key.exposeEd25519Seed()).toEqual(der.subarray(-32));

        // Version 1, which carries the public key after the seed.
        const v1 = write(
            SEQUENCE,
            bytes(0x02, 0x01, 0x01),
            der.subarray(5),
            bytes(0x81, 0x01, 0x00),
        );
        expect(PrivateKey.fromPkcs8(SecretBytes.of(v1)).exposeEd25519Seed()).toEqual(
            der.subarray(-32),
        );

        const ec = await crypto.subtle.generateKey({ name: 'ECDSA', namedCurve: 'P-256' }, true, [
            'sign',
        ]);
        const pkcs8 = new Uint8Array(await crypto.subtle.exportKey('pkcs8', ec.privateKey));
        const other = PrivateKey.fromPkcs8(SecretBytes.of(pkcs8));
        expect(other.exposeEd25519Seed()).toBeUndefined();
        // The seed, and an EC key's point, are each a copy of their own, which holds nothing of
        // the rest of the key.
        expect(key.exposeEd25519Seed()?.buffer.byteLength).toBe(32);
        expect(other.ecPoint()?.buffer.byteLength).toBe(65);
        expect(key.ecPoint()).toBeUndefined();
    });
});

test('each cipher a value is sealed with derives a key of its own', () => {
    const text = (bytes: Bytes) => new TextDecoder().decode(bytes);
    expect(text(sealingInfo('token', 'AES-256-GCM'))).toBe('token');
    expect(text(sealingInfo('token', 'ChaCha20-Poly1305'))).toBe('token\0ChaCha20-Poly1305');
    expect(sealingInfo('', 'AES-256-GCM')).toEqual(new Uint8Array());
});
