// The keys a delivery is signed and checked with: read as `@nightworksio/lunarlight-crypto` reads
// a key, as the Rust crate reads one with `lunarlight-crypto`, and signed and checked through
// `@nightworksio/lunarlight-crypto-rustcrypto`, as the Rust crate signs and checks through the
// implementation of the ports it is handed.
//
// What is checked of a key before a signature is made or checked is what that implementation
// checks: an RSA key the crypto package's key says is taken, and an Ed25519 key or signature that
// a strict check takes.

import { type Bytes, utf8 } from '@nightworksio/lunarlight-shared';
import {
    type Algorithm,
    type KeyKind as Kind,
    Jwk,
    PrivateKey,
    PublicKey as Key,
    curveOf,
    signatureFromDer,
    signatureToDer,
} from '@nightworksio/lunarlight-crypto';
import { publicOf, sign as signed, verify } from '@nightworksio/lunarlight-crypto-rustcrypto';
import type { Secret } from '@nightworksio/lunarlight-secret';

import { ActivityPubError, refused } from './error.ts';
import * as messages from './messages.ts';

/** The kind of a key a delivery is signed and checked with, as `lunarlight-crypto` names it. */
export type KeyKind = Exclude<Kind, 'shared'>;

/** The refusal of a key the implementation would not sign or check with. */
function unsupported(): ActivityPubError {
    return ActivityPubError.signature('crypto', messages.signatureCrypto());
}

/** A public key an actor publishes: what checks a delivery's signature. */
export class PublicKey {
    readonly #key: Key;

    private constructor(key: Key) {
        this.#key = key;
    }

    /** The key the PEM `PUBLIC KEY` or `RSA PUBLIC KEY` block `pem` holds. */
    static fromPem(pem: string): PublicKey {
        try {
            return new PublicKey(Key.fromPem(pem));
        } catch {
            // The crypto package refuses a key it cannot read with a `KeyError`, and nothing else.
            throw refused('bad_key');
        }
    }

    /** The kind of the key, as `lunarlight-crypto` names it. */
    kind(): KeyKind {
        return this.#key.kind() as KeyKind;
    }

    /** How many bits the key has: an RSA key's modulus, or the size of its curve. */
    bits(): number {
        return this.#key.bits();
    }

    /**
     * Whether `signature`, an ECDSA one `written` as DER or at the curve's length, is this key's
     * of `message`, as a delivery is signed with a key of its kind. An RSA key that is not taken
     * is refused as a signature's `crypto`, as the Rust crate's implementation refuses it.
     */
    async verifies(message: Bytes, signature: Bytes, written: Written = 'der'): Promise<boolean> {
        const kind = this.kind();
        const algorithm = algorithmOf(kind);
        const curve = curveOf(kind);
        // The draft's header carries an ECDSA signature as DER, which the ports take at the
        // curve's length, as RFC 9421's field carries it.
        const fixed =
            curve === undefined || written === 'fixed'
                ? signature
                : signatureFromDer(curve, signature);
        if (fixed === undefined) {
            return false;
        }
        try {
            return await verify(algorithm, this.#key, message, fixed);
        } catch {
            throw unsupported();
        }
    }
}

/**
 * The algorithm a delivery is signed with by a key of each kind; none by an ML-DSA key, which the
 * crypto package reads and no delivery is signed with.
 */
const ALGORITHMS: Readonly<Partial<Record<KeyKind, Algorithm>>> = {
    rsa: 'RsaPkcs1Sha256',
    ed25519: 'Ed25519',
    ec_p256: 'EcdsaP256Sha256',
    ec_p384: 'EcdsaP384Sha384',
};

/**
 * The algorithm a key of `kind` signs a delivery with. A kind none is signed with is refused as a
 * signature's `algorithm`, before anything is signed or checked.
 */
export function algorithmOf(kind: KeyKind): Algorithm {
    const algorithm = ALGORITHMS[kind];
    if (algorithm === undefined) {
        throw ActivityPubError.signature('algorithm', messages.signatureKind());
    }
    return algorithm;
}

/**
 * How an ECDSA signature is written: as DER, as the draft's `Signature` header carries it, or at
 * the length of its curve, as RFC 9421's `Signature` field does.
 */
export type Written = 'der' | 'fixed';

/** A private key a delivery is signed with: its kind, and the key, which prints its kind and never itself. */
export interface Signing {
    readonly kind: KeyKind;
    readonly key: PrivateKey;
}

/**
 * The key the PEM `pem` holds: a PKCS #8 `PRIVATE KEY`, an RSA key's PKCS #1 `RSA PRIVATE KEY`, or
 * an EC key's `EC PRIVATE KEY` (RFC 5915). One that is none is refused as `bad_key`, and an RSA
 * key that is not taken as a signature's `crypto`.
 */
export async function signing(pem: Secret): Promise<Signing> {
    return made(() => PrivateKey.fromPem(pem));
}

/**
 * The private key the JWK `jwk` holds (RFC 7517): an RSA key, an Ed25519 key (RFC 8037), or an EC
 * key on P-256 or P-384. One that is none is refused as `bad_key`, and an RSA key that is not
 * taken as a signature's `crypto`.
 */
export async function signingJwk(jwk: Secret): Promise<Signing> {
    return made(() => Jwk.readSecret(jwk).private());
}

/**
 * The signing key `read` reads, where the implementation of the ports works out its public half. A
 * key that is not read is refused as `bad_key`. One whose public half is not worked out is refused
 * as `crypto` where it is an RSA key, which the implementation refuses for its size or its numbers
 * as the Rust crate's does, and as `bad_key` otherwise: a curve's key it does not take is not one.
 */
async function made(read: () => PrivateKey | undefined): Promise<Signing> {
    let key: PrivateKey;
    try {
        key = read() ?? unread();
    } catch {
        throw refused('bad_key');
    }
    const kind = key.kind() as KeyKind;
    try {
        await publicOf(key);
    } catch {
        throw kind === 'rsa' ? unsupported() : refused('bad_key');
    }
    return { kind, key };
}

function unread(): never {
    throw refused('bad_key');
}

/** `key`'s signature of `message`, an ECDSA one `written` as DER or at the curve's length. */
export async function sign(
    key: Signing,
    message: string,
    written: Written = 'der',
): Promise<Bytes> {
    const algorithm = algorithmOf(key.kind);
    let signature: Bytes;
    try {
        signature = await signed(algorithm, key.key, utf8(message));
    } catch {
        throw unsupported();
    }
    const curve = curveOf(key.kind);
    if (curve === undefined || written === 'fixed') {
        return signature;
    }
    // The ports make an ECDSA signature at the length of its curve, which the draft writes as DER; one
    // of another length is the implementation's fault, and refused as it would be had it thrown.
    const der = signatureToDer(curve, signature);
    if (der === undefined) {
        throw unsupported();
    }
    return der;
}
