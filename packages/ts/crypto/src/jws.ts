// JSON Web Signatures in their compact form (RFC 7515, section 7.1): what is signed, a token read
// within bounds, and its signature checked through the implementation of the ports a caller hands
// over, as the Rust crate's `crypto::jws` does.
//
// A token is three parts in base64url, joined by dots: a header, the payload and the signature,
// where the signature is made over the first two as they are written. The token is read within a
// bound, in exactly three parts, each in the one spelling of base64url JWS writes, and the header
// is a JSON object whose `kid`, where it has one, is text (section 4.1.4). The algorithm is the header's `alg`, taken only where the caller accepts it,
// and a header that marks a member as critical asks for an extension not understood here
// (section 4.1.11), a refusal of its own, `critical`. The key is the one the header's `kid` names in a JWK set, or with no `kid` the
// only key the set holds, and it has to fit the algorithm. A signature longer than the longest any
// algorithm makes is no signature, which is told once the key is, so that a key that cannot be
// used is said first.
//
// A token that carries its key's certificates in `x5c` (section 4.1.6) is checked by the first of
// them, once the chain is checked to roots the caller gives: a token never chooses whom it trusts.
// Each certificate is in base64 with its padding, as section 4.1.6 writes it, and there are at
// most `MOST_CHAIN`.

import {
    type Bytes,
    jsonObject,
    jsonUnique,
    longerThan,
    utf8,
} from '@nightworksio/lunarlight-bytes';
import { base64url, fromBase64, fromBase64url } from '@nightworksio/lunarlight-encoding';
import { Secret } from '@nightworksio/lunarlight-secret';

import { type Algorithm, fromJws, keyOf } from './algorithm.ts';
import { type Jwk, type JwkSet } from './jwk.ts';
import type { PrivateKey, SharedKey } from './private.ts';
import { MOST_RSA_BITS, type PublicKey } from './public.ts';
import { Certificate, ChainError, type ChainReason, type Check, MOST_CHAIN } from './x509.ts';

/**
 * The most bytes a token is read from, unless the caller says otherwise: room for a header, the
 * claims of any token an issuer hands out, and the longest signature.
 */
export const MOST_COMPACT_BYTES: number = 16 * 1024;

/** The most bytes of a signature: one by the longest RSA key, longer than any other algorithm's. */
export const MOST_SIGNATURE_BYTES: number = MOST_RSA_BITS / 8;

/**
 * Why a token is refused, by its name in every language: where the certificates it carries do not
 * vouch for its key, the chain's own refusal.
 */
export type JwsReason =
    | 'malformed'
    | 'algorithm'
    | 'critical'
    | 'unknown_key'
    | 'unfit_key'
    | 'unusable_key'
    | 'wrong_signature'
    | ChainReason;

/** What each refusal means. */
const SAYS: Readonly<Record<Exclude<JwsReason, ChainReason>, string>> = {
    malformed: 'the token is not a JWS in its compact form',
    algorithm: 'the token is signed with an algorithm that is not accepted',
    critical:
        'the token marks a member of its header as critical, an extension that is not understood',
    unknown_key: 'the token names a key that is not among the keys given',
    unfit_key: 'the key the token names is not one for the algorithm it is signed with',
    unusable_key:
        'the key the token names cannot be read or is refused; check the keys that were given',
    wrong_signature: "the token's signature is not its key's",
};

/** Why a token is refused before or while its signature is checked. It never quotes the token. */
export class JwsError extends Error {
    override readonly name = 'JwsError';
    /** Why, by the name a vector expects. */
    readonly kind: JwsReason;
    /** Where the certificates the token carries do not vouch for its key, why. */
    readonly chain: ChainError | undefined;

    constructor(kind: Exclude<JwsReason, ChainReason> | ChainError) {
        super(
            kind instanceof ChainError
                ? `the token's certificates do not vouch for its key: ${kind.message}`
                : SAYS[kind],
        );
        this.kind = kind instanceof ChainError ? kind.kind : kind;
        this.chain = kind instanceof ChainError ? kind : undefined;
    }
}

/**
 * Whether `signature` is `key`'s signature of `message` under `algorithm`, as an implementation of
 * the ports checks it, such as `verify` of `@nightworksio/lunarlight-crypto-rustcrypto`. It
 * throws a `CryptoError` where it refuses the key or the algorithm.
 */
export type Verify = (
    algorithm: Algorithm,
    key: SharedKey | PublicKey,
    message: Uint8Array<ArrayBuffer>,
    signature: Uint8Array<ArrayBuffer>,
) => Promise<boolean>;

/**
 * The signature of `message` by `key` under `algorithm`, as an implementation of the ports makes
 * it, such as `sign` of `@nightworksio/lunarlight-crypto-rustcrypto`.
 */
