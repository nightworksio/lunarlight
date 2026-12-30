import { inspect } from 'node:util';

import { type Bytes, joined, utf8 } from '@nightworksio/lunarlight-shared';
import { CryptoError, PrivateKey, der, x509 } from '@nightworksio/lunarlight-crypto';
import { fromBase64 } from '@nightworksio/lunarlight-encoding';
import { Secret, SecretBytes } from '@nightworksio/lunarlight-secret';
import { expect, test, vi } from 'vitest';

import { source } from '../../tools/files.ts';
import {
    MOST_PKCS12_BAGS,
    MOST_PKCS12_BYTES,
    MOST_PKCS12_DEPTH,
    MOST_PKCS12_READ_ITERATIONS,
    type OldAlgorithm,
    UnbundleError,
    type UnbundleReason,
    type Unbundled,
    type Unbundling,
    bundled,
    unbundled,
} from '../src/index.ts';
import { contentInfo } from '../src/pkcs12.ts';
import { derived } from '../src/pkcs12/derive.ts';
import { Reading } from '../src/pkcs12/read.ts';
import { mac } from '../src/signing.ts';
import { handed, wiped } from './handed.ts';

const { INTEGER, NULL, OCTET_STRING, OID, SEQUENCE, SET, explicit, implicit, integer, write } = der;

/** Bundles OpenSSL reads, each of one key and its certificate, under the password `p`. */
const FIXTURE = JSON.parse(source('crates/lunarlight-crypto-rustcrypto/fixtures/pkcs12.json')) as {
    readonly key: string;
    readonly certificate: string;
    readonly other: string;
    readonly bundles: readonly {
        readonly name: string;
        readonly allowed: readonly OldAlgorithm[];
        readonly bundle: string;
    }[];
};

const EVERY: readonly OldAlgorithm[] = ['sha1', 'triple_des', 'rc2'];

function bytes(text: string): Bytes {
    return fromBase64(text) ?? new Uint8Array();
}

const PKCS8 = bytes(FIXTURE.key);
const OWN = bytes(FIXTURE.certificate);
const OTHER = bytes(FIXTURE.other);
const NOTHING = new Uint8Array();
const NULLED = write(NULL);

/** What reading `bundle` under the password `p` answers, or as `unbundling` says. */
function read(bundle: Bytes, unbundling: Partial<Unbundling> = {}): Promise<Unbundled> {
    return unbundled(SecretBytes.named('BUNDLE', bundle), {
        password: Secret.of('p'),
        ...unbundling,
    });
}

/** What `work` is refused with. */
async function refusal(work: Promise<unknown>): Promise<UnbundleError | CryptoError> {
    try {
        await work;
    } catch (error) {
        if (error instanceof UnbundleError || error instanceof CryptoError) {
            return error;
        }
        throw error;
    }
    throw new TypeError('it was not refused');
}

/** The kind of what reading `bundle` is refused with. */
async function refused(bundle: Bytes, unbundling: Partial<Unbundling> = {}): Promise<string> {
    return (await refusal(read(bundle, unbundling))).kind;
}

/** The certificates `taken` holds, each as its DER. */
function certificates(taken: Unbundled): Bytes[] {
    return taken.certificates.map((held) => held.der());
}

const octets = (...held: readonly Bytes[]): Bytes => write(OCTET_STRING, ...held);
const oid = (...content: readonly number[]): Bytes => write(OID, Uint8Array.from(content));
const count = (...digits: readonly number[]): Bytes => integer(Uint8Array.from(digits));

