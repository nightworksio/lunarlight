import { inspect } from 'node:util';

import { Secret, SecretBytes } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    type Algorithm,
    AUTH_LENGTH,
    AgreementPrivateKey,
    AgreementPublicKey,
    AuthSecret,
    CryptoError,
    FEWEST_RECORD_BYTES,
    KeyError,
    MOST_PUSH_BYTES,
    PUSH_RECORD_SIZE,
    PrivateKey,
    SALT_LENGTH,
    SharedKey,
    Subscription,
    nameOf,
    pem,
} from '../src/index.ts';
import { fromBase64url } from '@nightworksio/lunarlight-encoding';

/** The browser's key pair and authentication secret of RFC 8291, section 5. */
const RECEIVER =
    'BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4';
const RECEIVER_PRIVATE = 'q1dXpw3UpT5VOmu_cf_v6ih07Aems3njxI-JWgLcM94';
const AUTH = 'BTBZMqHH6r4Tts7J_aSIgg';

function refusal(read: () => unknown): KeyError {
    try {
        read();
    } catch (error) {
        if (error instanceof KeyError) {
            return error;
        }
        throw error;
    }
    throw new Error('it was read');
}

test('a public key is an uncompressed point', () => {
    const key = AgreementPublicKey.fromBase64url(RECEIVER);
    expect(key.base64url()).toBe(RECEIVER);
    expect(key.bytes()[0]).toBe(4);
    expect(AgreementPublicKey.of(key.bytes()).base64url()).toBe(RECEIVER);
    expect(refusal(() => AgreementPublicKey.of(new Uint8Array(64).fill(4))).kind).toBe('invalid');
    expect(refusal(() => AgreementPublicKey.of(new Uint8Array(65).fill(2))).kind).toBe(
        'unsupported',
    );
    expect(refusal(() => AgreementPublicKey.fromBase64url(`${RECEIVER}=`)).kind).toBe('encoding');
    expect(refusal(() => AgreementPublicKey.fromBase64url(` ${RECEIVER}`)).kind).toBe('encoding');
});

test('a private key and an auth secret show their name alone', () => {
    const key = AgreementPrivateKey.fromBase64url(Secret.named('PUSH_KEY', RECEIVER_PRIVATE));
    expect(key.name()).toBe('PUSH_KEY');
    expect(key.exposeBytes()).toEqual(fromBase64url(RECEIVER_PRIVATE));
    expect([String(key), JSON.stringify(key), inspect(key)]).toEqual([
        '[REDACTED:PUSH_KEY]',
        '"[REDACTED:PUSH_KEY]"',
        '[REDACTED:PUSH_KEY]',
    ]);
    const auth = AuthSecret.of(SecretBytes.of(new Uint8Array(16).fill(1)));
    expect([auth.name(), String(auth)]).toEqual([undefined, '[REDACTED]']);
    expect(AgreementPrivateKey.fromBase64url(Secret.of(RECEIVER_PRIVATE)).name()).toBeUndefined();
    const bytes = key.exposeBytes();
    bytes[0] = 0;
    expect(key.exposeBytes()[0]).toBe(0xab);
});

test('a key, an auth secret, a shared key and a PEM block keep the hosts their secret is bound to', () => {
    const hosts = (held: { bound(): { hosts(): unknown[] } | undefined }): string[] | undefined =>
        held.bound()?.hosts().map(String);
    const key = Secret.named('PUSH_KEY', RECEIVER_PRIVATE).onlyTo(['push.example']);
    expect(hosts(AgreementPrivateKey.fromBase64url(key))).toEqual(['push.example']);
    expect(
        hosts(AuthSecret.fromBase64url(Secret.named('AUTH', AUTH).onlyTo(['push.example']))),
    ).toEqual(['push.example']);
    expect(
        hosts(SharedKey.fromText(Secret.named('HOOK', 'a text').onlyTo(['api.example']))),
    ).toEqual(['api.example']);
    const block = pem.armourPrivate(
        SecretBytes.named('DER', Uint8Array.of(1, 2, 3)).onlyTo(['api.example']),
    );
    expect([block.name, block.bound?.hosts().map(String)]).toEqual(['DER', ['api.example']]);
    expect(AgreementPrivateKey.fromBase64url(Secret.of(RECEIVER_PRIVATE)).bound()).toBeUndefined();
    expect(pem.armourPrivate(SecretBytes.of(Uint8Array.of(1, 2, 3))).bound).toBeUndefined();
});

test('a key or a secret of another length or spelling is refused by its name', () => {
    for (const length of [31, 33]) {
        const error = refusal(() =>
            AgreementPrivateKey.of(SecretBytes.named('K', new Uint8Array(length))),
        );
        expect([error.kind, error.secretName]).toEqual(['invalid', 'K']);
    }
    const unread = refusal(() => AuthSecret.fromBase64url(Secret.named('AUTH', 'BTBZ+qHH')));
    expect([unread.kind, unread.secretName]).toEqual(['encoding', 'AUTH']);
    const short = refusal(() => AuthSecret.fromBase64url(Secret.named('AUTH', 'BTBZ')));
    expect([short.kind, short.secretName]).toEqual(['invalid', 'AUTH']);
});

test('a subscription is read from what the Push API hands out', () => {
    const read = Subscription.fromBase64url(RECEIVER, Secret.named('AUTH', AUTH));
    expect(read.public.base64url()).toBe(RECEIVER);
    expect(read.auth.name()).toBe('AUTH');
    expect(JSON.stringify(read)).not.toContain(AUTH);
});