export type Sign = (
    algorithm: Algorithm,
    key: SharedKey | PrivateKey,
    message: Uint8Array<ArrayBuffer>,
) => Promise<Uint8Array>;

/**
 * What a token signs: its header and its payload, each in base64url, joined by a dot. The header
 * is the caller's to write, with the `alg` the token is signed under.
 */
export function signingInput(header: Bytes, payload: Bytes): string {
    return `${base64url(header)}.${base64url(payload)}`;
}

/** The token of `input` and `signature`: the input, a dot, and the signature in base64url. */
export function compact(input: string, signature: Uint8Array): string {
    return `${input}.${base64url(signature)}`;
}

/**
 * The token of `header` and `payload`, signed by `sign` with `key` under `algorithm`. It is a
 * bearer's credential, so it is answered as a secret. What `sign` throws, it throws.
 */
export async function sign(
    signer: Sign,
    algorithm: Algorithm,
    key: SharedKey | PrivateKey,
    header: Bytes,
    payload: Bytes,
): Promise<Secret> {
    const input = signingInput(header, payload);
    return Secret.of(compact(input, await signer(algorithm, key, utf8(input))));
}

/**
 * A token in the compact form, read and found in its form: its header, its payload and its
 * signature, and what the signature is made over. A token is a bearer's credential and its payload
 * is often personal, so it shows the algorithm and the key it names, and nothing else.
 */
export class Compact {
    readonly #signed: string;
    readonly #header: Readonly<Record<string, unknown>>;
    readonly #payload: Bytes;
    readonly #signature: Bytes;

    private constructor(
        signed: string,
        header: Readonly<Record<string, unknown>>,
        [payload, signature]: readonly [Bytes, Bytes],
    ) {
        this.#signed = signed;
        this.#header = header;
        this.#payload = payload;
        this.#signature = signature;
    }

    /**
     * The token `token`, of at most `most` bytes. It throws a {@link JwsError} of `malformed`
     * where it is longer, is not three parts each in base64url without padding, or has a header
     * that is not a JSON object or whose `kid` is there and not text.
     */
    static read(token: string, most: number = MOST_COMPACT_BYTES): Compact {
        // The length is asked first, so a token of millions of dots is never cut into its parts.
        if (longerThan(token, most)) {
            malformed();
        }
        const parts = token.split('.');
        if (parts.length !== 3) {
            malformed();
        }
        // A token is three parts, each of them read.
        const [head, body, written] = parts.map((part) => fromBase64url(part) ?? malformed()) as [
            Bytes,
            Bytes,
            Bytes,
        ];
        const header = jsonObject(head) ?? malformed();
        // A key is named by text alone: a `kid` of another type names no key, and is not read as
        // naming none.
        if (Object.hasOwn(header, 'kid') && typeof header['kid'] !== 'string') {
            malformed();
        }
        const signed = token.slice(0, token.lastIndexOf('.'));
        return new Compact(signed, header, [body, written]);
    }

    /** What the signature is made over: the header and the payload as they were presented, and the dot between them. */
    signingInput(): string {
        return this.#signed;
    }