const PKCS = [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01] as const;
const HMAC = [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x02] as const;
const NIST = [0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04] as const;
const DATA = oid(...PKCS, 7, 1);
const ENCRYPTED_DATA = oid(...PKCS, 7, 6);
const KEY_BAG = oid(...PKCS, 12, 10, 1, 1);
const SHROUDED_KEY_BAG = oid(...PKCS, 12, 10, 1, 2);
const CERT_BAG = oid(...PKCS, 12, 10, 1, 3);
const CRL_BAG = oid(...PKCS, 12, 10, 1, 4);
const SAFE_CONTENTS_BAG = oid(...PKCS, 12, 10, 1, 6);
const X509_CERTIFICATE = oid(...PKCS, 9, 22, 1);
const PBES2 = oid(...PKCS, 5, 13);
const PBKDF2 = oid(...PKCS, 5, 12);
const SHA256 = oid(...NIST, 2, 1);
const HMAC_WITH_SHA1 = oid(...HMAC, 7);
const HMAC_WITH_SHA256 = oid(...HMAC, 9);
const AES128_CBC = oid(...NIST, 1, 2);
const AES192_CBC = oid(...NIST, 1, 22);
const AES256_CBC = oid(...NIST, 1, 42);
const TRIPLE_DES_CBC = oid(0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 3, 7);
const SHA1_AND_40_BIT_RC2 = oid(...PKCS, 12, 1, 6);
/** An identifier of nothing here. */
const UNKNOWN = oid(0x2a, 3);

const SALT = utf8('salt');

/** The MAC of `safe` under the password `p` and the salt, of SHA-256. */
async function tagOf(safe: Bytes, iterations = 1): Promise<Bytes> {
    return mac('SHA-256', await derived('SHA-256', 'mac', 'p', SALT, iterations, 32), safe);
}

/** The bundle around the `AuthenticatedSafe` `safe`, its MAC of `iterations`, written as `counted`. */
async function around(safe: Bytes, iterations = 1, counted: Bytes = NOTHING): Promise<Bytes> {
    const digest = write(
        SEQUENCE,
        write(SEQUENCE, SHA256, NULLED),
        octets(await tagOf(safe, iterations)),
    );
    const macData = write(SEQUENCE, digest, octets(SALT), counted);
    return write(SEQUENCE, count(3), contentInfo(DATA, octets(safe)), macData);
}

/** The bundle of one part that is not encrypted, of the bags `bags`. */
function ofBags(...bags: readonly Bytes[]): Promise<Bytes> {
    return around(write(SEQUENCE, contentInfo(DATA, octets(write(SEQUENCE, ...bags)))));
}

/** A bag of the type `named` around `value`. */
function bag(named: Bytes, value: Bytes, ...more: readonly Bytes[]): Bytes {
    return write(SEQUENCE, named, write(explicit(0), value), ...more);
}

function certificateBag(held: Bytes): Bytes {
    return bag(CERT_BAG, write(SEQUENCE, X509_CERTIFICATE, write(explicit(0), octets(held))));
}

/** The bundle of one shrouded key bag, its value of sixteen zeros under `algorithm`. */
function ofShrouded(algorithm: Bytes): Promise<Bytes> {
    const value = write(SEQUENCE, algorithm, octets(new Uint8Array(16)));
    return ofBags(bag(SHROUDED_KEY_BAG, value));
}

/** The bundle of a key shrouded under PBES2, of these functions and their parameters. */
function ofPbes2(named: Bytes, derivation: Bytes, scheme: Bytes, iv: Bytes): Promise<Bytes> {
    const parameters = write(
        SEQUENCE,
        write(SEQUENCE, named, derivation),
        write(SEQUENCE, scheme, iv),
    );
    return ofShrouded(write(SEQUENCE, PBES2, parameters));
}

test('a bundle is read by its password, under what is allowed alone', async () => {
    for (const { name, allowed, bundle } of FIXTURE.bundles) {
        const written = bytes(bundle);
        const taken = await read(written, allowed.length === 0 ? {} : { allowed: EVERY });
        expect([name, taken.key?.name()]).toEqual([name, 'BUNDLE']);
        expect(taken.key?.exposePkcs8()).toEqual(PKCS8);
        expect(certificates(taken)).toEqual([OWN]);
        // Every one it takes is asked for by its own name.
        for (const old of allowed) {
            const others = allowed.filter((other) => other !== old);
            const error = await refusal(read(written, { allowed: others }));
            expect([name, error.kind]).toEqual([name, 'old_algorithm']);
            expect(error).toMatchObject({ old });
        }
        const altered = written.slice();
        const middle = altered.length >> 1;
        altered[middle] = Number(altered[middle]) ^ 1;
        await expect(read(altered, { allowed: EVERY })).rejects.toThrow(UnbundleError);
    }
});

