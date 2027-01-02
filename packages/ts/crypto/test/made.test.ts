import { type Bytes, joined, sha256 } from '@nightworksio/lunarlight-shared';
import { Secret } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { source } from '../../tools/files.ts';
import {
    BIT_STRING,
    GENERALIZED_TIME,
    OCTET_STRING,
    Reader,
    SEQUENCE,
    UTC_TIME,
    whole,
} from '../src/der.ts';
import {
    type Algorithm,
    CryptoError,
    Jwk,
    type PrivateKey,
    type PublicKey,
    type SharedKey,
    x509,
} from '../src/index.ts';

const { MadeError, Named, SelfSigned, X509Error } = x509;

/** The private key and its public half a fixture of the Rust crate holds as a JWK. */
function pair(fixture: string): [PrivateKey, PublicKey] {
    const written = JSON.parse(source(`crates/lunarlight-crypto/fixtures/${fixture}.json`)) as {
        readonly jwk: unknown;
    };
    const jwk = Jwk.readSecret(Secret.of(JSON.stringify(written.jwk)));
    const key = jwk.private();
    const half = jwk.public();
    if (key === undefined || half === undefined) {
        throw new TypeError(`${fixture} holds no private key`);
    }
    return [key, half];
}

const [ED, ED_PUBLIC] = pair('rfc8037-a');
const [EC, EC_PUBLIC] = pair('rfc7515-a3');
const [RSA, RSA_PUBLIC] = pair('rfc7515-a2');

/** The algorithm the fake signer was last asked to sign under, and what it signed. */
let asked: { readonly algorithm: Algorithm; readonly message: Bytes } | undefined;

/**
 * A signer that signs nothing it can be held to: the signature is SHA-256 of the message, repeated
 * to the length the algorithm's signature has, and a byte short of it where `short` says so.
 */
function fake(short = false) {
    return (
        algorithm: Algorithm,
        _key: SharedKey | PrivateKey,
        message: Uint8Array<ArrayBuffer>,
    ): Promise<Uint8Array> => {
        asked = { algorithm, message };
        const length = algorithm.startsWith('Rsa')
            ? 256
            : algorithm.startsWith('EcdsaP384')
              ? 96
              : 64;
        const digest = sha256(message);
        const signature = joined(Array.from({ length: length / 32 }, () => digest));
        return Promise.resolve(short ? signature.subarray(1) : signature);
    };
}

/** The bytes the fake signer was last asked to sign, where it was asked. */
function signedLength(): number | undefined {
    return asked?.message.length;
}

/** The public half of each key the tests hold. */
function publicOf(key: PrivateKey): Promise<PublicKey> {
    const half = key === ED ? ED_PUBLIC : key === EC ? EC_PUBLIC : RSA_PUBLIC;
    return Promise.resolve(half);
}

const LOCALHOST = Named.dns('localhost');

/** What `make` throws, by its kind, or nothing where it makes. */
function refused(make: () => unknown): string | undefined {
    try {
        make();
    } catch (error) {
        if (error instanceof MadeError) {
            return error.kind;
        }
        throw error;
    }
    return undefined;
}

/** The parts of the certificate `der` is: its signed part, its algorithm and its signature. */
function parts(der: Bytes): [Reader, Bytes] {
    const certificate = new Reader(whole(der, SEQUENCE));
    const signed = new Reader(certificate.element(SEQUENCE));
    certificate.element(SEQUENCE);
    return [signed, certificate.element(BIT_STRING) ?? new Uint8Array()];
}

/** The content of the `GeneralizedTime` or `UTCTime` `der` is, and its tag. */
function written(der: Bytes): [number | undefined, string] {
    const reader = new Reader(der);
    const tag = reader.peek();
    return [tag, new TextDecoder().decode(reader.element(tag ?? 0))];
}

test('a certificate made reads back as what was asked, and is made the same every time', async () => {
    const asked = SelfSigned.of([LOCALHOST, Named.address(Uint8Array.of(127, 0, 0, 1))])
        .forPurposes(['server', 'client'])
        .holding(1_800_000_000, 1_900_000_000);
    const made = await asked.sign(fake(), publicOf, ED);
    expect(made.key().equals(ED_PUBLIC)).toBe(true);
    expect(made.version()).toBe(3);
    expect(made.subject().text('2.5.4.3')).toBe('localhost');
    expect(made.issuer().is(made.subject())).toBe(true);
    expect([made.notBefore(), made.notAfter()]).toEqual([1_800_000_000, 1_900_000_000]);
    expect(made.purposes()).toEqual(['1.3.6.1.5.5.7.3.1', '1.3.6.1.5.5.7.3.2']);
    expect(made.basicConstraints()?.authority()).toBe(false);
    expect(made.serial()).toHaveLength(20);
    expect((made.serial()[0] ?? 0) & 0xc0).toBe(0x40);
    const again = await asked.sign(fake(), publicOf, ED);
    expect(again.der()).toEqual(made.der());
    const other = await asked.holding(1_800_000_000, 1_900_000_001).sign(fake(), publicOf, ED);
    expect(other.serial()).not.toEqual(made.serial());
});

