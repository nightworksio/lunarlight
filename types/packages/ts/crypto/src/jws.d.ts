import { type Bytes } from '../../bytes/src/index.ts';
import { Secret } from '../../secret/src/index.ts';
import { type Algorithm } from './algorithm.ts';
import { type Jwk, type JwkSet } from './jwk.ts';
import type { PrivateKey, SharedKey } from './private.ts';
import { type PublicKey } from './public.ts';
import { Certificate, ChainError, type ChainReason, type Check } from './x509.ts';
/**
 * The most bytes a token is read from, unless the caller says otherwise: room for a header, the
 * claims of any token an issuer hands out, and the longest signature.
 */
export declare const MOST_COMPACT_BYTES: number;
/** The most bytes of a signature: one by the longest RSA key, longer than any other algorithm's. */
export declare const MOST_SIGNATURE_BYTES: number;
/**
 * Why a token is refused, by its name in every language: where the certificates it carries do not
 * vouch for its key, the chain's own refusal.
 */
export type JwsReason = 'malformed' | 'algorithm' | 'critical' | 'unknown_key' | 'unfit_key' | 'unusable_key' | 'wrong_signature' | ChainReason;
/** Why a token is refused before or while its signature is checked. It never quotes the token. */
export declare class JwsError extends Error {
    readonly name = "JwsError";
    /** Why, by the name a vector expects. */
    readonly kind: JwsReason;
    /** Where the certificates the token carries do not vouch for its key, why. */
    readonly chain: ChainError | undefined;
    constructor(kind: Exclude<JwsReason, ChainReason> | ChainError);
}
/**
 * Whether `signature` is `key`'s signature of `message` under `algorithm`, as an implementation of
 * the ports checks it, such as `verify` of `@nightworksio/lunarlight-crypto-rustcrypto`. It
 * throws a `CryptoError` where it refuses the key or the algorithm.
 */
export type Verify = (algorithm: Algorithm, key: SharedKey | PublicKey, message: Uint8Array<ArrayBuffer>, signature: Uint8Array<ArrayBuffer>) => Promise<boolean>;
/**
 * The signature of `message` by `key` under `algorithm`, as an implementation of the ports makes
 * it, such as `sign` of `@nightworksio/lunarlight-crypto-rustcrypto`.
 */
export type Sign = (algorithm: Algorithm, key: SharedKey | PrivateKey, message: Uint8Array<ArrayBuffer>) => Promise<Uint8Array>;
/**
 * What a token signs: its header and its payload, each in base64url, joined by a dot. The header
 * is the caller's to write, with the `alg` the token is signed under.
 */
export declare function signingInput(header: Bytes, payload: Bytes): string;
/** The token of `input` and `signature`: the input, a dot, and the signature in base64url. */
export declare function compact(input: string, signature: Uint8Array): string;
/**
 * The token of `header` and `payload`, signed by `sign` with `key` under `algorithm`. It is a
 * bearer's credential, so it is answered as a secret. What `sign` throws, it throws.
 */
export declare function sign(signer: Sign, algorithm: Algorithm, key: SharedKey | PrivateKey, header: Bytes, payload: Bytes): Promise<Secret>;
/**
 * A token in the compact form, read and found in its form: its header, its payload and its
 * signature, and what the signature is made over. A token is a bearer's credential and its payload
 * is often personal, so it shows the algorithm and the key it names, and nothing else.
 */
export declare class Compact {
    #private;
    private constructor();
    /**
     * The token `token`, of at most `most` bytes. It throws a {@link JwsError} of `malformed`
     * where it is longer, is not three parts each in base64url without padding, or has a header
     * that is not a JSON object or whose `kid` is there and not text.
     */
    static read(token: string, most?: number): Compact;
    /** What the signature is made over: the header and the payload as they were presented, and the dot between them. */
    signingInput(): string;
    /** The header's member `name`, where it is text. */
    member(name: string): string | undefined;
    /** The key the header names, its `kid`, where it names one. */
    keyId(): string | undefined;
    /** The payload's bytes, a copy: what a caller changes in it is not what is checked. */
    payload(): Bytes;
    /** The signature's bytes, a copy: what a caller changes in it is not what is checked. */
    signature(): Bytes;
    /**
     * The claims the token makes of itself, its payload as a JSON object, read without its
     * signature checked: for a party that hands a token on and has to know what it says of itself
     * first, such as which audience it names. Nothing it says is taken on its word here: whoever the
     * token is for checks its signature. A token with no signature at all is not taken for one. It
     * throws a {@link JwsError} of `malformed` where the signature is empty or the payload is not
     * a JSON object.
     */
    unverifiedClaims(): Readonly<Record<string, unknown>>;
    /**
     * The algorithm the header names, where it is one of `accepted` and the header marks no member
     * as critical. It is asked before a key is looked for, so that no token chooses how it is
     * checked, and throws a {@link JwsError} of `critical` where the header has a `crit`, whatever
     * it lists, and of `algorithm` otherwise.
     */
    algorithm(accepted: readonly Algorithm[]): Algorithm;
    /**
     * The key of `keys` the token is checked with under `algorithm`: the one its `kid` names, or
     * with no `kid` the only key the set holds. It throws a {@link JwsError} of `unknown_key` where
     * the set holds no key by that id, or with no id holds other than one key; of `unusable_key`
     * where the id names a member the set passed over; and of `unfit_key` where the key does not
     * fit `algorithm`.
     */
    key(keys: JwkSet, algorithm: Algorithm): Jwk;
    /**
     * That the token's signature is `key`'s under `algorithm`, as `verify` checks it. It throws a
     * {@link JwsError} of `unfit_key` where the key does not fit the algorithm, of `malformed`
     * where the signature is longer than {@link MOST_SIGNATURE_BYTES}, of `unusable_key` where
     * `verify` refuses the key or the algorithm, and of `wrong_signature` where the signature does
     * not hold.
     */
    verify(verify: Verify, algorithm: Algorithm, key: Jwk): Promise<void>;
    /**
     * The certificates the header's `x5c` carries, the key's own first. It throws a
     * {@link JwsError} of `unknown_key` where the header carries none, and of `malformed` where
     * `x5c` is not a list of one to {@link MOST_CHAIN} certificates, each in base64 with its
     * padding.
     */
    certificates(): Certificate[];
    /**
     * That the token's signature is under `algorithm` by the key of the first certificate its
     * `x5c` carries, once `check` finds the chain vouches for that key, as `verify` checks both.
     * It answers that certificate, whose subject says whose key it is.
     *
     * It throws as {@link Compact.certificates}; a {@link JwsError} of the chain's own kind where
     * the chain does not vouch for its key; and as {@link Compact.verify}, where the key does not
     * fit the algorithm or does not hold.
     */
    verifyChained(verify: Verify, algorithm: Algorithm, check: Check): Promise<Certificate>;
    /** What a token shows of itself: the algorithm and the key it names. */
    toString(): string;
    toJSON(): object;
}