test('a bundle written here is read as what it was written of', async () => {
    const key = PrivateKey.fromPkcs8(SecretBytes.named('server', PKCS8));
    const password = Secret.of('Café \u{1f600}');
    const bundle = await bundled(x509.Certificate.read(OWN), key, { password, name: 'db' });
    const taken = await unbundled(bundle, { password });
    expect(taken.key?.name()).toBe('server');
    expect(taken.key?.exposePkcs8()).toEqual(PKCS8);
    expect(certificates(taken)).toEqual([OWN]);
    // Its three derivations take 10,000 iterations each, and one fewer in all than that is not
    // enough.
    await unbundled(bundle, { password, iterations: 30_000 });
    const fewer = await refusal(unbundled(bundle, { password, iterations: 29_999 }));
    expect(fewer.kind).toBe('iterations');
    for (const wrong of ['', 'Cafe \u{1f600}']) {
        const error = await refusal(unbundled(bundle, { password: Secret.of(wrong) }));
        expect(error.kind).toBe('wrong_password');
    }
});

test('every key a bundle is read with is wiped, and none can be exported', async () => {
    const password = Secret.of('p');
    const key = PrivateKey.fromPkcs8(SecretBytes.of(PKCS8));
    const bundle = await bundled(x509.Certificate.read(OWN), key, { password });
    const seen = await handed(() => unbundled(bundle, { password }));
    const secret = seen.imported.filter(({ format }) => format === 'raw');
    // The MAC's HMAC, then PBKDF2 and AES-CBC for the certificate and for the key.
    expect(secret.slice(0, 5).map(({ algorithm }) => algorithm)).toEqual([
        'HMAC',
        'PBKDF2',
        'AES-CBC',
        'PBKDF2',
        'AES-CBC',
    ]);
    for (const { extractable, bytes: left } of secret.slice(0, 5)) {
        expect([extractable, wiped(left)]).toEqual([false, true]);
    }
});

test('the key’s own certificate is first, and must be there', async () => {
    const key = bag(KEY_BAG, PKCS8);
    const [own, other] = [certificateBag(OWN), certificateBag(OTHER)];
    const taken = await read(await ofBags(other, own, other, key));
    expect(certificates(taken)).toEqual([OWN, OTHER, OTHER]);

    const alone = await read(await ofBags(key));
    expect([alone.key?.exposePkcs8(), alone.certificates]).toEqual([PKCS8, []]);
    const keyless = await read(await ofBags(other, own));
    expect(keyless.key).toBeUndefined();
    expect(certificates(keyless)).toEqual([OTHER, OWN]);

    expect(await refused(await ofBags(key, other))).toBe('unpaired');
    expect(await refused(await ofBags(key, key))).toBe('several_keys');
});

test('a key no public half is worked out of is refused as the ports refuse it', async () => {
    // An RSA key of eight bits, which reads and signs nothing.
    const parts = [[0], [0, 0xc5], [3], [5], [7], [11], [13], [17], [19]];
    const pkcs1 = write(
        SEQUENCE,
        ...parts.map((digits) => write(INTEGER, Uint8Array.from(digits))),
    );
    const toy = bag(KEY_BAG, PrivateKey.fromPkcs1(SecretBytes.of(pkcs1)).exposePkcs8());
    const error = await refusal(read(await ofBags(toy, certificateBag(OWN))));
    expect(error).toBeInstanceOf(CryptoError);
    expect(error.kind).toBe('refused');
    // With no certificate to pair it with, its public half is not asked.
    expect((await read(await ofBags(toy))).key?.kind()).toBe('rsa');
});

