// A PKCS#12 bundle (RFC 7292) of a certificate and its private key, as a server that takes its
// certificate and key as one file reads it, byte for byte as the Rust crate's
// `RustCrypto::bundled` writes it: laid out as RFC 7292 has it, under algorithms that OpenSSL,
// .NET, the JVM and Windows each read.
//
// - The certificate, in a `certBag`, is encrypted under PBES2 (RFC 8018): PBKDF2 with HMAC-SHA256
//   over the password's UTF-8 and a salt of 16 bytes, and AES-256-CBC with an IV of 16 bytes and
//   PKCS#7's padding, in an `encryptedData`.
// - The private key, its PKCS#8, is a `pkcs8ShroudedKeyBag` encrypted the same way under a salt and
//   an IV of its own, in a `data`.
// - Both bags carry a `localKeyId`, the SHA-256 of the certificate's DER, by which a reader pairs
//   the key with its certificate: OpenSSL's `pkcs12` writes its SHA-1 there, and a reader only
//   compares the two bags' identifiers, so either pairs them. They also carry a `friendlyName` in a
//   `BMPString` where the caller names one.
// - The whole is held to an HMAC-SHA256 under the key RFC 7292's appendix B derives from the
//   password with SHA-256, as a `BMPString` ending in two zero bytes, and a salt of 16 bytes. Its
//   iterations are left out where they are one, as `macData` takes one by default.
//
// The salts and the IVs are drawn sixteen bytes at a time, in this order: the certificate's salt
// and IV, the key's salt and IV, and the MAC's salt, so that bytes a test chose make the same
// bundle in every language.

import {
    type Bytes,
    HOST_RANDOM,
    type Random,
    bytewise,
    joined,
    sha256,
    utf8,
} from '@nightworksio/lunarlight-bytes';
import { CryptoError, type PrivateKey, der, type x509 } from '@nightworksio/lunarlight-crypto';
import { type Secret, SecretBytes } from '@nightworksio/lunarlight-secret';

import { mac, publicOf } from './signing.ts';
import { withBytes } from './wiping.ts';

const { NULL, OCTET_STRING, OID, SEQUENCE, SET, explicit, implicit, integer, tag, write } = der;

/** The iterations each key of a bundle is derived with, where the caller names no other. */
export const PKCS12_ITERATIONS = 10_000;

/**
 * The fewest iterations a key of a bundle is derived with, unless the bundling asks for fewer by
 * name with `belowFloor`: OpenSSL's and .NET's default too, so that a password on a bundle costs a
 * guess as much as their bundles do.
 */
export const FLOOR_PKCS12_ITERATIONS = 10_000;

/**
 * The most iterations a key of a bundle is derived with. .NET reads a bundle whose derivations take
 * at most 1,000,000 iterations in all, and a bundle derives three keys; and Cloudflare Workers'
 * WebCrypto derives none past 100,000, so every implementation writes what the others do.
 */
export const MOST_PKCS12_ITERATIONS = 100_000;

/** The bytes of each salt and of each IV a bundle is written with. */
export const PKCS12_SALT_LENGTH = 16;

/** The bytes SHA-256 hashes at a time, which RFC 7292's derivation fills its salt and its password out to. */
const SHA256_BLOCK = 64;

/** The identifier RFC 7292's derivation takes for a MAC's key. */
const MAC_KEY = 3;

/** The object identifiers written here, as DER. */
const oid = (...content: number[]): Bytes => write(OID, Uint8Array.from(content));
const PKCS = [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01];
const DATA = oid(...PKCS, 0x07, 0x01);
const ENCRYPTED_DATA = oid(...PKCS, 0x07, 0x06);
const SHROUDED_KEY_BAG = oid(...PKCS, 0x0c, 0x0a, 0x01, 0x02);
const CERT_BAG = oid(...PKCS, 0x0c, 0x0a, 0x01, 0x03);
const X509_CERTIFICATE = oid(...PKCS, 0x09, 0x16, 0x01);
const FRIENDLY_NAME = oid(...PKCS, 0x09, 0x14);
const LOCAL_KEY_ID = oid(...PKCS, 0x09, 0x15);
const PBES2 = oid(...PKCS, 0x05, 0x0d);
const PBKDF2 = oid(...PKCS, 0x05, 0x0c);
const HMAC_WITH_SHA256 = oid(0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x02, 0x09);
const AES256_CBC = oid(0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x01, 0x2a);
const SHA256 = oid(0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01);