test('a certificate holds from the epoch to the end of 9999 for a server by default', async () => {
    const made = await SelfSigned.of([LOCALHOST]).sign(fake(), publicOf, ED);
    expect([made.notBefore(), made.notAfter()]).toEqual([0, x509.LAST_SECOND]);
    expect(made.purposes()).toEqual(['1.3.6.1.5.5.7.3.1']);
    expect(asked?.algorithm).toBe('Ed25519');
    const none = await SelfSigned.of([LOCALHOST]).forPurposes([]).sign(fake(), publicOf, ED);
    expect(none.purposes()).toBeUndefined();
});

test('each date is written in the form RFC 5280 gives its year', async () => {
    for (const [second, tag, text] of [
        [x509.FIRST_SECOND, GENERALIZED_TIME, '00000101000000Z'],
        [-631_152_001, GENERALIZED_TIME, '19491231235959Z'],
        [-631_152_000, UTC_TIME, '500101000000Z'],
        [951_782_400, UTC_TIME, '000229000000Z'],
        [2_524_607_999, UTC_TIME, '491231235959Z'],
        [2_524_608_000, GENERALIZED_TIME, '20500101000000Z'],
        [x509.LAST_SECOND, GENERALIZED_TIME, '99991231235959Z'],
    ] as const) {
        const made = await SelfSigned.of([LOCALHOST])
            .holding(second, second)
            .sign(fake(), publicOf, ED);
        expect(made.notBefore()).toBe(second);
        // The version, the serial, the algorithm and the issuer come before the validity.
        const [signed] = parts(made.der());
        for (let skipped = 0; skipped < 4; skipped += 1) {
            signed.any();
        }
        const validity = new Reader(signed.element(SEQUENCE));
        expect(written(validity.any()?.encoded ?? new Uint8Array())).toEqual([tag, text]);
    }
});

test('dates out of order or past what a date writes are refused', () => {
    const one = SelfSigned.of([LOCALHOST]);
    for (const [from, to] of [
        [10, 9],
        [x509.FIRST_SECOND - 1, 0],
        [0, x509.LAST_SECOND + 1],
        [0.5, 1],
        [Number.NaN, 1],
    ] as const) {
        expect(refused(() => one.holding(from, to))).toBe('dates');
    }
    expect(refused(() => one.holding(5, 5))).toBeUndefined();
});

test('a name is a host’s name in DNS, a wildcard its first label alone', () => {
    const longest = `${'a'.repeat(63)}.${'b'.repeat(63)}.${'c'.repeat(63)}.${'d'.repeat(61)}`;
    for (const [name, taken] of [
        ['localhost', true],
        ['*.example.org', true],
        ['xn--caf-dma.example', true],
        ['a-b.example', true],
        [longest, true],
        [`${longest}d`, false],
        [`${'a'.repeat(64)}.example`, false],
        ['', false],
        ['*', false],
        ['a.*.example', false],
        ['example.org.', false],
        ['-a.example', false],
        ['a-.example', false],
        ['a..example', false],
        ['café.example', false],
        ['a_b.example', false],
        ['1.example', true],
        ['192.0.2.1', false],
        ['*.10', false],
        ['api.0x7f', false],
    ] as const) {
        expect(
            refused(() => Named.dns(name)),
            name,
        ).toBe(taken ? undefined : 'name');
    }
    expect(refused(() => Named.address(new Uint8Array(5)))).toBe('name');
    expect(refused(() => Named.address(new Uint8Array(16)))).toBeUndefined();
    expect(refused(() => SelfSigned.of([]))).toBe('no_name');
});

test('the common name is the one given, else the first name that fits, else none', async () => {
    const given = await SelfSigned.of([LOCALHOST])
        .withCommonName('Café du Nord')
        .sign(fake(), publicOf, ED);
    expect(given.subject().text('2.5.4.3')).toBe('Café du Nord');
    const long = Named.dns(`${'a'.repeat(60)}.example`);
    const address = Named.address(Uint8Array.of(10, 0, 0, 1));
    const second = await SelfSigned.of([address, long, LOCALHOST]).sign(fake(), publicOf, ED);
    expect(second.subject().text('2.5.4.3')).toBe('localhost');
    const none = await SelfSigned.of([address, long]).sign(fake(), publicOf, ED);
    expect(none.subject().isEmpty()).toBe(true);
    expect(none.extension('2.5.29.17')?.critical()).toBe(true);
    expect(second.extension('2.5.29.17')?.critical()).toBe(false);
    for (const name of ['', 'a'.repeat(65), 'two\nlines', 'a\u0085b']) {
        expect(refused(() => SelfSigned.of([LOCALHOST]).withCommonName(name))).toBe('common_name');
    }
    expect(
        refused(() => SelfSigned.of([LOCALHOST]).withCommonName('é'.repeat(64))),
    ).toBeUndefined();
});

