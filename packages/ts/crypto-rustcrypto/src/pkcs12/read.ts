// A PKCS#12 bundle anybody wrote, read by its password within bounds as the Rust crate's
// `RustCrypto::unbundled` reads it: its private key and its certificates, once its MAC holds.

import { type Bytes, same } from '@nightworksio/lunarlight-shared';
import { type DigestHash, PrivateKey, der, x509 } from '@nightworksio/lunarlight-crypto';
import { type Secret, type SecretBytes, inspectedAs } from '@nightworksio/lunarlight-secret';

import { macHolds, publicOf } from '../signing.ts';
import { withBytes } from '../wiping.ts';
import { LENGTHS, derived, pbkdf2 } from './derive.ts';
import { type Block, OLD_BLOCK, cbcOpened, rc2, tripleDes } from './old.ts';
import { base64 } from '@nightworksio/lunarlight-encoding';

const { INTEGER, NULL, OCTET_STRING, OID, Reader, SEQUENCE, SET, explicit, implicit, write } = der;

/**
 * The most bytes a bundle is read from: room for the longest key and ten of the longest
 * certificates that are read, and what is written around them.
 */
export const MOST_PKCS12_BYTES: number = 256 * 1024;

/** The most bags a bundle is read with, those inside others among them. */
export const MOST_PKCS12_BAGS = 64;

/** How deep bags are read inside others, the outermost the first. */
export const MOST_PKCS12_DEPTH = 4;

/**
 * The most iterations the keys of a bundle are derived with in all, unless the caller asks for
 * another bound: .NET's own. {@link Unbundling} says what is counted.
 */
export const MOST_PKCS12_READ_ITERATIONS = 1_000_000;

/**
 * An algorithm older bundles are written under, which is read only where the caller allows it by
 * its name: SHA-1, in the MAC or in the HMAC PBKDF2 derives a key with; triple DES under three keys,
 * in PBES2 or under the derivation of RFC 7292; and RC2 of 40 or 128 bits, under the same. The key
 * of 40 bits is one anybody can search for: what it encrypts, the certificates as a rule, is as good
 * as public.
 */
export type OldAlgorithm = 'sha1' | 'triple_des' | 'rc2';

/**
 * How a bundle is read: by which password, which may be empty, within how many iterations in all,
 * {@link MOST_PKCS12_READ_ITERATIONS} where it says none, and under which old algorithms, none where
 * it names none.
 *
 * A bundle is read as RFC 7292 lays one out, in DER, by its password alone. Its MAC is computed and
 * compared, in time that says nothing of where it differs, before anything in it is decrypted; one
 * with no MAC, or signed with a key in place of one, is not read. What it holds is refused rather
 * than passed over: a bag of a kind that is no key and no X.509 certificate refuses the bundle.
 *
 * It is read under a MAC of HMAC over SHA-256, SHA-384 or SHA-512, and under PBES2 of PBKDF2 with
 * HMAC over any of the three and AES-128, AES-192 or AES-256 in CBC, by the host's WebCrypto.
 *
 * Each derivation counts its own iterations: the key of the MAC, the key of a value under PBES2, and
 * the key and the IV of one under an older scheme, which are derived apart. A derivation of more
 * bytes than its hash has runs them once for each hash it takes, which is twice at most here, for a
 * key under SHA-1. RFC 7292's derivation over any hash but SHA-256 waits for WebCrypto at every
 * iteration, so as many of its take longer than PBKDF2's.
 */
export interface Unbundling {
    readonly password: Secret;
    readonly iterations?: number;
    readonly allowed?: readonly OldAlgorithm[];
}

/** What a bundle holds. */
export interface Unbundled {
    /** The private key, named as the bundle is, where it holds one. */
    readonly key: PrivateKey | undefined;
    /**
     * The certificates: the key's own first, where there is a key, and the others in the order the
     * bundle holds them.
     */
    readonly certificates: readonly x509.Certificate[];
}