/** The tag of a `BMPString`. */
const BMP_STRING = tag('universal', false, 30);

/**
 * How a bundle is written: under which password, which may be empty, filed under which name, and
 * with how many iterations its keys are derived, {@link PKCS12_ITERATIONS} where it says none, and
 * at least {@link FLOOR_PKCS12_ITERATIONS} unless `belowFloor` says otherwise.
 */
export interface Bundling {
    readonly password: Secret;
    readonly name?: string;
    readonly iterations?: number;
    /**
     * Whether it is written even where its iterations are fewer than the floor. It is for a test,
     * which writes bundles by the hundred, and for a reader that takes fewer iterations and cannot
     * be changed. A bundle written so is as cheap to guess the password of as its iterations say.
     */
    readonly belowFloor?: boolean;
}

/** Why a bundle is not written, by its name in every language. */
export type BundleReason = 'iterations' | 'below_floor' | 'name' | 'unpaired';

const BUNDLE_SAYS: Readonly<Record<BundleReason, string>> = {
    iterations: `a bundle's keys are derived with 1 to ${MOST_PKCS12_ITERATIONS} iterations`,
    below_floor: `a bundle's keys are derived with at least ${FLOOR_PKCS12_ITERATIONS} iterations, unless it is written below the floor`,
    name: "a bundle's name is of at least one character, each of Unicode's first plane",
    unpaired: 'the key is not the one the certificate is for',
};

/**
 * Why a bundle is not written: `iterations`, `below_floor`, `name` or `unpaired`. A key whose public half is not
 * worked out here, and a source that gives no random bytes, are refused with a `CryptoError`.
 */
export class BundleError extends Error {
    override readonly name = 'BundleError';
    /** Why, by the name a vector expects. */
    readonly kind: BundleReason;

    constructor(kind: BundleReason) {
        super(BUNDLE_SAYS[kind]);
        this.kind = kind;
    }
}

/**
 * `certificate` and `key` in a PKCS#12 bundle written as `bundling` says, its salts and IVs drawn
 * from `random`, the host's where none is given. It holds the private key, so it is answered as a
 * secret, named as the key is. It throws the {@link BundleError} `iterations`, `below_floor` or
 * `name` where `bundling` asks for what is not written, `unpaired` where `key` is not the key `certificate` is
 * for, and a `CryptoError` where its public half is not worked out here (`refused`) or `random`
 * gives no bytes (`unsealable`), asked in that order.
 */
