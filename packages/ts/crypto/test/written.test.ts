// What the package writes beside what it reads: a JWK set as an issuer publishes it, and standard
// base64 and hex in their one spelling.

import { describe, expect, test } from 'vitest';

import { Jwk, JwkSet, ML_DSA_44_LENGTH, PublicKey } from '../src/index.ts';
import { base64, fromBase64, fromHex, hex } from '@nightworksio/lunarlight-encoding';

const EC = {
    kty: 'EC',
    crv: 'P-256',
    x: 'MKBCTNIcKUSDii11ySs3526iDZ8AiTo7Tu6KPAqv7D4',
    y: '4Etl6SRW2YiLUrN5vfvVHuhp7x8PxltmWWlbbM4IFyM',
};

describe('a JWK set written', () => {
    test('a key is published with the id, algorithm and use it is given', () => {
        const key = Jwk.read(JSON.stringify(EC)).public();
        if (key === undefined) {
            throw new TypeError('the key has a public half');
        }
        const bare = Jwk.publicOf(key);
        expect(bare?.toPublicJson()).toBe(key.toJwk());
        const named = bare?.withId('a "key"\n').withAlgorithm('EcdsaP256Sha256').withUsage('sig');
        expect(named?.toPublicJson()).toBe(
            `{"alg":"ES256","crv":"P-256","kid":"a \\"key\\"\\n","kty":"EC","use":"sig","x":"${EC.x}","y":"${EC.y}"}`,
        );
        expect(named?.fits('EcdsaP256Sha256')).toBe(true);
        expect(bare?.withAlgorithm('EcdsaP256Sha384').algorithm()).toBeUndefined();
    });

    test('a set is written in the order its keys are given, a shared key left out', () => {
        const ec = Jwk.read(JSON.stringify({ ...EC, kid: 'ec' }));
        const shared = Jwk.read('{"kty":"oct","k":"AAAA"}');
        const set = JwkSet.of([ec]).with(shared);
        expect(set.keys()).toHaveLength(2);
        expect(set.toJson()).toBe(`{"keys":[${ec.toPublicJson() ?? ''}]}`);
        expect(shared.toPublicJson()).toBeUndefined();
        expect(JwkSet.of([]).toJson()).toBe('{"keys":[]}');
        expect(set.skipped()).toBe(0);
    });

    test('an ML-DSA key has no JWK to publish', () => {
        const key = PublicKey.mlDsa('ml_dsa_44', new Uint8Array(ML_DSA_44_LENGTH).fill(7));
        expect(Jwk.publicOf(key)).toBeUndefined();
    });
});

describe('base64 and hex', () => {
    test('each is written in one spelling and read in it alone', () => {
        expect(base64(Uint8Array.of(0xfb, 0xff))).toBe('+/8=');
        expect(fromBase64('+/8=')).toEqual(Uint8Array.of(0xfb, 0xff));
        expect(fromBase64('+/8')).toBeUndefined();
        expect(hex(Uint8Array.of(0xab, 0x0f))).toBe('ab0f');
        expect(fromHex('aB0f')).toEqual(Uint8Array.of(0xab, 0x0f));
        expect(fromHex('abc')).toBeUndefined();
        expect(fromHex('')).toEqual(new Uint8Array());
    });
});