/** Why a bundle is not read, by its name in every language. */
export type UnbundleReason =
    | 'too_large'
    | 'malformed'
    | 'unauthenticated'
    | 'old_algorithm'
    | 'unsupported'
    | 'iterations'
    | 'wrong_password'
    | 'undeciphered'
    | 'unreadable_key'
    | 'unreadable_certificate'
    | 'several_keys'
    | 'unpaired';

const UNBUNDLE_SAYS: Readonly<Record<UnbundleReason, string>> = {
    too_large: 'the bundle is larger than a bundle is read from',
    malformed: 'the bytes are not one PKCS#12 bundle in DER',
    unauthenticated: 'the bundle has no MAC to be held to',
    old_algorithm:
        'the bundle is written under an old algorithm, which is read only where it is allowed by name',
    unsupported:
        'the bundle is written under an algorithm, or holds a kind of value, that is not read here',
    iterations:
        "the bundle's keys are derived with no iterations, or with more than it is read within",
    wrong_password: "the password is not the bundle's, or the bundle was altered",
    undeciphered: 'a value of the bundle does not decrypt under its password',
    unreadable_key: "the bundle's key cannot be read",
    unreadable_certificate: 'a certificate of the bundle cannot be read',
    several_keys: 'the bundle holds more than one private key',
    unpaired: "no certificate of the bundle is its key's",
};

/**
 * Why a bundle is not read. None of it says anything of the password or the key. Its cause is the
 * `KeyError` or the `X509Error` a key or a certificate is refused with, or what the host's WebCrypto
 * threw, where there is one. A key whose public half is not worked out here is refused with a
 * `CryptoError` instead.
 */
export class UnbundleError extends Error {
    override readonly name = 'UnbundleError';
    /** Why, by the name a vector expects. */
    readonly kind: UnbundleReason;
    /** The old algorithm it is written under, where that is why. */
    readonly old: OldAlgorithm | undefined;

    constructor(kind: UnbundleReason, options: { cause?: unknown; old?: OldAlgorithm } = {}) {
        const { cause, old } = options;
        const said = UNBUNDLE_SAYS[kind];
        super(old === undefined ? said : `${said}: ${old}`, { cause });
        this.kind = kind;
        this.old = old;
    }
}

/** Object identifiers by their contents in base64, as they are looked up. */
const oid = (...content: number[]): string => base64(Uint8Array.from(content));
const PKCS = [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01];
const HMAC = [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x02];
const NIST = [0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04];
const DATA = oid(...PKCS, 0x07, 0x01);
const ENCRYPTED_DATA = oid(...PKCS, 0x07, 0x06);
const KEY_BAG = oid(...PKCS, 0x0c, 0x0a, 0x01, 0x01);
const SHROUDED_KEY_BAG = oid(...PKCS, 0x0c, 0x0a, 0x01, 0x02);
const CERT_BAG = oid(...PKCS, 0x0c, 0x0a, 0x01, 0x03);
const SAFE_CONTENTS_BAG = oid(...PKCS, 0x0c, 0x0a, 0x01, 0x06);
const X509_CERTIFICATE = oid(...PKCS, 0x09, 0x16, 0x01);
const PBES2 = oid(...PKCS, 0x05, 0x0d);
const PBKDF2 = oid(...PKCS, 0x05, 0x0c);

/** The hashes a MAC is taken over, and those PBKDF2's HMAC is. */
const HASHES: ReadonlyMap<string, DigestHash> = new Map<string, DigestHash>([
    [oid(0x2b, 0x0e, 0x03, 0x02, 0x1a), 'SHA-1'],
    [oid(...NIST, 0x02, 0x01), 'SHA-256'],
    [oid(...NIST, 0x02, 0x02), 'SHA-384'],
    [oid(...NIST, 0x02, 0x03), 'SHA-512'],
]);
const HMACS: ReadonlyMap<string, DigestHash> = new Map<string, DigestHash>([
    [oid(...HMAC, 0x07), 'SHA-1'],
    [oid(...HMAC, 0x09), 'SHA-256'],
    [oid(...HMAC, 0x0a), 'SHA-384'],
    [oid(...HMAC, 0x0b), 'SHA-512'],
]);