export async function bundled(
    certificate: x509.Certificate,
    key: PrivateKey,
    bundling: Bundling,
    random: Random = HOST_RANDOM,
): Promise<SecretBytes> {
    const iterations = bundling.iterations ?? PKCS12_ITERATIONS;
    if (!Number.isInteger(iterations) || iterations < 1 || iterations > MOST_PKCS12_ITERATIONS) {
        throw new BundleError('iterations');
    }
    if (bundling.belowFloor !== true && iterations < FLOOR_PKCS12_ITERATIONS) {
        throw new BundleError('below_floor');
    }
    const name = bundling.name === undefined ? undefined : bmp(bundling.name);
    if (!(await publicOf(key)).equals(certificate.key())) {
        throw new BundleError('unpaired');
    }
    const drawn = new Uint8Array(5 * PKCS12_SALT_LENGTH);
    try {
        random(drawn);
    } catch {
        throw new CryptoError('unsealable', key.name());
    }
    const [certificateSalt, certificateIv, keySalt, keyIv, macSalt] = [0, 1, 2, 3, 4].map((at) =>
        drawn.slice(at * PKCS12_SALT_LENGTH, (at + 1) * PKCS12_SALT_LENGTH),
    ) as [Bytes, Bytes, Bytes, Bytes, Bytes];
    const password = bundling.password.expose();
    const attributes = attributesOf(sha256(certificate.der()), name);

    const bag = write(
        SEQUENCE,
        X509_CERTIFICATE,
        write(explicit(0), write(OCTET_STRING, certificate.der())),
    );
    const certificates = safeContents(CERT_BAG, bag, attributes);
    const [certificateAlgorithm, certificateEncrypted] = await shrouded(
        password,
        certificateSalt,
        certificateIv,
        iterations,
        certificates,
    );
    const information = write(
        SEQUENCE,
        DATA,
        certificateAlgorithm,
        write(implicit(0), certificateEncrypted),
    );
    const first = contentInfo(
        ENCRYPTED_DATA,
        write(SEQUENCE, integer(Uint8Array.of(0)), information),
    );

    const [keyAlgorithm, keyEncrypted] = await withBytes(key.exposePkcs8(), (pkcs8) =>
        shrouded(password, keySalt, keyIv, iterations, pkcs8),
    );
    const shroudedKey = write(SEQUENCE, keyAlgorithm, write(OCTET_STRING, keyEncrypted));
    const keys = safeContents(SHROUDED_KEY_BAG, shroudedKey, attributes);
    const second = contentInfo(DATA, write(OCTET_STRING, keys));

    const safe = write(SEQUENCE, first, second);
    const macKey = macKeyOf(password, macSalt, iterations);
    const digest = await withBytes(macKey, (bytes) => mac('SHA-256', bytes, safe));
    const macData = write(
        SEQUENCE,
        write(SEQUENCE, write(SEQUENCE, SHA256, write(NULL)), write(OCTET_STRING, digest)),
        write(OCTET_STRING, macSalt),
        // `macData` takes one iteration by default, and DER leaves out a value its field takes by
        // default.
        iterations === 1 ? new Uint8Array() : counted(iterations),
    );
    const authenticated = contentInfo(DATA, write(OCTET_STRING, safe));
    const bundle = write(SEQUENCE, integer(Uint8Array.of(3)), authenticated, macData);
    return withBytes(bundle, (bytes) => new SecretBytes(bytes, key.name()));
}

/**
 * `name` as the content of a `BMPString`: UTF-16, big-endian, of the characters of Unicode's first
 * plane alone. It throws the {@link BundleError} `name` where it is empty or holds another.
 */
function bmp(name: string): Bytes {
    if (name === '' || !/^[\0-퟿-￿]*$/.test(name)) {
        throw new BundleError('name');
    }
    return utf16(name);
}

/** `text` as UTF-16, big-endian: a character past the first plane in two units, as OpenSSL writes a password. */
function utf16(text: string): Bytes {
    return Uint8Array.from({ length: text.length * 2 }, (_, at) => {
        // One unit, cut out alone, so a character past the first plane is read as its two.
        const unit = Number(text.slice(at >> 1, (at >> 1) + 1).codePointAt(0));
        return at % 2 === 0 ? unit >> 8 : unit & 0xff;
    });
}

/** `iterations` as a DER `INTEGER`. */
function counted(iterations: number): Bytes {
    const bytes = new Uint8Array(4);
    new DataView(bytes.buffer).setUint32(0, iterations);
    return integer(bytes);
}

/** A `ContentInfo` of the type `named`, `[0]` around `content`. */
function contentInfo(named: Bytes, content: Bytes): Bytes {
    return write(SEQUENCE, named, write(explicit(0), content));
}

/** The `SafeContents` of one bag of the type `named`, whose value is `value`, with `attributes`. */
function safeContents(named: Bytes, value: Bytes, attributes: Bytes): Bytes {
    return write(SEQUENCE, write(SEQUENCE, named, write(explicit(0), value), attributes));
}

