import { type Bytes } from '@nightworksio/lunarlight-shared';
import { fromBase64 } from '@nightworksio/lunarlight-encoding';
import { CryptoError, PrivateKey, der, fromHex, x509 } from '@nightworksio/lunarlight-crypto';
import { Secret, SecretBytes } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { tables, vectorsOf } from '../../tools/files.ts';
import {
    BundleError,
    FLOOR_PKCS12_ITERATIONS,
    MOST_PKCS12_BAGS,
    MOST_PKCS12_BYTES,
    MOST_PKCS12_DEPTH,
    MOST_PKCS12_ITERATIONS,
    MOST_PKCS12_READ_ITERATIONS,
    PKCS12_ITERATIONS,
    PKCS12_SALT_LENGTH,
    bundled,
} from '../src/index.ts';
import { derived } from '../src/pkcs12/derive.ts';
import { handed, wiped } from './handed.ts';

const { OCTET_STRING, Reader, SEQUENCE, explicit, whole } = der;

function hex(text: string): Bytes {
    return fromHex(text) ?? new Uint8Array();
}

function base64(text: unknown): Bytes {
    return fromBase64(String(text)) ?? new Uint8Array();
}

/** The certificate and the PKCS#8 of the vector `name` of `vectors/crypto/pkcs12/`. */
function pair(name: string): [x509.Certificate, Bytes] {
    const vector = vectorsOf('crypto').find(({ path }) => path === `pkcs12/${name}.json`);
    if (vector === undefined) {
        throw new TypeError(`no vector is pkcs12/${name}`);
    }
    return [
        x509.Certificate.read(base64(vector.input['certificate'])),
        base64(vector.input['key']),
    ];
}

const [CERTIFICATE, PKCS8] = pair('with-one-iteration');
const KEY = PrivateKey.fromPkcs8(SecretBytes.named('SERVER_KEY', PKCS8));
const [, OTHER] = pair('es256-under-an-empty-password');

/** A source that gives the bytes 0 to 79 and nothing after. */
function counting(): (bytes: Uint8Array<ArrayBuffer>) => void {
    let next = 0;
    return (bytes) => {
        if (next + bytes.length > 80) {
            throw new RangeError('no more bytes');
        }
        bytes.set(Uint8Array.from({ length: bytes.length }, (_, at) => next + at));
        next += bytes.length;
    };
}

/** What `bundling` throws, by its kind. */
async function refused(work: Promise<unknown>): Promise<string | undefined> {
    try {
        await work;
    } catch (error) {
        if (error instanceof BundleError || error instanceof CryptoError) {
            return error.kind;
        }
        throw error;
    }
    return undefined;
}

test('the MAC key is derived as OpenSSL derives it', async () => {
    // What `openssl kdf -keylen 32 -kdfopt digest:SHA256 -kdfopt hexpass:<password> -kdfopt
    // hexsalt:<salt> -kdfopt iter:<n> -kdfopt id:3 PKCS12KDF` answers, the password as a
    // `BMPString` ending in two zero bytes.
    for (const [password, salt, iterations, key] of [
        [
            '',
            '000102030405060708090a0b0c0d0e0f',
            1,
            'a82c5d9f500a7d94e836a2f35b04a320e5c53645c2aec0a27a2ee81819766e6a',
        ],
        [
            '',
            '000102030405060708090a0b0c0d0e0f',
            2048,
            'ebfa27576d2ba59b6b65690f065240e92e9978c8b8d18ed7b5dafa281741a54e',
        ],
        [
            'Café',
            'f0e1d2c3b4a5968778695a4b3c2d1e0f',
            10_000,
            'ea5b57312b7128987a8e18069bb709cc640ad7fdb75b2bb5e19591892235871a',
        ],
        ['\u{1f600}', '00', 3, '5ff2bfc1ca7fbb9262b20d4e957cd142e0cba952760b81505c066667ff3f58ae'],
    ] as const) {
        const taken = await derived('SHA-256', 'mac', password, hex(salt), iterations, 32);
        expect(taken).toEqual(hex(key));
    }
});

test('a bundle holds the key under its password, named as the key is', async () => {
    const password = Secret.of('hunter2 é');
    const bundle = await bundled(CERTIFICATE, KEY, { password, name: 'server' }, counting());
    expect(bundle.name).toBe('SERVER_KEY');
    expect(String(bundle)).not.toContain('hunter2');
    // The key's bag, past the certificate's: PBES2's salt and IV, and the key encrypted under them.
    const pfx = new Reader(whole(bundle.expose(), SEQUENCE));
    pfx.any();
    const authenticated = new Reader(pfx.element(SEQUENCE));
    authenticated.any();
    const safe = whole(whole(authenticated.element(explicit(0)), OCTET_STRING), SEQUENCE);
    const infos = new Reader(safe);
    infos.any();
    const second = new Reader(infos.element(SEQUENCE));
    second.any();
    const bags = whole(whole(second.element(explicit(0)), OCTET_STRING), SEQUENCE);
    const bag = new Reader(new Reader(bags).element(SEQUENCE));
    bag.any();
    const shrouded = new Reader(whole(bag.element(explicit(0)), SEQUENCE));
    const algorithm = shrouded.any()?.encoded ?? new Uint8Array();
    const encrypted = shrouded.element(OCTET_STRING) ?? new Uint8Array();
    const salt = Uint8Array.from({ length: 16 }, (_, at) => 32 + at);
    const iv = Uint8Array.from({ length: 16 }, (_, at) => 48 + at);
    expect(algorithm.subarray(-16)).toEqual(iv);
    const base = await crypto.subtle.importKey(
        'raw',
        new TextEncoder().encode(password.expose()),
        'PBKDF2',
        false,
        ['deriveKey'],
    );
    const key = await crypto.subtle.deriveKey(
        { name: 'PBKDF2', hash: 'SHA-256', salt, iterations: PKCS12_ITERATIONS },
        base,
        { name: 'AES-CBC', length: 256 },
        false,
        ['decrypt'],
    );
    const opened = new Uint8Array(
        await crypto.subtle.decrypt({ name: 'AES-CBC', iv }, key, encrypted),
    );
    expect(opened).toEqual(PKCS8);
});