/** A cipher in CBC, and the bytes of its key. */
type Cipher = readonly ['aes' | 'triple_des' | 'rc2', number];

/** The ciphers of PBES2, and those of RFC 7292's own schemes, whose keys SHA-1 derives. */
const CIPHERS: ReadonlyMap<string, Cipher> = new Map<string, Cipher>([
    [oid(...NIST, 0x01, 0x02), ['aes', 16]],
    [oid(...NIST, 0x01, 0x16), ['aes', 24]],
    [oid(...NIST, 0x01, 0x2a), ['aes', 32]],
    [oid(0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x03, 0x07), ['triple_des', 24]],
]);
const SCHEMES: ReadonlyMap<string, readonly ['triple_des' | 'rc2', number]> = new Map<
    string,
    readonly ['triple_des' | 'rc2', number]
>([
    [oid(...PKCS, 0x0c, 0x01, 0x03), ['triple_des', 24]],
    [oid(...PKCS, 0x0c, 0x01, 0x05), ['rc2', 16]],
    [oid(...PKCS, 0x0c, 0x01, 0x06), ['rc2', 5]],
]);

/** A `NULL`, whole: the parameters a hash has, where it has any. */
const NULLED = write(NULL);

/** How a value is encrypted: the cipher, and its key and its IV, derived from the password. */
interface Under {
    readonly cipher: Cipher[0];
    readonly key: Bytes;
    readonly iv: Bytes;
}

/**
 * The private key and the certificates of the PKCS#12 bundle `bundle`, read as `unbundling` says.
 * It throws the {@link UnbundleError} of the first thing that refuses it: its size, its outermost
 * structure, its MAC and what that is taken under, then each value in the order the bundle holds
 * them, and last whether its key is one of its certificates'; and a `CryptoError` where that key's
 * public half is not worked out here. The host's own bound on iterations, as Cloudflare Workers has
 * one, refuses a bundle as `iterations`, and a cipher the host does not carry as `unsupported`.
 */
export async function unbundled(bundle: SecretBytes, unbundling: Unbundling): Promise<Unbundled> {
    return withBytes(bundle.expose(), async (bytes) => {
        if (bytes.length > MOST_PKCS12_BYTES) {
            throw new UnbundleError('too_large');
        }
        const reading = new Reading(bundle, unbundling);
        await reading.contents(await reading.authenticated(bytes));
        const { key, certificates } = reading;
        if (key === undefined || certificates.length === 0) {
            return { key, certificates };
        }
        const half = await publicOf(key);
        const at = certificates.findIndex((held) => held.key().equals(half));
        const own = certificates[at];
        if (own === undefined) {
            throw new UnbundleError('unpaired');
        }
        return { key, certificates: [own, ...certificates.filter((_, other) => other !== at)] };
    });
}

/** A bundle while it is read. */
export class Reading {
    readonly #bundle: SecretBytes;
    readonly #password: string;
    readonly #allowed: readonly OldAlgorithm[];
    /** The iterations it may still ask for. */
    #left: number;
    /** The bags read so far. */
    #bags = 0;
    key: PrivateKey | undefined;
    readonly certificates: x509.Certificate[] = [];

    constructor(bundle: SecretBytes, unbundling: Unbundling) {
        this.#bundle = bundle;
        this.#password = unbundling.password.expose();
        this.#allowed = unbundling.allowed ?? [];
        this.#left = unbundling.iterations ?? MOST_PKCS12_READ_ITERATIONS;
    }