test('a bundle is read within its bounds', async () => {
    // Past the bytes, it is refused before a byte is read.
    expect(await refused(new Uint8Array(MOST_PKCS12_BYTES))).toBe('malformed');
    expect(await refused(new Uint8Array(MOST_PKCS12_BYTES + 1))).toBe('too_large');

    const own = certificateBag(OWN);
    const many = (length: number): Promise<Bytes> => ofBags(...Array.from({ length }, () => own));
    expect((await read(await many(MOST_PKCS12_BAGS))).certificates).toHaveLength(MOST_PKCS12_BAGS);
    expect(await refused(await many(MOST_PKCS12_BAGS + 1))).toBe('too_large');

    const nested = (depth: number): Promise<Bytes> =>
        ofBags(
            Array.from({ length: depth - 1 }).reduce<Bytes>(
                (inside) => bag(SAFE_CONTENTS_BAG, write(SEQUENCE, inside)),
                own,
            ),
        );
    expect(certificates(await read(await nested(MOST_PKCS12_DEPTH)))).toEqual([OWN]);
    expect(await refused(await nested(MOST_PKCS12_DEPTH + 1))).toBe('too_large');
});

test('the iterations are from one to those that are left', async () => {
    const safe = write(SEQUENCE);
    const within = async (
        made: number,
        counted: Bytes,
        iterations?: number,
    ): Promise<string | undefined> => {
        const asked = iterations === undefined ? {} : { iterations };
        try {
            await read(await around(safe, made, counted), asked);
        } catch (error) {
            return error instanceof UnbundleError ? error.kind : String(error);
        }
        return undefined;
    };
    // Left out, there is one; written, there are as many as it says.
    expect(await within(1, NOTHING, 1)).toBeUndefined();
    expect(await within(1, NOTHING, 0)).toBe('iterations');
    expect(await within(1, count(1), 1)).toBeUndefined();
    expect(await within(300, count(1, 44), 300)).toBeUndefined();
    expect(await within(300, count(1, 44), 299)).toBe('iterations');
    expect(await within(2, count(3), 9)).toBe('wrong_password');
    expect(await within(1, count(0))).toBe('iterations');
    expect(await within(1, write(INTEGER, new Uint8Array(20).fill(0x7f)))).toBe('iterations');
    const past = MOST_PKCS12_READ_ITERATIONS + 1;
    expect(await within(1, count(past >> 16, (past >> 8) & 0xff, past & 0xff))).toBe('iterations');
    expect(await within(1, write(INTEGER, Uint8Array.of(0xff)))).toBe('malformed');
});

test('a bundle laid out otherwise is refused', async () => {
    const safe = write(SEQUENCE);
    const [three, content] = [count(3), contentInfo(DATA, octets(safe))];
    const tag = await tagOf(safe);
    const hashed = (algorithm: Bytes, digest: Bytes, ...more: readonly Bytes[]): Bytes =>
        write(SEQUENCE, write(SEQUENCE, algorithm, digest, ...more), octets(SALT));
    const plain = write(SEQUENCE, SHA256);
    const macData = hashed(plain, octets(tag));
    const whole = write(SEQUENCE, three, content, macData);
    expect((await read(whole)).certificates).toEqual([]);
    for (const [at, malformed] of [
        NOTHING,
        joined([whole, Uint8Array.of(0)]),
        write(SEQUENCE, count(4), content, macData),
        write(SEQUENCE, three, content, macData, NULLED),
        write(SEQUENCE, three, write(SEQUENCE, DATA), macData),
        write(SEQUENCE, three, write(SEQUENCE, DATA, write(explicit(0), octets(safe)), NULLED)),
        write(SEQUENCE, three, contentInfo(DATA, NULLED), macData),
        write(
            SEQUENCE,
            three,
            content,
            write(SEQUENCE, write(SEQUENCE, plain, octets(tag)), octets(SALT), NULLED),
        ),
        write(SEQUENCE, three, content, hashed(plain, octets(tag), NULLED)),
        write(SEQUENCE, three, content, hashed(plain, NULLED)),
        write(SEQUENCE, three, content, hashed(write(SEQUENCE, SHA256, octets()), octets(tag))),
    ].entries()) {
        expect([at, await refused(malformed)]).toEqual([at, 'malformed']);
    }
    expect(await refused(write(SEQUENCE, three, content))).toBe('unauthenticated');
    // Signed with a key in place of a MAC.
    const signed = write(SEQUENCE, three, contentInfo(UNKNOWN, octets(safe)));
    expect(await refused(signed)).toBe('unsupported');
    // A MAC over another hash, and one cut a byte short.
    const other = hashed(write(SEQUENCE, UNKNOWN, NULLED), octets(tag));
    expect(await refused(write(SEQUENCE, three, content, other))).toBe('unsupported');
    const short = hashed(plain, octets(tag.slice(0, 31)));
    expect(await refused(write(SEQUENCE, three, content, short))).toBe('wrong_password');
});