test('each failure names its kind and the secret', () => {
    const error = new CryptoError('unsealed', 'PUSH_KEY');
    expect([error.kind, error.secretName, error.name, error.message]).toEqual([
        'unsealed',
        'PUSH_KEY',
        'CryptoError',
        'what was sealed under the key PUSH_KEY cannot be opened: it was sealed under another key, for another purpose or bound to other data, or changed since',
    ]);
    expect(new CryptoError('refused').message).toBe(
        'the key is refused here: its size, or a number in it, is not one this implementation signs, verifies, agrees or seals with',
    );
    expect(new CryptoError('uncodable').message).toBe(
        'a body is coded in records of at least 18 bytes, under a key id of at most 255 bytes',
    );
    expect(new CryptoError('unsealable').message).toBe('nothing can be sealed under the key here');
    expect(new CryptoError('too_long').message).toBe(
        'the value is longer than the 3993 bytes it may have to be sealed',
    );
    const wrong = new CryptoError('wrong_key', 'SIGNING_KEY', 'RsaPkcs1Sha256');
    expect([wrong.kind, wrong.algorithm, wrong.message]).toEqual([
        'wrong_key',
        'RsaPkcs1Sha256',
        'the key SIGNING_KEY is not a key RS256 signs or verifies with; give an RSA key',
    ]);
    expect(new CryptoError('wrong_key', undefined, 'EcdsaP384Sha384').message).toContain(
        'give an EC key on P-384',
    );
    expect(new CryptoError('unsupported', undefined, 'RsaPssSha384').message).toBe(
        'no signature of PS384 is made or checked here',
    );
    expect(new CryptoError('unsupported', undefined, 'EcdsaP256Sha384').message).toBe(
        'no signature of ES384 on P-256 is made or checked here',
    );
    const crossed = new CryptoError('unsupported', undefined, 'EcdsaP384Sha256');
    expect(crossed.message).toBe('no signature of ES256 on P-384 is made or checked here');
    expect(JSON.parse(JSON.stringify(crossed.said))).toEqual({
        id: 'crypto.failure.unsupported',
        arguments: {
            algorithm: {
                id: 'crypto.algorithm.on_curve',
                arguments: { name: 'ES256', curve: 'P-384' },
            },
        },
    });
    // Each kind of key, as the crate's `KeyKind` reads, by an algorithm that takes it.
    const kinds: readonly (readonly [Algorithm, string])[] = [
        ['HmacSha256', 'a shared secret'],
        ['RsaPssSha256', 'an RSA key'],
        ['EcdsaP256Sha256', 'an EC key on P-256'],
        ['EcdsaP384Sha384', 'an EC key on P-384'],
        ['Ed25519', 'an Ed25519 key'],
        ['MlDsa44', 'an ML-DSA-44 key'],
        ['MlDsa65', 'an ML-DSA-65 key'],
        ['MlDsa87', 'an ML-DSA-87 key'],
    ];
    for (const [algorithm, kind] of kinds) {
        expect(new CryptoError('wrong_key', undefined, algorithm).message).toBe(
            `the key is not a key ${nameOf(algorithm)} signs or verifies with; give ${kind}`,
        );
    }
});

test('a public key made from a Buffer holds a copy of it', () => {
    const given = Buffer.from(fromBase64url(RECEIVER) ?? new Uint8Array());
    const key = AgreementPublicKey.of(given);
    given.fill(0);
    expect(key.base64url()).toBe(RECEIVER);
    key.bytes().fill(0);
    expect(key.base64url()).toBe(RECEIVER);
});

test('the bounds of the coding are the crate’s, so no implementation writes past what another reads', () => {
    expect(tables('crypto')).toMatchObject({
        AUTH_LENGTH,
        SALT_LENGTH,
        FEWEST_RECORD_BYTES,
        PUSH_RECORD_SIZE,
        MOST_PUSH_BYTES,
    });
});

test('a key that cannot be read is a crypto error that says what the key error says', () => {
    let unread: unknown;
    try {
        PrivateKey.fromPem(Secret.named('SIGNING_KEY', '-----BEGIN PRIVATE KEY-----\nhunter2'));
    } catch (error) {
        unread = error;
    }
    expect(unread).toBeInstanceOf(KeyError);
    const error = CryptoError.unread(unread as KeyError);
    expect([error.kind, error.secretName, error.name, error.message, error.cause]).toEqual([
        'unread',
        'SIGNING_KEY',
        'CryptoError',
        'the key SIGNING_KEY cannot be read: it is not one PEM block of a key, with nothing around it but whitespace',
        unread,
    ]);
    expect(error).toBeInstanceOf(CryptoError);
    // What it says is the key error's message, by its id, and only it has a cause.
    expect(JSON.stringify(error.said)).toBe(JSON.stringify((unread as KeyError).said));
    expect(Object.hasOwn(new CryptoError('refused'), 'cause')).toBe(false);
});

test('a kind of key with no public half here is named', () => {
    const unnamed = new CryptoError('unsupported_key', undefined, undefined, 'ec_p256');
    expect([unnamed.kind, unnamed.keyKind, unnamed.message]).toEqual([
        'unsupported_key',
        'ec_p256',
        'no public key of an EC key on P-256 is given here',
    ]);
    expect(new CryptoError('unsupported_key', 'APP_KEY', undefined, 'ed25519').message).toBe(
        'no public key of the key APP_KEY, an Ed25519 key, is given here',
    );
    expect(unnamed.said.id).toBe('crypto.failure.unsupported_key');
});
