// Signatures made and checked with WebCrypto, as the Rust crate's implementation of the `Signer`
// and `Verifier` ports makes and checks them: the one place in these packages that asks WebCrypto
// to sign or verify. A key is checked before WebCrypto is asked, so a key every implementation
// refuses is refused here too, by the same name.

import { type Bytes, fromLenientBase64 } from '@nightworksio/lunarlight-bytes';
import {
    type Algorithm,
    CryptoError,
    type DigestHash,
    FEWEST_RSA_BITS,
    type Hash,
    type KeyKind,
    type PrivateKey,
    PublicKey,
    SharedKey,
    curveLength,
    curveOf,
    digestHashNamed,
    fits,
    hashOf,
    keyOf,
    signs,
} from '@nightworksio/lunarlight-crypto';

import { ed25519Imported, ed25519Signed, ed25519Verifies } from './ed25519.ts';
import { mlDsaHolds } from './mldsa.ts';
import { withBytes } from './wiping.ts';

/** A hash an HMAC is made over: SHA-1 beside the ports' three, for the senders that still sign with it. */
export type MacHash = Hash | 'SHA-1';

/** What WebCrypto imports a key of an RSA or ECDSA algorithm as, and signs and verifies with it as. */
type Scheme = readonly [
    RsaHashedImportParams | EcKeyImportParams,
    RsaPssParams | EcdsaParams | string,
];

/**
 * The HMAC of `message` under the bytes `key`, over `hash`. It is what the ports sign an HMAC with,
 * and SHA-1 besides, which nothing new is signed with and the ports do not name.
 */
export async function mac(hash: MacHash, key: Bytes, message: Bytes): Promise<Bytes> {
    return new Uint8Array(await crypto.subtle.sign('HMAC', await hmacKey(hash, key), message));
}

/**
 * Whether `signature` is the HMAC of `message` under the bytes `key` over `hash`, compared by
 * WebCrypto in time that says nothing of where the two differ.
 */
export async function macHolds(
    hash: MacHash,
    key: Bytes,
    message: Bytes,
    signature: Bytes,
): Promise<boolean> {
    return crypto.subtle.verify('HMAC', await hmacKey(hash, key), signature, message);
}

/**
 * The HMAC of `message` under `key`, over `hash`, as the Rust crate's `lunarlight_crypto::hmac`
 * computes it in place: as many bytes as the hash's digest. The name is held to
 * `digestHashNamed` first, so a name in another case, or one of WebCrypto's own, is refused with a
 * `TypeError`, as the crate holds none but its own. WebCrypto answers no HMAC at once, so the
 * answer is a promise here where the crate's is not.
 */
export async function hmac(key: SharedKey, hash: DigestHash, message: Bytes): Promise<Bytes> {
    return withBytes(key.exposeBytes(), (bytes) => mac(named(hash), bytes, message));
}

/**
 * Whether `tag` is the HMAC of `message` under `key` over `hash`, compared by WebCrypto in time
 * that says nothing of where the two differ, as the Rust crate's `lunarlight_crypto::hmac_holds`
 * compares it. A tag of another length is not the HMAC.
 */
export async function hmacHolds(
    key: SharedKey,
    hash: DigestHash,
    message: Bytes,
    tag: Bytes,
): Promise<boolean> {
    return withBytes(key.exposeBytes(), (bytes) => macHolds(named(hash), bytes, message, tag));
}

/** `hash`, where it is one of the crate's by the name it gives it, or a `TypeError`. */
function named(hash: DigestHash): DigestHash {
    const found = digestHashNamed(hash);
    if (found === undefined) {
        throw new TypeError(`no hash is named ${JSON.stringify(hash)}`);
    }
    return found;
}

/**
 * The signature of `message` by `key` under `algorithm`, as the `Signer` port makes it: an ECDSA
 * signature is `r` and `s` at the full length of the curve, and an RSA-PSS one is salted with as
 * many bytes as its hash has.
 *
 * It throws a `CryptoError` of `wrong_key` where the key is not of the kind the algorithm takes,
 * of `unsupported` for an algorithm that is checked and never made (RSA over SHA-1, ML-DSA), and of
 * `refused` where the key is refused: an RSA key the crypto package's key does not take, a private
 * key whose public half is not its own, or one WebCrypto does not import.
 */
export async function sign(
    algorithm: Algorithm,
    key: SharedKey | PrivateKey,
    message: Bytes,
): Promise<Bytes> {
    const name = key.name();
    if (!fits(algorithm, kindOf(key))) {
        throw new CryptoError('wrong_key', name, algorithm);
    }
    if (!signs(algorithm)) {
        throw new CryptoError('unsupported', undefined, algorithm);
    }
    // What throws on the way is refused as what signs nothing is.
    const signature = await signedWith(algorithm, key, message).catch(() => undefined);
    return signature ?? reject(new CryptoError('refused', name));
}