test('what is no key and no certificate refuses the bundle', async () => {
    const held = write(explicit(0), octets());
    expect(await refused(await ofBags(bag(CRL_BAG, NULLED)))).toBe('unsupported');
    const sdsi = bag(CERT_BAG, write(SEQUENCE, UNKNOWN, held));
    expect(await refused(await ofBags(sdsi))).toBe('unsupported');
    const enveloped = write(SEQUENCE, contentInfo(UNKNOWN, write(SEQUENCE)));
    expect(await refused(await around(enveloped))).toBe('unsupported');

    const key = await refusal(read(await ofBags(bag(KEY_BAG, write(SEQUENCE)))));
    expect([key.kind, key.cause instanceof Error]).toEqual(['unreadable_key', true]);
    const unread = await refusal(read(await ofBags(certificateBag(NOTHING))));
    expect(unread.kind).toBe('unreadable_certificate');
    expect(unread.cause).toMatchObject({ kind: 'malformed' });
    const algorithm = write(SEQUENCE, X509_CERTIFICATE);
    for (const [at, malformed] of [
        write(SEQUENCE),
        bag(KEY_BAG, PKCS8, NULLED),
        bag(CERT_BAG, write(SEQUENCE, X509_CERTIFICATE, held, NULLED)),
        bag(CERT_BAG, write(SEQUENCE, X509_CERTIFICATE, write(explicit(0), NULLED))),
        bag(SAFE_CONTENTS_BAG, NULLED),
        bag(SHROUDED_KEY_BAG, write(SEQUENCE, algorithm, octets(), NULLED)),
    ].entries()) {
        expect([at, await refused(await ofBags(malformed))]).toEqual([at, 'malformed']);
    }
    // A set of attributes after a bag's value is read past.
    expect((await read(await ofBags(bag(KEY_BAG, PKCS8, write(SET))))).key).toBeDefined();
});

