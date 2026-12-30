// An Ed25519 key's seed and the public key it carries, read out of every PKCS#8 it is written in,
// as the Rust crate's `Ed25519Pkcs8` reads them, and the PKCS#8 a seed or a P-256 scalar alone is
// written into, as the crate's tables hold them.

import { type Bytes } from '@nightworksio/lunarlight-shared';
import { hex } from '@nightworksio/lunarlight-encoding';
import { SecretBytes } from '@nightworksio/lunarlight-secret';
import { inspect } from 'node:util';
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    BIT_STRING,
    CONTEXT_0,
    ED25519,
    INTEGER,
    OCTET_STRING,
    OID,
    SEQUENCE,
    SET,
    explicit,
    implicit,
    write,
} from '../src/der.ts';
import {
    ED25519_PKCS8_PREFIX,
    Ed25519Pkcs8,
    MOST_KEY_BYTES,
    P256_UNPAIRED_PKCS8_PREFIX,
    PrivateKey,
    PublicKey,
} from '../src/index.ts';
import { PKCS8, bytes, decoded, refused, repeated } from './keys.ts';

/** RFC 8410's key of version 1, section 10.3, with an attribute and its public key. */
const V2 =
    'MHICAQEwBQYDK2VwBCIEINTuctv5E1hK1bbY8fdp+K06/nwoy/HU++CXqI9EdVhCoB8wHQYKKoZIhvcNAQkJFDEPDA1DdXJkbGUgQ2hhaXJzgSEAGb9ECWmEzf6FQbrBZ9w7lshQhqowtrbLDFw4rXAxZuE=';
/** Its public key, section 10.1. */
const PUBLIC = 'MCowBQYDK2VwAyEAGb9ECWmEzf6FQbrBZ9w7lshQhqowtrbLDFw4rXAxZuE=';
/** A seed RFC 8410's key is not. */
const SEED = repeated(7, 32);

const algorithm = () => write(SEQUENCE, write(OID, ED25519));
const key = (seed: Uint8Array) => write(OCTET_STRING, write(OCTET_STRING, seed));
const info = (version: Uint8Array, ...rest: Uint8Array[]) =>
    write(SEQUENCE, write(INTEGER, version), ...rest);
/** The public key `point` is, as RFC 5958 tags it, `[1]` in place of a `BIT STRING`. */
const tagged = (point: Uint8Array) => write(implicit(1), bytes(0), point);
/** The public key `point` is, as some writers write it: a `BIT STRING` wrapped in `[1]`. */
const wrapped = (point: Uint8Array) => write(explicit(1), write(BIT_STRING, bytes(0), point));

test('the prefixes are the Rust crate’s, and the prefix and a seed are the key it writes', () => {
    expect(tables('crypto')['PKCS8_PREFIXES']).toEqual({
        ed25519: hex(ED25519_PKCS8_PREFIX),
        p256_unpaired: hex(P256_UNPAIRED_PKCS8_PREFIX),
    });
    const joined = Uint8Array.from([...ED25519_PKCS8_PREFIX, ...SEED]);
    expect(PrivateKey.ed25519(SEED, undefined).exposePkcs8()).toEqual(joined);
    const read = Ed25519Pkcs8.read(joined);
    expect([read.exposeSeed(), read.public()]).toEqual([SEED, undefined]);
    const unpaired = Uint8Array.from([...P256_UNPAIRED_PKCS8_PREFIX, ...repeated(1, 32)]);
    const ec = PrivateKey.fromPkcs8(SecretBytes.of(unpaired));
    expect([ec.kind(), ec.ecPoint()]).toEqual(['ec_p256', undefined]);
});

test('every way a key is written is read to its seed and the public key it carries', () => {
    const v2 = Ed25519Pkcs8.read(decoded(V2));
    const point = PublicKey.fromSpki(decoded(PUBLIC)).material();
    expect(point.kind === 'ed25519' && v2.public()).toEqual(point.kind === 'ed25519' && point.key);
    const openssl = decoded(PKCS8);
    expect(openssl.subarray(0, 16)).toEqual(ED25519_PKCS8_PREFIX);
    const alone = Ed25519Pkcs8.read(openssl);
    expect([alone.exposeSeed(), alone.public()]).toEqual([v2.exposeSeed(), undefined]);
    const attributes = write(CONTEXT_0, write(SEQUENCE));
    const nine = repeated(9, 32);
    for (const rest of [
        [tagged(nine)],
        [wrapped(nine)],
        [attributes, tagged(nine)],
        [attributes, wrapped(nine)],
    ]) {
        const read = Ed25519Pkcs8.read(info(bytes(1), algorithm(), key(SEED), ...rest));
        expect([read.exposeSeed(), read.public()]).toEqual([SEED, nine]);
    }
    for (const version of [0, 1]) {
        const read = Ed25519Pkcs8.read(info(bytes(version), algorithm(), key(SEED), attributes));
        expect(read.public()).toBeUndefined();
    }
});

