// What signs an assertion: the port the Rust crate signs through, and a signer with a JWK.

import {
    type Algorithm,
    type KeyKind,
    Jwk,
    type PrivateKey,
    PublicKey,
    SharedKey,
    curveOf,
    fits,
    hashOf,
    jwsNameOf,
    keyOf,
} from '@nightworksio/lunarlight-crypto';
import { ed25519Signed, ed25519Verifies } from '@nightworksio/lunarlight-crypto-rustcrypto';
import type { Secret } from '@nightworksio/lunarlight-secret';

/**
 * What signs an {@link Assertion}, with the key held by the signer, so that a key kept in a key
 * store never has to reach this process. {@link JwkSigner} signs with a JWK this process holds.
 */
export interface Signer {
    /**
     * The signature of `input` under `algorithm`, as JWS writes it: for ECDSA its two numbers side
     * by side, each as long as the curve's order. It throws an {@link Unsigned} where it does not
     * sign; anything else it throws is answered the same.
     */
    sign(algorithm: Algorithm, input: Uint8Array<ArrayBuffer>): Promise<Uint8Array>;
}

/**
 * The kinds of {@link Unsigned}, as the Rust crate `lunarlight-crypto` names them: `wrong_key`,
 * the key is not of the kind the algorithm takes; `refused`, the key is of the right kind and is
 * refused, for a size or a number in it that no key of its type has, or a public half that is not
 * its own; and `unsupported`, the signer makes no signature of the algorithm.
 */
export type UnsignedKind = 'wrong_key' | 'refused' | 'unsupported';

/** Why a {@link Signer} did not sign. */
export class Unsigned extends Error {
    override readonly name = 'Unsigned';
    readonly kind: UnsignedKind;

    constructor(kind: UnsignedKind, message: string) {
        super(message);
        this.kind = kind;
    }
}

/** A private key, and the public key its JWK holds beside it, which must be its own half. */
interface Pair {
    readonly private: PrivateKey;
    readonly public: PublicKey;
}

/** The most bits of an RSA modulus: 4096, the most the Rust crate signs with. */
const MOST_RSA_BITS = 4096;
/** The fewest, as RFC 7518 asks in section 3.3. */
const FEWEST_RSA_BITS = 2048;

/**
 * A {@link Signer} with a private key or a shared secret written as a JWK (RFC 7517, RFC 8037),
 * signing with WebCrypto, which a Worker and Node both have. The JWK is read as
 * `lunarlight-crypto` reads it, once, when the signer is made, and its key is held as a secret,
 * which never prints.
 */
export class JwkSigner implements Signer {
    readonly #kind: KeyKind;
    readonly #key: SharedKey | Pair;

    private constructor(kind: KeyKind, key: SharedKey | Pair) {
        this.#kind = kind;
        this.#key = key;
    }

    /**
     * The signer with the key `jwk`, a JWK's JSON. It throws a `KeyError`, which is a `TypeError`,
     * where the JWK cannot be read, named after the secret, and a `TypeError` where it is a public
     * key, which signs nothing.
     */
    static of(jwk: Secret): JwkSigner {
        const read = Jwk.readSecret(jwk);
        // A JWK with private members holds the public key beside it, as the key it verifies with.
        const [half, verifying] = [read.private(), read.verifying()];
        if (half !== undefined && verifying instanceof PublicKey) {
            return new JwkSigner(read.kind(), { private: half, public: verifying });
        }
        const shared = read.shared();
        if (shared === undefined) {
            throw new TypeError('the JWK is a public key, which signs nothing');
        }
        return new JwkSigner(read.kind(), shared);
    }

    async sign(algorithm: Algorithm, input: Uint8Array<ArrayBuffer>): Promise<Uint8Array> {
        // The kind of the key alone decides, as the Rust signer's: its `alg` and `use` are what a
        // verifier asks of a key it found, and this key is the caller's own.
        if (!fits(algorithm, this.#kind)) {
            throw new Unsigned(
                'wrong_key',
                `the key is not a key ${jwsNameOf(algorithm)} signs with`,
            );
        }
        const refused = new Unsigned(
            'refused',
            'the key is refused here: its size, or a number in it, is not one this implementation signs with',
        );
        const key = this.#key;
        let signed: Uint8Array | undefined;
        try {
            signed =
                key instanceof SharedKey
                    ? await hmac(algorithm, key, input)
                    : await this.#private(algorithm, key, input);
        } catch {
            throw refused;
        }
        if (signed === undefined) {
            throw refused;
        }
        return signed;
    }

    /** The signature by a private key, or nothing where the key is refused. */
    async #private(
        algorithm: Algorithm,
        { private: key, public: public_ }: Pair,
        input: Uint8Array<ArrayBuffer>,
    ): Promise<Uint8Array | undefined> {
        if (algorithm === 'Ed25519') {
            const signature = await ed25519Signed(key, input);
            // A key whose public half is not its own is refused, as it would sign what no one
            // checks.
            return signature !== undefined && (await ed25519Verifies(public_, input, signature))
                ? signature
                : undefined;
        }
        const hash = hashOf(algorithm);
        const curve = curveOf(keyOf(algorithm));
        if (curve === undefined) {
            const bits = public_.bits();
            if (bits < FEWEST_RSA_BITS || bits > MOST_RSA_BITS) {
                return undefined;
            }
        }
        const scheme: [
            RsaHashedImportParams | EcKeyImportParams,
            RsaPssParams | EcdsaParams | string,
        ] =
            curve !== undefined
                ? [
                      { name: 'ECDSA', namedCurve: curve },
                      { name: 'ECDSA', hash },
                  ]
                : algorithm.startsWith('RsaPss')
                  ? // RFC 7518 asks for a salt as long as the hash, in section 3.5.
                    [
                        { name: 'RSA-PSS', hash },
                        { name: 'RSA-PSS', saltLength: Number(hash.slice(4)) / 8 },
                    ]
                  : [{ name: 'RSASSA-PKCS1-v1_5', hash }, 'RSASSA-PKCS1-v1_5'];
        const pkcs8 = key.exposePkcs8();
        let made: CryptoKey;
        try {
            made = await crypto.subtle.importKey('pkcs8', pkcs8, scheme[0], false, ['sign']);
        } finally {
            pkcs8.fill(0);
        }
        const signature = await crypto.subtle.sign(scheme[1], made, input);
        if (curve !== undefined) {
            // A key whose public half is not its own is refused, as it would sign what no one
            // checks. A host whose WebCrypto refuses such a key when it is imported refuses it
            // there.
            const verifying = await crypto.subtle.importKey(
                'spki',
                public_.toSpki(),
                scheme[0],
                false,
                ['verify'],
            );
            if (!(await crypto.subtle.verify(scheme[1], verifying, signature, input))) {
                return undefined;
            }
        }
        return new Uint8Array(signature);
    }
}

/** The HMAC of `input` under the shared key `key`, over the hash of `algorithm`. */
async function hmac(
    algorithm: Algorithm,
    key: SharedKey,
    input: Uint8Array<ArrayBuffer>,
): Promise<Uint8Array> {
    const secret = key.exposeBytes();
    let made: CryptoKey;
    try {
        made = await crypto.subtle.importKey(
            'raw',
            secret,
            { name: 'HMAC', hash: hashOf(algorithm) },
            false,
            ['sign'],
        );
    } finally {
        secret.fill(0);
    }
    return new Uint8Array(await crypto.subtle.sign('HMAC', made, input));
}