/** The signature of `message` by `key` under `algorithm`, which fits it, or nothing. */
async function signedWith(
    algorithm: Algorithm,
    key: SharedKey | PrivateKey,
    message: Bytes,
): Promise<Bytes | undefined> {
    if (key instanceof SharedKey) {
        return withBytes(key.exposeBytes(), (secret) => mac(hashOf(algorithm), secret, message));
    }
    return algorithm === 'Ed25519'
        ? ed25519Signed(key, message)
        : signedBy(algorithm, key, message);
}

/**
 * Whether `signature` is `key`'s signature of `message` under `algorithm`, as the `Verifier` port
 * checks it. A signature that does not hold is `false`, and so is one that cannot be read as a
 * signature at all, and one by a point that is not on its curve.
 *
 * It throws a `CryptoError` of `wrong_key` where the key is not of the kind the algorithm takes,
 * and of `refused` for an RSA key that is not taken from `fewestRsaBits` up, as the crypto
 * package's key says: a caller that has promised to take what another verifier takes moves the
 * floor, as the Rust crate's `taking_rsa_from` does. ECDSA over the other curve's hash and RSA over
 * SHA-1 are checked as WebCrypto checks them, and ML-DSA here, with an empty context, as WebCrypto
 * in a Worker checks none.
 */
export async function verify(
    algorithm: Algorithm,
    key: SharedKey | PublicKey,
    message: Bytes,
    signature: Bytes,
    fewestRsaBits: number = FEWEST_RSA_BITS,
): Promise<boolean> {
    if (!fits(algorithm, kindOf(key))) {
        throw new CryptoError(
            'wrong_key',
            key instanceof SharedKey ? key.name() : undefined,
            algorithm,
        );
    }
    if (key instanceof SharedKey) {
        return withBytes(key.exposeBytes(), (secret) =>
            macHolds(hashOf(algorithm), secret, message, signature),
        );
    }
    if (algorithm === 'Ed25519') {
        return ed25519Verifies(key, message, signature);
    }
    const material = key.material();
    if (material.kind === 'ml_dsa') {
        return mlDsaHolds(material.parameters, material.key, message, signature);
    }
    if (!key.takesFrom(fewestRsaBits)) {
        throw new CryptoError('refused');
    }
    return holds(schemeOf(algorithm), key, message, signature);
}

/**
 * The public half of `key`, as the `Signer` port works it out: what is published so that others
 * can check what it signs. It throws a `CryptoError` of `unsupported_key`, naming the kind, where
 * the runtime's WebCrypto carries no key of the kind, as one without Ed25519 throws
 * `NotSupportedError`; and of `refused` where WebCrypto refuses the key itself, and for an RSA key
 * the crypto package's key does not take.
 */
export async function publicOf(key: PrivateKey): Promise<PublicKey> {
    const kind = key.kind();
    const refused = new CryptoError('refused', key.name());
    // An Ed25519 key is imported from its seed, as the crypto package reads it, and its public half
    // is the seed's, which the public key it carries, where it carries one, is held to.
    const ed25519 = kind === 'ed25519' ? (ed25519Imported(key) ?? reject(refused)) : undefined;
    let half: PublicKey;
    try {
        const imported = await withBytes(ed25519?.pkcs8 ?? key.exposePkcs8(), (pkcs8) =>
            crypto.subtle.importKey('pkcs8', pkcs8, importedAs(kind), true, ['sign']),
        );
        const jwk = (await crypto.subtle.exportKey('jwk', imported)) as Record<string, unknown>;
        // WebCrypto writes every number of a key in base64url.
        const number = (member: string) =>
            fromLenientBase64(String(jwk[member]).replaceAll('-', '+').replaceAll('_', '/'));
        const curve = curveOf(kind);
        if (kind === 'rsa') {
            half = PublicKey.rsa(number('n'), number('e'));
        } else if (curve === undefined) {
            half = PublicKey.ed25519(number('x'));
            const carried = ed25519?.carried;
            if (carried !== undefined && !half.equals(PublicKey.ed25519(carried))) {
                return reject(refused);
            }
        } else {
            half = PublicKey.ec(curve, Uint8Array.from([0x04, ...number('x'), ...number('y')]));
        }
    } catch (error) {
        // A runtime that carries nothing of the kind refuses no key: another one takes it.
        const unsupported = error instanceof DOMException && error.name === 'NotSupportedError';
        throw unsupported
            ? new CryptoError('unsupported_key', key.name(), undefined, kind)
            : refused;
    }
    return half.takes() ? half : reject(refused);
}