    /** The header's member `name`, where it is text. */
    member(name: string): string | undefined {
        const value = Object.hasOwn(this.#header, name) ? this.#header[name] : undefined;
        return typeof value === 'string' ? value : undefined;
    }

    /** The key the header names, its `kid`, where it names one. */
    keyId(): string | undefined {
        return this.member('kid');
    }

    /** The payload's bytes, a copy: what a caller changes in it is not what is checked. */
    payload(): Bytes {
        return this.#payload.slice();
    }

    /** The signature's bytes, a copy: what a caller changes in it is not what is checked. */
    signature(): Bytes {
        return this.#signature.slice();
    }

    /**
     * The claims the token makes of itself, its payload as a JSON object, read without its
     * signature checked: for a party that hands a token on and has to know what it says of itself
     * first, such as which audience it names. Nothing it says is taken on its word here: whoever the
     * token is for checks its signature. A token with no signature at all is not taken for one.
     *
     * Nor is one with an object that names a member twice, however deep in the payload: one reader
     * keeps the first of the two and another the last, so such a token says one thing here and
     * another to whoever reads it next. It throws a {@link JwsError} of `malformed` where the
     * signature is empty, or the payload is not a JSON object or names a member twice.
     */
    unverifiedClaims(): Readonly<Record<string, unknown>> {
        const claims = this.#signature.length === 0 ? undefined : jsonUnique(this.#payload);
        return claims ?? malformed();
    }

    /**
     * The algorithm the header names, where it is one of `accepted` and the header marks no member
     * as critical. It is asked before a key is looked for, so that no token chooses how it is
     * checked, and throws a {@link JwsError} of `critical` where the header has a `crit`, whatever
     * it lists, and of `algorithm` otherwise.
     */
    algorithm(accepted: readonly Algorithm[]): Algorithm {
        if (Object.hasOwn(this.#header, 'crit')) {
            throw new JwsError('critical');
        }
        const named = this.member('alg');
        const algorithm = named === undefined ? undefined : fromJws(named);
        if (algorithm === undefined || !accepted.includes(algorithm)) {
            throw new JwsError('algorithm');
        }
        return algorithm;
    }

    /**
     * The key of `keys` the token is checked with under `algorithm`: the one its `kid` names, or
     * with no `kid` the only key the set holds. It throws a {@link JwsError} of `unknown_key` where
     * the set holds no key by that id, or with no id holds other than one key; of `unusable_key`
     * where the id names a member the set passed over; and of `unfit_key` where the key does not
     * fit `algorithm`.
     */
    key(keys: JwkSet, algorithm: Algorithm): Jwk {
        const id = this.keyId();
        let key: Jwk | undefined;
        if (id === undefined) {
            key = keys.only();
        } else {
            key = keys.find(id);
            if (key === undefined && keys.skips(id)) {
                throw new JwsError('unusable_key');
            }
        }
        if (key === undefined) {
            throw new JwsError('unknown_key');
        }
        if (!key.fits(algorithm)) {
            throw new JwsError('unfit_key');
        }
        return key;
    }

    /**
     * That the token's signature is `key`'s under `algorithm`, as `verify` checks it. It throws a
     * {@link JwsError} of `unfit_key` where the key does not fit the algorithm, of `malformed`
     * where the signature is longer than {@link MOST_SIGNATURE_BYTES}, of `unusable_key` where
     * `verify` refuses the key or the algorithm, and of `wrong_signature` where the signature does
     * not hold.
     */
    async verify(verify: Verify, algorithm: Algorithm, key: Jwk): Promise<void> {
        if (!key.fits(algorithm)) {
            throw new JwsError('unfit_key');
        }
        await this.#holds(verify, algorithm, key.verifying());
    }

    /**
     * The certificates the header's `x5c` carries, the key's own first. It throws a
     * {@link JwsError} of `unknown_key` where the header carries none, and of `malformed` where
     * `x5c` is not a list of one to {@link MOST_CHAIN} certificates, each in base64 with its
     * padding.
     */
    certificates(): Certificate[] {
        if (!Object.hasOwn(this.#header, 'x5c')) {
            throw new JwsError('unknown_key');
        }
        const listed = this.#header['x5c'];
        if (!Array.isArray(listed) || listed.length === 0 || listed.length > MOST_CHAIN) {
            return malformed();
        }
        return listed.map((written: unknown) => {
            const der = typeof written === 'string' ? fromBase64(written) : undefined;
            try {
                return Certificate.read(der ?? malformed());
            } catch {
                return malformed();
            }
        });
    }

    /**
     * That the token's signature is under `algorithm` by the key of the first certificate its
     * `x5c` carries, once `check` finds the chain vouches for that key, as `verify` checks both.
     * It answers that certificate, whose subject says whose key it is.
     *
     * It throws as {@link Compact.certificates}; a {@link JwsError} of the chain's own kind where
     * the chain does not vouch for its key; and as {@link Compact.verify}, where the key does not
     * fit the algorithm or does not hold.
     */
    async verifyChained(verify: Verify, algorithm: Algorithm, check: Check): Promise<Certificate> {
        const chain = this.certificates();
        try {
            await check.verify(verify, chain);
        } catch (error) {
            // The check refuses a chain with nothing but the rule it breaks.
            throw new JwsError(error as ChainError);
        }
        const [own] = chain as [Certificate];
        if (own.key().kind() !== keyOf(algorithm)) {
            throw new JwsError('unfit_key');
        }
        await this.#holds(verify, algorithm, own.key());
        return own;
    }

    /** That the signature is `key`'s under `algorithm`: a signature longer than any algorithm makes is no signature. */
    async #holds(verify: Verify, algorithm: Algorithm, key: SharedKey | PublicKey): Promise<void> {
        if (this.#signature.length > MOST_SIGNATURE_BYTES) {
            malformed();
        }
        let holds: boolean;
        try {
            holds = await verify(algorithm, key, utf8(this.#signed), this.signature());
        } catch {
            throw new JwsError('unusable_key');
        }
        if (!holds) {
            throw new JwsError('wrong_signature');
        }
    }

    /** What a token shows of itself: the algorithm and the key it names. */
    toString(): string {
        return `Compact { alg: ${this.member('alg') ?? '-'}, kid: ${this.keyId() ?? '-'} }`;
    }

    toJSON(): object {
        return { alg: this.member('alg') ?? null, kid: this.keyId() ?? null };
    }
}

function malformed(): never {
    throw new JwsError('malformed');
}
