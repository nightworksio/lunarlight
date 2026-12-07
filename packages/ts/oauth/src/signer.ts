// What signs an assertion: the port the Rust crate signs through, and a signer with a JWK.

import type { Secret } from '@nightworksio/lunarlight-secret';

/** An algorithm a JWT is signed with, by its JWS name (RFC 7518, section 3.1; RFC 8037). */
export type Algorithm =
    | 'HS256'
    | 'HS384'
    | 'HS512'
    | 'RS256'
    | 'RS384'
    | 'RS512'
    | 'PS256'
    | 'PS384'
    | 'PS512'
    | 'ES256'
    | 'ES384'
    | 'EdDSA';

/** Every algorithm, in the order RFC 7518 lists them, Ed25519 last. */
export const ALGORITHMS: readonly Algorithm[] = [
    'HS256',
    'HS384',
    'HS512',
    'RS256',
    'RS384',
    'RS512',
    'PS256',
    'PS384',
    'PS512',
    'ES256',
    'ES384',
    'EdDSA',
];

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

/** What WebCrypto signs an algorithm as, and the key's `kty` and `crv` it takes. */
interface Scheme {
    readonly type: string;
    readonly curve?: string;
    readonly sign: AlgorithmIdentifier | RsaPssParams | EcdsaParams;
    readonly key:
        AlgorithmIdentifier | RsaHashedImportParams | EcKeyImportParams | HmacImportParams;
}

/** An HMAC, RSASSA-PKCS1-v1_5 or RSA-PSS over the SHA-2 of `bits`. */
function hashed(name: 'HMAC' | 'RSASSA-PKCS1-v1_5' | 'RSA-PSS', bits: 256 | 384 | 512): Scheme {
    const hash = `SHA-${bits}`;
    return {
        type: name === 'HMAC' ? 'oct' : 'RSA',
        // RFC 7518 asks for a salt as long as the hash, in section 3.5.
        sign: name === 'RSA-PSS' ? { name, saltLength: bits / 8 } : name,
        key: { name, hash },
    };
}

/** An ECDSA on the curve P-`bits`, over the SHA-2 of as many bits. */
function ecdsa(bits: 256 | 384): Scheme {
    const curve = `P-${bits}`;
    return {
        type: 'EC',
        curve,
        sign: { name: 'ECDSA', hash: `SHA-${bits}` },
        key: { name: 'ECDSA', namedCurve: curve },
    };
}

const SCHEMES: Readonly<Record<Algorithm, Scheme>> = {
    HS256: hashed('HMAC', 256),
    HS384: hashed('HMAC', 384),
    HS512: hashed('HMAC', 512),
    RS256: hashed('RSASSA-PKCS1-v1_5', 256),
    RS384: hashed('RSASSA-PKCS1-v1_5', 384),
    RS512: hashed('RSASSA-PKCS1-v1_5', 512),
    PS256: hashed('RSA-PSS', 256),
    PS384: hashed('RSA-PSS', 384),
    PS512: hashed('RSA-PSS', 512),
    ES256: ecdsa(256),
    ES384: ecdsa(384),
    EdDSA: { type: 'OKP', curve: 'Ed25519', sign: 'Ed25519', key: 'Ed25519' },
};

/** The members a key of each `kty` must have, and those an RSA key may have beside them. */
const MEMBERS: Readonly<Record<string, readonly string[]>> = {
    oct: ['k'],
    RSA: ['n', 'e', 'd'],
    EC: ['crv', 'x', 'y', 'd'],
    OKP: ['crv', 'x', 'd'],
};
const PRIMES = ['p', 'q', 'dp', 'dq', 'qi'];

/** The members of `jwk`, each a text, or a `TypeError` where it is not a JWK of a type with every member that type needs. */
function members(jwk: Secret): Readonly<Record<string, string>> {
    let read: unknown;
    try {
        read = JSON.parse(jwk.expose());
    } catch {
        read = undefined;
    }
    const found: Readonly<Record<string, unknown>> = typeof read === 'object' ? { ...read } : {};
    const needed = typeof found['kty'] === 'string' ? MEMBERS[found['kty']] : undefined;
    if (!needed?.every((name) => typeof found[name] === 'string')) {
        throw new TypeError('it is not a JWK of a key type with every member that type needs');
    }
    return Object.fromEntries(
        Object.entries(found).filter(([, value]) => typeof value === 'string'),
    ) as Record<string, string>;
}

/** The most bytes of an RSA modulus: 4096 bits, the most the Rust crate signs with. */
const MOST_RSA_BITS = 4096;
/** The fewest, as RFC 7518 asks in section 3.3. */
const FEWEST_RSA_BITS = 2048;

/**
 * A {@link Signer} with a private key or a shared secret written as a JWK (RFC 7517, RFC 8037),
 * signing with WebCrypto, which a Worker and Node both have. The JWK is a `Secret`, as every key
 * is, and is read again each time it signs, so nothing of it is held outside the secret.
 */
export class JwkSigner implements Signer {
    readonly #jwk: Secret;

    private constructor(jwk: Secret) {
        this.#jwk = jwk;
    }

    /**
     * The signer with the key `jwk`, a JWK's JSON. It throws a `TypeError` where it is not a JWK of
     * a key type with every member that type needs, each a text.
     */
    static of(jwk: Secret): JwkSigner {
        members(jwk);
        return new JwkSigner(jwk);
    }

    async sign(algorithm: Algorithm, input: Uint8Array<ArrayBuffer>): Promise<Uint8Array> {
        const key = members(this.#jwk);
        const scheme = SCHEMES[algorithm];
        if (
            key['kty'] !== scheme.type ||
            (scheme.curve !== undefined && key['crv'] !== scheme.curve)
        ) {
            throw new Unsigned('wrong_key', `the key is not a key ${algorithm} signs with`);
        }
        const refused = new Unsigned(
            'refused',
            'the key is refused here: its size, or a number in it, is not one this implementation signs with',
        );
        const kept = [...(MEMBERS[scheme.type] ?? []), ...(scheme.type === 'RSA' ? PRIMES : [])];
        const jwk = Object.fromEntries([
            ['kty', scheme.type],
            ...kept.filter((name) => name in key).map((name) => [name, key[name]]),
        ]) as JsonWebKey;
        let signature: ArrayBuffer;
        let bits: number;
        let own: boolean;
        try {
            const made = await crypto.subtle.importKey('jwk', jwk, scheme.key, false, ['sign']);
            signature = await crypto.subtle.sign(scheme.sign, made, input);
            bits =
                (made.algorithm as { readonly modulusLength?: number }).modulusLength ??
                FEWEST_RSA_BITS;
            own = scheme.curve === undefined || (await verifies(jwk, scheme, signature, input));
        } catch {
            throw refused;
        }
        if (bits < FEWEST_RSA_BITS || bits > MOST_RSA_BITS || !own) {
            throw refused;
        }
        return new Uint8Array(signature);
    }
}

/**
 * Whether the public half of `jwk`, a key of a curve, verifies `signature`: a key whose public half
 * is not its own signs what no one checks, and is refused. A host whose WebCrypto refuses such a
 * key when it is imported refuses it there.
 */
async function verifies(
    jwk: JsonWebKey,
    scheme: Scheme,
    signature: ArrayBuffer,
    input: Uint8Array<ArrayBuffer>,
): Promise<boolean> {
    const half = { ...jwk };
    delete half.d;
    const verifying = await crypto.subtle.importKey('jwk', half, scheme.key, false, ['verify']);
    return crypto.subtle.verify(scheme.sign, verifying, signature, input);
}