test('an encrypted part is read as the bags it holds, or refused', async () => {
    const bags = write(SEQUENCE, certificateBag(OWN));
    const iv = new Uint8Array(16).fill(7);
    const parameters = write(SEQUENCE, octets(SALT), count(1), write(SEQUENCE, HMAC_WITH_SHA256));
    const base = await crypto.subtle.importKey('raw', utf8('p'), 'PBKDF2', false, ['deriveKey']);
    const key = await crypto.subtle.deriveKey(
        { name: 'PBKDF2', hash: 'SHA-256', salt: SALT, iterations: 1 },
        base,
        { name: 'AES-CBC', length: 256 },
        false,
        ['encrypt'],
    );
    const sealed = new Uint8Array(await crypto.subtle.encrypt({ name: 'AES-CBC', iv }, key, bags));
    const algorithm = write(
        SEQUENCE,
        PBES2,
        write(
            SEQUENCE,
            write(SEQUENCE, PBKDF2, parameters),
            write(SEQUENCE, AES256_CBC, octets(iv)),
        ),
    );
    const field = write(implicit(0), sealed);
    const part = (
        version: number,
        typed: Bytes,
        value: Bytes,
        more: Bytes = NOTHING,
        last: Bytes = NOTHING,
    ): Promise<Bytes> => {
        const information = write(SEQUENCE, typed, algorithm, value, more);
        const data = write(SEQUENCE, count(version), information, last);
        return around(write(SEQUENCE, contentInfo(ENCRYPTED_DATA, data)));
    };
    expect(certificates(await read(await part(0, DATA, field)))).toEqual([OWN]);
    expect(await refused(await part(2, DATA, field))).toBe('malformed');
    expect(await refused(await part(0, DATA, octets(sealed)))).toBe('malformed');
    expect(await refused(await part(0, DATA, field, NULLED))).toBe('malformed');
    expect(await refused(await part(0, DATA, field, NOTHING, NULLED))).toBe('malformed');
    expect(await refused(await part(0, UNKNOWN, field))).toBe('unsupported');
    const cut = write(implicit(0), sealed.slice(1));
    const error = await refusal(read(await part(0, DATA, cut)));
    expect([error.kind, error.cause === undefined]).toEqual(['undeciphered', false]);
});

const IV = octets(new Uint8Array(16));

/** The parameters of PBKDF2 of the salt, one iteration and `rest`. */
function salted(...rest: readonly Bytes[]): Bytes {
    return write(SEQUENCE, octets(SALT), count(1), ...rest);
}

const PRF = write(SEQUENCE, HMAC_WITH_SHA256, NULLED);

test('the parameters of PBES2 are those it is read with', async () => {
    // As they are written here, they are read, and what they encrypt is sixteen zeros, which are no
    // key's.
    expect(await refused(await ofPbes2(PBKDF2, salted(PRF), AES256_CBC, IV))).toBe('undeciphered');
    for (const [length, scheme] of [
        [16, AES128_CBC],
        [24, AES192_CBC],
        [32, AES256_CBC],
    ] as const) {
        const stated = (said: number): Promise<Bytes> =>
            ofPbes2(PBKDF2, salted(count(said), PRF), scheme, IV);
        expect(await refused(await stated(length))).toBe('undeciphered');
        expect(await refused(await stated(length + 1))).toBe('malformed');
    }
    const parametered = write(SEQUENCE, HMAC_WITH_SHA256, octets());
    const extra = write(
        SEQUENCE,
        write(SEQUENCE, PBKDF2, salted(PRF)),
        write(SEQUENCE, AES256_CBC, IV),
        NULLED,
    );
    for (const [at, malformed] of [
        ofPbes2(PBKDF2, NULLED, AES256_CBC, IV),
        ofPbes2(PBKDF2, salted(PRF), AES256_CBC, NULLED),
        ofPbes2(PBKDF2, salted(PRF), AES256_CBC, NOTHING),
        ofPbes2(PBKDF2, salted(PRF, NULLED), AES256_CBC, IV),
        ofPbes2(PBKDF2, salted(parametered), AES256_CBC, IV),
        ofShrouded(write(SEQUENCE, PBES2)),
        ofShrouded(write(SEQUENCE, PBES2, extra)),
    ].entries()) {
        expect([at, await refused(await malformed)]).toEqual([at, 'malformed']);
    }
    for (const [at, unsupported] of [
        ofPbes2(UNKNOWN, salted(PRF), AES256_CBC, IV),
        ofPbes2(PBKDF2, salted(PRF), UNKNOWN, IV),
        ofPbes2(PBKDF2, salted(write(SEQUENCE, UNKNOWN, NULLED)), AES256_CBC, IV),
        ofShrouded(write(SEQUENCE, UNKNOWN, NULLED)),
    ].entries()) {
        expect([at, await refused(await unsupported)]).toEqual([at, 'unsupported']);
    }
});