    /** How far it is read, and nothing of the bundle, its password or its key. */
    toJSON(): { readonly bags: number; readonly certificates: number } {
        return { bags: this.#bags, certificates: this.certificates.length };
    }

    /** The `AuthenticatedSafe` of the bundle `bytes`, once its MAC holds. */
    async authenticated(bytes: Bytes): Promise<Bytes> {
        const bundle = sequence(bytes);
        if (!same(element(bundle, INTEGER), Uint8Array.of(3))) {
            return malformed();
        }
        const [named, content] = contentInfo(element(bundle, SEQUENCE));
        const mac = bundle.optional(SEQUENCE);
        ended(bundle);
        if (named !== DATA) {
            // Signed with a key in place of a MAC.
            throw new UnbundleError('unsupported');
        }
        const safe = whole(content, OCTET_STRING);
        if (mac === undefined) {
            throw new UnbundleError('unauthenticated');
        }
        await this.#held(mac, safe);
        return safe;
    }

    /** That the MAC whose `MacData` has the content `content` is `safe`'s under the password. */
    async #held(content: Bytes, safe: Bytes): Promise<void> {
        const mac = new Reader(content);
        const info = new Reader(element(mac, SEQUENCE));
        const [named, parameters] = algorithm(info);
        const tag = element(info, OCTET_STRING);
        ended(info);
        const salt = element(mac, OCTET_STRING);
        const count = mac.optional(INTEGER) ?? Uint8Array.of(1);
        ended(mac);
        const hash = HASHES.get(named) ?? unsupported();
        parameterless(parameters);
        this.#hashesWith(hash);
        const iterations = this.#iterations(count);
        const length = LENGTHS[hash];
        const key = await derived(hash, 'mac', this.#password, salt, iterations, length);
        if (!(await withBytes(key, (bytes) => macHolds(hash, bytes, safe, tag)))) {
            throw new UnbundleError('wrong_password');
        }
    }

    /** Reads the bags of each part of the `AuthenticatedSafe` `safe`. */
    async contents(safe: Bytes): Promise<void> {
        const parts = sequence(safe);
        while (!parts.empty()) {
            const [named, content] = contentInfo(element(parts, SEQUENCE));
            if (named === DATA) {
                await this.#safe(whole(content, OCTET_STRING), 1);
            } else if (named === ENCRYPTED_DATA) {
                await withBytes(await this.#encryptedData(content), (plain) =>
                    this.#safe(plain, 1),
                );
            } else {
                unsupported();
            }
        }
    }

    /** What the `EncryptedData` `content` holds, decrypted. */
    async #encryptedData(content: Bytes): Promise<Bytes> {
        const data = sequence(content);
        if (!same(element(data, INTEGER), Uint8Array.of(0))) {
            return malformed();
        }
        const information = new Reader(element(data, SEQUENCE));
        ended(data);
        if (base64(element(information, OID)) !== DATA) {
            return unsupported();
        }
        const named = algorithm(information);
        const sealed = element(information, implicit(0));
        ended(information);
        return this.#opened(named, sealed);
    }