test('each key signs under its own algorithm by default, or under one that fits it', async () => {
    for (const [key, algorithm, usage] of [
        [ED, 'Ed25519', 0x80],
        [EC, 'EcdsaP256Sha256', 0x80],
        [RSA, 'RsaPkcs1Sha256', 0xa0],
    ] as const) {
        const made = await SelfSigned.of([LOCALHOST]).sign(fake(), publicOf, key);
        expect(asked?.algorithm).toBe(algorithm);
        expect(made.extension('2.5.29.15')?.value().at(-1)).toBe(usage);
        expect(made.extension('2.5.29.14')?.value().length).toBe(22);
    }
    // ECDSA's signature is written as DER: a SEQUENCE of two INTEGERs.
    const ec = await SelfSigned.of([LOCALHOST]).sign(fake(), publicOf, EC);
    expect(parts(ec.der())[1].subarray(0, 2)).toEqual(Uint8Array.of(0x00, 0x30));
    for (const [key, algorithm] of [
        [EC, 'EcdsaP256Sha384'],
        [RSA, 'RsaPkcs1Sha384'],
        [RSA, 'RsaPkcs1Sha512'],
    ] as const) {
        await SelfSigned.of([LOCALHOST]).signedUnder(algorithm).sign(fake(), publicOf, key);
        expect(asked?.algorithm).toBe(algorithm);
    }
    for (const [key, algorithm] of [
        [RSA, 'RsaPssSha256'],
        [RSA, 'RsaPkcs1Sha1'],
        [RSA, 'Ed25519'],
        [EC, 'EcdsaP384Sha384'],
        [ED, 'HmacSha256'],
        [ED, 'MlDsa44'],
    ] as const) {
        const signing = SelfSigned.of([LOCALHOST]).signedUnder(algorithm);
        await expect(signing.sign(fake(), publicOf, key)).rejects.toThrow(MadeError);
    }
});

test('a signature cut short, or a certificate too large, is refused', async () => {
    await expect(SelfSigned.of([LOCALHOST]).sign(fake(true), publicOf, EC)).rejects.toThrow(
        CryptoError,
    );
    const names = Array.from({ length: 90 }, (_, at) =>
        Named.dns(`${'a'.repeat(63)}.${'b'.repeat(63)}.${'c'.repeat(63)}.n${at}`),
    );
    asked = undefined;
    await expect(SelfSigned.of(names).sign(fake(), publicOf, ED)).rejects.toThrow(X509Error);
    expect(asked).toBeUndefined();
});

test('a signed part of the most bytes read is signed, and one a byte past it is not', async () => {
    // 81 names and one more, of 64 bytes and `last`, make a signed part of 16,324 bytes and `last`.
    const named = (last: number) => [
        ...Array.from({ length: 81 }, (_, at) =>
            Named.dns(`${'a'.repeat(63)}.${'b'.repeat(63)}.${'c'.repeat(63)}.n${at}`),
        ),
        Named.dns(`${'y'.repeat(63)}.${'x'.repeat(last)}`),
    ];
    for (const [last, signed] of [
        [60, true],
        [61, false],
    ] as const) {
        asked = undefined;
        await expect(SelfSigned.of(named(last)).sign(fake(), publicOf, ED)).rejects.toThrow(
            X509Error,
        );
        expect(signedLength(), String(last)).toBe(signed ? 16_384 : undefined);
    }
});

test('a refusal is named and says why', () => {
    for (const kind of [
        'no_name',
        'name',
        'common_name',
        'dates',
        'algorithm',
        'not_an_authority',
        'unreadable_constraints',
        'unpaired',
        'outside_constraints',
    ] as const) {
        const error = new MadeError(kind);
        expect(error.kind).toBe(kind);
        expect(error.message).not.toBe('');
        expect(error.said.id).toBe(`crypto.made.${kind}`);
        expect(error.name).toBe('MadeError');
    }
});

test('the key’s identifier is the first 20 bytes of the SHA-256 of its bits', async () => {
    const made = await SelfSigned.of([LOCALHOST]).sign(fake(), publicOf, ED);
    const identifier = whole(made.extension('2.5.29.14')?.value(), OCTET_STRING);
    const bits = ED_PUBLIC.toSpki().subarray(-32);
    const expected = new Uint8Array(await crypto.subtle.digest('SHA-256', bits)).subarray(0, 20);
    expect(identifier).toEqual(expected);
});