/**
 * The signature of `message` by the RSA or ECDSA key `key`, or nothing where it is refused. A key
 * signs only what its public half checks, as the Rust crate's keys do: one whose public half is
 * not its own, or a runtime that signs wrong, would sign what no one checks.
 */
async function signedBy(
    algorithm: Algorithm,
    key: PrivateKey,
    message: Bytes,
): Promise<Bytes | undefined> {
    const half = await publicOf(key);
    const scheme = schemeOf(algorithm);
    const made = await withBytes(key.exposePkcs8(), (pkcs8) =>
        crypto.subtle.importKey('pkcs8', pkcs8, scheme[0], false, ['sign']),
    );
    const signature = new Uint8Array(await crypto.subtle.sign(scheme[1], made, message));
    return (await holds(scheme, half, message, signature)) ? signature : undefined;
}

/**
 * Whether `signature` is the RSA or ECDSA key `key`'s of `message`, as `scheme` checks it. An RSA
 * key WebCrypto does not import is refused, as the Rust crate refuses one its library does not
 * take; an ECDSA point it does not import is one not on its curve, which signed nothing.
 *
 * A signature is as long as the key writes one: an ECDSA one twice its curve's length, and an RSA
 * one, once its key is taken, as long as the modulus in bytes, as RFC 8017 has a verifier check
 * first. Node takes an RSA-PSS signature whose leading zero byte is dropped, which the Rust crate
 * and workerd refuse.
 */
async function holds(
    scheme: Scheme,
    key: PublicKey,
    message: Bytes,
    signature: Bytes,
): Promise<boolean> {
    const curve = curveOf(key.kind());
    if (curve !== undefined && signature.length !== 2 * curveLength(curve)) {
        return false;
    }
    let imported: CryptoKey;
    try {
        imported = await crypto.subtle.importKey('spki', key.toSpki(), scheme[0], false, [
            'verify',
        ]);
    } catch {
        if (curve === undefined) {
            throw new CryptoError('refused');
        }
        return false;
    }
    if (curve === undefined && signature.length !== Math.ceil(key.bits() / 8)) {
        return false;
    }
    try {
        return await crypto.subtle.verify(scheme[1], imported, signature, message);
    } catch {
        // A signature of another length is no signature of the key's, wherever a runtime throws.
        return false;
    }
}

/** What WebCrypto imports a key of `algorithm` as, and signs and verifies with it as. */
function schemeOf(algorithm: Algorithm): Scheme {
    const hash = hashOf(algorithm);
    const curve = curveOf(keyOf(algorithm));
    if (curve !== undefined) {
        return [
            { name: 'ECDSA', namedCurve: curve },
            { name: 'ECDSA', hash },
        ];
    }
    if (algorithm.startsWith('RsaPss')) {
        // RFC 7518 asks for a salt as long as the hash, in section 3.5.
        return [
            { name: 'RSA-PSS', hash },
            { name: 'RSA-PSS', saltLength: Number(hash.slice(4)) / 8 },
        ];
    }
    return [{ name: 'RSASSA-PKCS1-v1_5', hash }, 'RSASSA-PKCS1-v1_5'];
}

/** What WebCrypto imports a private key of `kind` as, to read its public half. */
function importedAs(kind: KeyKind): RsaHashedImportParams | EcKeyImportParams | string {
    const curve = curveOf(kind);
    if (kind === 'rsa') {
        return { name: 'RSASSA-PKCS1-v1_5', hash: 'SHA-256' };
    }
    return curve === undefined ? 'Ed25519' : { name: 'ECDSA', namedCurve: curve };
}

/** The kind of `key`. */
function kindOf(key: SharedKey | PrivateKey | PublicKey): KeyKind {
    return key instanceof SharedKey ? 'shared' : key.kind();
}

/**
 * WebCrypto's HMAC key of the bytes `key` over `hash`. WebCrypto refuses a key of no bytes, which
 * the Rust crate takes: HMAC pads a key with zeros to its hash's block, so a key of one zero byte is
 * the same key, and stands for it.
 */
function hmacKey(hash: MacHash, key: Bytes): Promise<CryptoKey> {
    const raw = key.length === 0 ? new Uint8Array(1) : key;
    return crypto.subtle.importKey('raw', raw, { name: 'HMAC', hash }, false, ['sign', 'verify']);
}

function reject(error: CryptoError): never {
    throw error;
}