    /** Reads the bags of the `SafeContents` `contents`, which is `depth` deep. */
    async #safe(contents: Bytes, depth: number): Promise<void> {
        if (depth > MOST_PKCS12_DEPTH) {
            throw new UnbundleError('too_large');
        }
        const bags = sequence(contents);
        while (!bags.empty()) {
            const bag = new Reader(element(bags, SEQUENCE));
            this.#bags += 1;
            if (this.#bags > MOST_PKCS12_BAGS) {
                throw new UnbundleError('too_large');
            }
            const named = base64(element(bag, OID));
            const value = element(bag, explicit(0));
            // A name and an identifier of the pair, which its key tells better: they are read past.
            bag.optional(SET);
            ended(bag);
            if (named === KEY_BAG) {
                this.#private(value);
            } else if (named === SHROUDED_KEY_BAG) {
                const shrouded = sequence(value);
                const under = algorithm(shrouded);
                const sealed = element(shrouded, OCTET_STRING);
                ended(shrouded);
                await withBytes(await this.#opened(under, sealed), (plain) => {
                    this.#private(plain);
                });
            } else if (named === CERT_BAG) {
                this.#certificate(value);
            } else if (named === SAFE_CONTENTS_BAG) {
                await this.#safe(value, depth + 1);
            } else {
                unsupported();
            }
        }
    }

    /** Reads the private key whose PKCS#8 is `pkcs8`. */
    #private(pkcs8: Bytes): void {
        if (this.key !== undefined) {
            throw new UnbundleError('several_keys');
        }
        try {
            this.key = PrivateKey.fromPkcs8(this.#bundle.derived(pkcs8));
        } catch (cause) {
            throw new UnbundleError('unreadable_key', { cause });
        }
    }

    /** Reads the certificate the `CertBag` `value` holds. */
    #certificate(value: Bytes): void {
        const bag = sequence(value);
        const named = base64(element(bag, OID));
        const held = element(bag, explicit(0));
        ended(bag);
        if (named !== X509_CERTIFICATE) {
            unsupported();
        }
        const written = whole(held, OCTET_STRING);
        try {
            this.certificates.push(x509.Certificate.read(written));
        } catch (cause) {
            throw new UnbundleError('unreadable_certificate', { cause });
        }
    }

    /** What `sealed` holds under the algorithm `named` and the parameters beside it. */
    async #opened([named, parameters]: readonly [string, Bytes], sealed: Bytes): Promise<Bytes> {
        const under =
            named === PBES2 ? await this.#pbes2(parameters) : await this.#old(named, parameters);
        const { cipher, key, iv } = under;
        return withBytes(key, async (bytes) => {
            if (cipher === 'aes') {
                return aesOpened(bytes, iv, sealed);
            }
            const block: Block = cipher === 'rc2' ? rc2(bytes) : tripleDes(bytes);
            const plain = cbcOpened(block, iv, sealed);
            if (plain === undefined) {
                throw new UnbundleError('undeciphered');
            }
            return plain;
        });
    }

    /** What the `PBES2-params` `content` derive: a key by PBKDF2, for a cipher that carries its IV. */
    async #pbes2(content: Bytes): Promise<Under> {
        const parameters = sequence(content);
        const [derivation, written] = algorithm(parameters);
        const [scheme, vector] = algorithm(parameters);
        ended(parameters);
        if (derivation !== PBKDF2) {
            return unsupported();
        }
        const asked = sequence(written);
        // A salt from another source is a choice RFC 8018 leaves for later.
        const salt = element(asked, OCTET_STRING);
        const count = element(asked, INTEGER);
        const stated = asked.optional(INTEGER);
        const hash = pseudorandom(asked);
        const [cipher, length] = CIPHERS.get(scheme) ?? unsupported();
        const iv = whole(vector, OCTET_STRING);
        if (stated !== undefined && !same(stated, Uint8Array.of(length))) {
            return malformed();
        }
        this.#hashesWith(hash);
        if (cipher === 'triple_des') {
            this.#allows(cipher);
        }
        const iterations = this.#iterations(count);
        try {
            const key = await pbkdf2(hash, this.#password, salt, iterations, length);
            return { cipher, key, iv };
        } catch (cause) {
            // A host that derives with fewer iterations than were asked, as a Worker does.
            throw new UnbundleError('iterations', { cause });
        }
    }

    /**
     * What the `pkcs-12PbeParams` `content` derive with SHA-1 for the old scheme `named`: a key of
     * its length and an IV.
     */
    async #old(named: string, content: Bytes): Promise<Under> {
        const [cipher, length] = SCHEMES.get(named) ?? unsupported();
        const parameters = sequence(content);
        const salt = element(parameters, OCTET_STRING);
        const count = element(parameters, INTEGER);
        ended(parameters);
        this.#allows(cipher);
        // The key and the IV are derived apart, so each takes its own.
        this.#iterations(count);
        const iterations = this.#iterations(count);
        const of = (use: 'key' | 'iv', bytes: number): Promise<Bytes> =>
            derived('SHA-1', use, this.#password, salt, iterations, bytes);
        return { cipher, key: await of('key', length), iv: await of('iv', OLD_BLOCK) };
    }

    /** That a bundle may hash with `hash`. */
    #hashesWith(hash: DigestHash): void {
        if (hash === 'SHA-1') {
            this.#allows('sha1');
        }
    }

    /** That the caller allowed `old`. */
    #allows(old: OldAlgorithm): void {
        if (!this.#allowed.includes(old)) {
            throw new UnbundleError('old_algorithm', { old });
        }
    }

    /**
     * The iterations the `INTEGER` of the content `count` asks for, taken from those that are left,
     * once for each derivation.
     */
    #iterations(count: Bytes): number {
        const digits = der.unsigned(count) ?? malformed();
        const asked = digits.reduce((sum, byte) => sum * 256 + byte, 0);
        const within = asked > 0 && asked <= this.#left;
        if (!within) {
            throw new UnbundleError('iterations');
        }
        this.#left -= asked;
        return asked;
    }
}
inspectedAs(Reading, 'Reading', (one) => one.toJSON());

