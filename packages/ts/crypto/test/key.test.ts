// A key read from a secret's text by its algorithm, and a public key read raw by its kind.

import { Secret } from '@nightworksio/lunarlight-secret';
import { inspect } from 'node:util';
import { expect, test } from 'vitest';

import { Key, KeyError, PrivateKey, PublicKey, SharedKey } from '../src/index.ts';
import { PKCS8, X, bytes, decoded, refused, repeated } from './keys.ts';
import { fromBase64url } from '@nightworksio/lunarlight-encoding';

/** RFC 8410's key in its armour, held as the secret `name`. */
const armoured = (name: string): Secret =>
    Secret.named(name, `-----BEGIN PRIVATE KEY-----\n${PKCS8}\n-----END PRIVATE KEY-----\n`);

test('an HMAC reads the text as its secret and any other algorithm a PEM block', () => {
    const shared = Key.read('HmacSha256', Secret.named('KEY', 'hunter2'));
    expect([shared.kind(), shared.name()]).toEqual(['shared', 'KEY']);
    expect(shared.signing()).toBeInstanceOf(SharedKey);
    const signing = shared.signing() as SharedKey;
    expect(new TextDecoder().decode(signing.exposeBytes())).toBe('hunter2');
    const ed = Key.read('Ed25519', armoured('APP_KEY'));
    expect([ed.kind(), ed.name()]).toEqual(['ed25519', 'APP_KEY']);
    expect(ed.signing()).toBeInstanceOf(PrivateKey);
    // The algorithm says which the text is, and no more: the kind is asked where it signs.
    expect(Key.read('RsaPkcs1Sha256', armoured('APP_KEY')).kind()).toBe('ed25519');
    expect(Key.read('HmacSha384', armoured('APP_KEY')).kind()).toBe('shared');
    expect(Key.of(signing).signing()).toBe(signing);
});

test('a text that is no key of its algorithm is refused by the secret it is in', () => {
    expect(refused(() => Key.read('HmacSha512', Secret.named('KEY', '')))).toBe('invalid');
    expect(refused(() => Key.read('Ed25519', Secret.named('KEY', 'hunter2')))).toBe('armour');
    try {
        Key.read('Ed25519', Secret.named('KEY', 'hunter2'));
    } catch (error) {
        expect((error as KeyError).secretName).toBe('KEY');
    }
});

test('a key shows its secret by name and never its bytes', () => {
    const shared = Key.read('HmacSha256', Secret.named('KEY', 'hunter2'));
    for (const shown of [String(shared), JSON.stringify(shared), inspect(shared)]) {
        expect(shown).not.toContain('hunter2');
        expect(shown).toContain('KEY');
    }
    const ed = Key.read('Ed25519', armoured('APP_KEY'));
    expect(inspect(ed)).not.toContain(PKCS8.slice(20, 40));
});

test('a raw key is read by its kind, and a shared secret is no public key', () => {
    const x = fromBase64url(X) ?? new Uint8Array();
    expect(PublicKey.raw('ed25519', x).equals(PublicKey.ed25519(x))).toBe(true);
    const point = Uint8Array.from([4, ...repeated(1, 64)]);
    expect(PublicKey.raw('ec_p256', point).kind()).toBe('ec_p256');
    expect(refused(() => PublicKey.raw('ec_p384', point))).toBe('invalid');
    const rsa = PublicKey.rsa(Uint8Array.from([0xc5, 1, 2]), bytes(1, 0, 1));
    const pkcs1 = rsa.toPkcs1();
    expect(pkcs1 !== undefined && PublicKey.raw('rsa', pkcs1).equals(rsa)).toBe(true);
    expect(refused(() => PublicKey.raw('rsa', rsa.toSpki()))).toBe('encoding');
    const encoded = repeated(7, 1312);
    expect(PublicKey.raw('ml_dsa_44', encoded).kind()).toBe('ml_dsa_44');
    expect(refused(() => PublicKey.raw('ml_dsa_65', encoded))).toBe('invalid');
    expect(refused(() => PublicKey.raw('shared', decoded('aHVudGVyMg==')))).toBe('unsupported');
    expect(refused(() => PublicKey.raw('ed25519', repeated(7, 31)))).toBe('invalid');
});