/**
 * The `SET OF` the attributes of a bag: its `localKeyId`, `identifier`, and its `friendlyName`
 * where it has the `BMPString` `name`, in the order DER sorts a set's members in, by their bytes.
 */
function attributesOf(identifier: Bytes, name: Bytes | undefined): Bytes {
    const attribute = (named: Bytes, value: Bytes): Bytes =>
        write(SEQUENCE, named, write(SET, value));
    const members = [attribute(LOCAL_KEY_ID, write(OCTET_STRING, identifier))];
    if (name !== undefined) {
        members.push(attribute(FRIENDLY_NAME, write(BMP_STRING, name)));
    }
    return write(SET, ...members.toSorted(bytewise));
}

/**
 * The PBES2 `AlgorithmIdentifier` of a value encrypted under `salt`, `iv` and `iterations`, and
 * `plain` encrypted under it with AES-256-CBC, which WebCrypto pads as PKCS#7 pads, under the key
 * PBKDF2 derives from the UTF-8 of `password`.
 */
async function shrouded(
    password: string,
    salt: Bytes,
    iv: Bytes,
    iterations: number,
    plain: Bytes,
): Promise<[Bytes, Bytes]> {
    const derived = await withBytes(utf8(password), async (bytes) => {
        const base = await crypto.subtle.importKey('raw', bytes, 'PBKDF2', false, ['deriveBits']);
        return new Uint8Array(
            await crypto.subtle.deriveBits(
                { name: 'PBKDF2', hash: 'SHA-256', salt, iterations },
                base,
                256,
            ),
        );
    });
    const encrypted = await withBytes(derived, async (bytes) => {
        const cipher = await crypto.subtle.importKey('raw', bytes, 'AES-CBC', false, ['encrypt']);
        return new Uint8Array(await crypto.subtle.encrypt({ name: 'AES-CBC', iv }, cipher, plain));
    });
    const algorithm = write(
        SEQUENCE,
        PBES2,
        write(
            SEQUENCE,
            write(
                SEQUENCE,
                PBKDF2,
                write(
                    SEQUENCE,
                    write(OCTET_STRING, salt),
                    counted(iterations),
                    write(SEQUENCE, HMAC_WITH_SHA256, write(NULL)),
                ),
            ),
            write(SEQUENCE, AES256_CBC, write(OCTET_STRING, iv)),
        ),
    );
    return [algorithm, encrypted];
}

/**
 * The key RFC 7292's appendix B derives for a MAC from `password` and `salt` with `iterations` of
 * SHA-256: the hash of a block of the identifier 3, the salt and the password as a `BMPString`
 * ending in two zero bytes, each repeated to a whole number of blocks, hashed again `iterations`
 * less one times. A key of SHA-256's length takes one hash, so the derivation's later rounds are
 * never reached. Every copy it writes of the password, and every key but the last, is wiped once
 * it is hashed. Exported for the tests, which hold it to OpenSSL's.
 */
export function macKeyOf(password: string, salt: Bytes, iterations: number): Bytes {
    const written = utf16(password);
    const unicode = joined([written, new Uint8Array(2)]);
    const parts = [new Uint8Array(SHA256_BLOCK).fill(MAC_KEY), filled(salt), filled(unicode)];
    const input = joined(parts);
    let key = sha256(input);
    for (const copy of [written, unicode, ...parts, input]) {
        copy.fill(0);
    }
    for (let round = 1; round < iterations; round += 1) {
        const again = sha256(key);
        key.fill(0);
        key = again;
    }
    return key;
}

/** `bytes` repeated to the least whole number of SHA-256's blocks that holds them. */
function filled(bytes: Bytes): Bytes {
    const length = Math.ceil(bytes.length / SHA256_BLOCK) * SHA256_BLOCK;
    const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    return Uint8Array.from({ length }, (_, at) => view.getUint8(at % bytes.length));
}