test('the keys a bundle is encrypted under are wiped once it is written, and none can be exported', async () => {
    const password = Secret.of('hunter2 é');
    const seen = await handed(() => bundled(CERTIFICATE, KEY, { password }, counting()));
    // The key, which its public half is worked out from; the certificate's PBKDF2 and AES-CBC, the
    // key's, then the MAC's HMAC.
    const derived = [
        ['raw', 'PBKDF2', false, true],
        ['raw', 'AES-CBC', false, true],
    ];
    expect(
        seen.imported.map(({ format, algorithm, extractable, bytes }) => [
            format,
            algorithm,
            extractable,
            wiped(bytes),
        ]),
    ).toEqual([
        ['pkcs8', 'Ed25519', true, true],
        ...derived,
        ...derived,
        ['raw', 'HMAC', false, true],
    ]);
});

test('what a bundle cannot hold is refused in its order', async () => {
    const password = Secret.of('p');
    for (const iterations of [0, MOST_PKCS12_ITERATIONS + 1, 1.5, Number.NaN]) {
        const asked = bundled(CERTIFICATE, KEY, { password, iterations, name: '' }, counting());
        expect(await refused(asked)).toBe('iterations');
    }
    // Fewer iterations than the floor, refused where the bundling does not ask for them by name and
    // before the name is, and none still refused where it does.
    for (const iterations of [1, FLOOR_PKCS12_ITERATIONS - 1]) {
        const asked = bundled(CERTIFICATE, KEY, { password, iterations, name: '' }, counting());
        expect(await refused(asked)).toBe('below_floor');
        const below = { password, iterations, belowFloor: true };
        expect(await refused(bundled(CERTIFICATE, KEY, below, counting()))).toBeUndefined();
    }
    const none = { password, iterations: 0, belowFloor: true };
    expect(await refused(bundled(CERTIFICATE, KEY, none, counting()))).toBe('iterations');
    const unasked = { password, iterations: 1, belowFloor: false };
    expect(await refused(bundled(CERTIFICATE, KEY, unasked, counting()))).toBe('below_floor');
    const floor = { password, iterations: FLOOR_PKCS12_ITERATIONS };
    expect(await refused(bundled(CERTIFICATE, KEY, floor, counting()))).toBeUndefined();
    for (const name of ['', '\u{1f600}', 'a\uD800']) {
        expect(await refused(bundled(CERTIFICATE, KEY, { password, name }, counting()))).toBe(
            'name',
        );
    }
    const other = PrivateKey.fromPkcs8(SecretBytes.of(OTHER));
    expect(await refused(bundled(CERTIFICATE, other, { password, name: '' }, counting()))).toBe(
        'name',
    );
    expect(await refused(bundled(CERTIFICATE, other, { password }, counting()))).toBe('unpaired');
    const nothing = (): void => {
        throw new RangeError('no bytes');
    };
    expect(await refused(bundled(CERTIFICATE, KEY, { password }, nothing))).toBe('unsealable');
    expect(
        await refused(bundled(CERTIFICATE, KEY, { password, name: '￿' }, counting())),
    ).toBeUndefined();
});

test('the host draws a bundle of its own each time', async () => {
    const password = Secret.of('');
    const one = await bundled(CERTIFICATE, KEY, { password, iterations: 1, belowFloor: true });
    const other = await bundled(CERTIFICATE, KEY, { password, iterations: 1, belowFloor: true });
    expect(one.expose()).not.toEqual(other.expose());
});

test('a refusal is named and says why', () => {
    expect(new BundleError('below_floor').message).toContain(String(FLOOR_PKCS12_ITERATIONS));
    for (const kind of ['iterations', 'below_floor', 'name', 'unpaired'] as const) {
        const error = new BundleError(kind);
        expect(error.kind).toBe(kind);
        expect(error.name).toBe('BundleError');
        expect(error.message).not.toBe('');
    }
});

test('a bundle is written and read within the bounds the Rust crate holds it to', () => {
    expect(tables('crypto-rustcrypto')['PKCS12']).toEqual({
        floor_iterations: FLOOR_PKCS12_ITERATIONS,
        iterations: PKCS12_ITERATIONS,
        most_bags: MOST_PKCS12_BAGS,
        most_bytes: MOST_PKCS12_BYTES,
        most_depth: MOST_PKCS12_DEPTH,
        most_iterations: MOST_PKCS12_ITERATIONS,
        most_read_iterations: MOST_PKCS12_READ_ITERATIONS,
        salt_length: PKCS12_SALT_LENGTH,
    });
});