test('SHA-1 is asked before triple DES, and is meant where no hash is named', async () => {
    const named = salted(write(SEQUENCE, HMAC_WITH_SHA1, NULLED));
    for (const derivation of [named, salted()]) {
        const bundle = await ofPbes2(PBKDF2, derivation, TRIPLE_DES_CBC, IV);
        expect(await refusal(read(bundle))).toMatchObject({ old: 'sha1' });
        const sha1 = await refusal(read(bundle, { allowed: ['sha1'] }));
        expect(sha1).toMatchObject({ old: 'triple_des' });
        // The IV is as long as AES's block, and not as triple DES's.
        expect(await refused(bundle, { allowed: EVERY })).toBe('undeciphered');
    }
});

test('the parameters of an old scheme are a salt and a count', async () => {
    const scheme = (parameters: Bytes): Promise<Bytes> =>
        ofShrouded(write(SEQUENCE, SHA1_AND_40_BIT_RC2, parameters));
    const whole = await scheme(salted());
    expect(await refusal(read(whole))).toMatchObject({ kind: 'old_algorithm', old: 'rc2' });
    // One iteration for the MAC, one for the key and one for the IV.
    for (const [iterations, kind] of [
        [3, 'undeciphered'],
        [2, 'iterations'],
        [1, 'iterations'],
    ] as const) {
        expect(await refused(whole, { allowed: ['rc2'], iterations })).toBe(kind);
    }
    for (const malformed of [NULLED, write(SEQUENCE, octets(SALT)), salted(count(1))]) {
        expect(await refused(await scheme(malformed))).toBe('malformed');
    }
});

test('what the host does not derive or decrypt is refused by its kind', async () => {
    const bundle = await ofPbes2(PBKDF2, salted(PRF), AES256_CBC, IV);
    const cause = new DOMException('not here', 'NotSupportedError');
    const derive = vi.spyOn(crypto.subtle, 'deriveBits').mockRejectedValue(cause);
    try {
        const error = await refusal(read(bundle));
        expect([error.kind, error.cause]).toEqual(['iterations', cause]);
    } finally {
        derive.mockRestore();
    }
    const real = crypto.subtle.importKey.bind(crypto.subtle) as (
        ...asked: readonly unknown[]
    ) => Promise<CryptoKey>;
    const without = (...asked: readonly unknown[]): Promise<CryptoKey> =>
        asked[2] === 'AES-CBC' ? Promise.reject(cause) : real(...asked);
    const load = vi
        .spyOn(crypto.subtle, 'importKey')
        .mockImplementation(without as typeof crypto.subtle.importKey);
    try {
        const error = await refusal(read(bundle));
        expect([error.kind, error.cause]).toEqual(['unsupported', cause]);
    } finally {
        load.mockRestore();
    }
});

test('a refusal is named and says why', () => {
    const kinds: readonly UnbundleReason[] = [
        'too_large',
        'malformed',
        'unauthenticated',
        'old_algorithm',
        'unsupported',
        'iterations',
        'wrong_password',
        'undeciphered',
        'unreadable_key',
        'unreadable_certificate',
        'several_keys',
        'unpaired',
    ];
    const said = kinds.map((kind) => {
        const error = new UnbundleError(kind);
        expect([error.name, error.kind, error.old]).toEqual(['UnbundleError', kind, undefined]);
        expect(error.message).not.toContain('undefined');
        expect(error.message).not.toBe('');
        return error.message;
    });
    expect(new Set(said).size).toBe(kinds.length);
    const old = new UnbundleError('old_algorithm', { old: 'triple_des' });
    expect(old.message).toBe(
        'the bundle is written under an old algorithm, which is read only where it is allowed by name: triple_des',
    );
});

test('a bundle being read shows how far it was, and nothing it holds', () => {
    const reading = new Reading(SecretBytes.of(utf8('hunter2')), {
        password: Secret.of('hunter2'),
    });
    expect(JSON.stringify(reading)).toBe('{"bags":0,"certificates":0}');
    expect(inspect(reading)).toBe('Reading { bags: 0, certificates: 0 }');
});
