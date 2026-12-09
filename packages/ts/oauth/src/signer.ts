// What signs an assertion: the port the Rust crate signs through, and a signer with a JWK.

import {
    type Algorithm,
    type KeyKind,
    Jwk,
    type PrivateKey,
    PublicKey,
    SharedKey,
    fits,
    jwsNameOf,
} from '@nightworksio/lunarlight-crypto';
import { sign, verify } from '@nightworksio/lunarlight-crypto-rustcrypto';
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

/**
 * A {@link Signer} with a private key or a shared secret written as a JWK (RFC 7517, RFC 8037),
 * signing through `@nightworksio/lunarlight-crypto-rustcrypto`, with WebCrypto, which a Worker and
 * Node both have. The JWK is read as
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
        // A key of another kind was refused above, and the adapter refuses nothing else but the key.
        const signature = await sign(
            algorithm,
            key instanceof SharedKey ? key : key.private,
            input,
        ).catch(() => undefined);
        // A key whose public half is not its own is refused, as it would sign what no one checks.
        if (
            signature === undefined ||
            !(key instanceof SharedKey || (await verify(algorithm, key.public, input, signature)))
        ) {
            throw refused;
        }
        return signature;
    }
}