test('a key of another algorithm is unsupported, and a seed of another length invalid', () => {
    const ec = write(
        SEQUENCE,
        write(OID, bytes(0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01)),
        write(OID, bytes(0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07)),
    );
    const x25519 = write(SEQUENCE, write(OID, bytes(0x2b, 0x65, 0x6e)));
    for (const other of [ec, x25519]) {
        expect(refused(() => Ed25519Pkcs8.read(info(bytes(0), other, key(SEED))))).toBe(
            'unsupported',
        );
    }
    for (const length of [0, 31, 33, 64]) {
        const der = info(bytes(0), algorithm(), key(repeated(7, length)));
        expect(refused(() => Ed25519Pkcs8.read(der))).toBe('invalid');
    }
});

test('a key longer than the most bytes is refused before it is read', () => {
    const padded = (filler: number) =>
        info(bytes(0), algorithm(), key(SEED), write(CONTEXT_0, new Uint8Array(filler)));
    const around = padded(MOST_KEY_BYTES).length - MOST_KEY_BYTES;
    const most = padded(MOST_KEY_BYTES - around);
    expect(most).toHaveLength(MOST_KEY_BYTES);
    expect(Ed25519Pkcs8.read(most).exposeSeed()).toEqual(SEED);
    expect(refused(() => Ed25519Pkcs8.read(padded(MOST_KEY_BYTES - around + 1)))).toBe('too_large');
});

test('every structure that is not the one written is refused as its encoding', () => {
    const whole = info(bytes(0), algorithm(), key(SEED));
    const nine = repeated(9, 32);
    const withParameters = write(SEQUENCE, write(OID, ED25519), bytes(0x05, 0x00));
    const bare = write(OCTET_STRING, SEED);
    const trailing = write(OCTET_STRING, write(OCTET_STRING, SEED), bytes(0));
    const malformed: Record<string, Bytes> = {
        empty: new Uint8Array(),
        'not a sequence': write(SET, whole.subarray(2)),
        'cut short': whole.subarray(0, -1),
        'something after': Uint8Array.from([...whole, 0]),
        'no version': write(SEQUENCE, algorithm(), key(SEED)),
        'version 2': info(bytes(2), algorithm(), key(SEED)),
        'version not minimal': info(bytes(0, 1), algorithm(), key(SEED)),
        'no algorithm': write(SEQUENCE, bytes(0x02, 1, 0), key(SEED)),
        parameters: info(bytes(0), withParameters, key(SEED)),
        'no oid': info(bytes(0), write(SEQUENCE), key(SEED)),
        'seed bare': info(bytes(0), algorithm(), write(OCTET_STRING, bare.subarray(2))),
        'seed with something after': info(bytes(0), algorithm(), trailing),
        'key in a sequence': info(bytes(0), algorithm(), write(SEQUENCE, whole.subarray(2))),
        'version 0 carrying a key': info(bytes(0), algorithm(), key(SEED), tagged(nine)),
        'unused bits': info(bytes(1), algorithm(), key(SEED), write(implicit(1), bytes(1), nine)),
        'public key too short': info(bytes(1), algorithm(), key(SEED), tagged(repeated(9, 31))),
        'public key too long': info(bytes(1), algorithm(), key(SEED), wrapped(repeated(9, 33))),
        'wrapped octets': info(
            bytes(1),
            algorithm(),
            key(SEED),
            write(explicit(1), write(OCTET_STRING, nine)),
        ),
        'a bare bit string': info(
            bytes(1),
            algorithm(),
            key(SEED),
            write(BIT_STRING, bytes(0), nine),
        ),
        twice: info(bytes(1), algorithm(), key(SEED), tagged(nine), tagged(nine)),
    };
    for (const [named, der] of Object.entries(malformed)) {
        expect([named, refused(() => Ed25519Pkcs8.read(der))]).toEqual([named, 'encoding']);
    }
});

test('the seed is never shown, and is handed out as a copy', () => {
    const read = Ed25519Pkcs8.read(decoded(V2));
    const seed = hex(read.exposeSeed());
    for (const shown of [String(read), JSON.stringify(read), inspect(read)]) {
        expect(shown).not.toContain(seed);
    }
    read.exposeSeed().fill(0);
    expect(hex(read.exposeSeed())).toBe(seed);
    read.public()?.fill(0);
    expect(read.public()).not.toEqual(new Uint8Array(32));
});