/**
 * The hash of the HMAC the `prf` that `parameters` ends in names: SHA-1 where it names none, which
 * RFC 8018 has as the default.
 */
function pseudorandom(parameters: der.Reader): DigestHash {
    if (parameters.empty()) {
        return 'SHA-1';
    }
    const [named, beside] = algorithm(parameters);
    ended(parameters);
    const hash = HMACS.get(named) ?? unsupported();
    parameterless(beside);
    return hash;
}

/**
 * What `sealed` holds under AES in CBC, by WebCrypto, which takes PKCS#7's padding off: an
 * {@link UnbundleError} of `unsupported` where the host carries no AES of a key that long, and of
 * `undeciphered` where it does not decrypt.
 */
async function aesOpened(key: Bytes, iv: Bytes, sealed: Bytes): Promise<Bytes> {
    let cipher: CryptoKey;
    try {
        cipher = await crypto.subtle.importKey('raw', key, 'AES-CBC', false, ['decrypt']);
    } catch (cause) {
        throw new UnbundleError('unsupported', { cause });
    }
    try {
        return new Uint8Array(await crypto.subtle.decrypt({ name: 'AES-CBC', iv }, cipher, sealed));
    } catch (cause) {
        throw new UnbundleError('undeciphered', { cause });
    }
}

function malformed(): never {
    throw new UnbundleError('malformed');
}

function unsupported(): never {
    throw new UnbundleError('unsupported');
}

/** A reader over the content of the `SEQUENCE` that is the whole of `written`. */
function sequence(written: Bytes): der.Reader {
    return new Reader(whole(written, SEQUENCE));
}

/** The content of the element of tag `tag` that is the whole of `written`. */
function whole(written: Bytes, tag: number): Bytes {
    return der.whole(written, tag) ?? malformed();
}

/** The content of the next element of `reader`, which is to be `tag`. */
function element(reader: der.Reader, tag: number): Bytes {
    return reader.element(tag) ?? malformed();
}

/** That `reader` holds nothing more. */
function ended(reader: der.Reader): void {
    if (!reader.empty()) {
        malformed();
    }
}

/** The type of the `ContentInfo` of the content `content`, and what its `[0]` holds. */
function contentInfo(content: Bytes): readonly [string, Bytes] {
    const info = new Reader(content);
    const named = base64(element(info, OID));
    const held = element(info, explicit(0));
    ended(info);
    return [named, held];
}

/**
 * The algorithm the next `AlgorithmIdentifier` of `reader` names, and its parameters as they are
 * written, no bytes where it has none.
 */
function algorithm(reader: der.Reader): readonly [string, Bytes] {
    const identifier = new Reader(element(reader, SEQUENCE));
    const named = base64(element(identifier, OID));
    return [named, identifier.rest()];
}

/** That a hash's parameters are the `NULL` or the nothing one has. */
function parameterless(parameters: Bytes): void {
    if (parameters.length > 0 && !same(parameters, NULLED)) {
        malformed();
    }
}
