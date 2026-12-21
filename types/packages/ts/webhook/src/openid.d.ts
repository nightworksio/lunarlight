import type { Clock } from '../../clock/src/index.ts';
import { type Algorithm, Compact, JwkSet } from '../../crypto/src/index.ts';
import type { Secret } from '../../secret/src/index.ts';
import { type Received } from './delivery.ts';
import { type Timing } from './refused.ts';
import type { Verified } from './verified.ts';
/** A delivery that carries a signed token, as a Google Pub/Sub push does. */
export interface TokenDelivery {
    readonly headers: Received;
    /** What tells the time its token's times are judged against, read once its signature holds. */
    readonly clock: Clock;
    /**
     * The issuer's public keys, as it publishes them, parsed.
     *
     * They are yours to fetch and keep. They change every few weeks, so `unknown_key` is the
     * sign to fetch them again, and not more than once in a while: anyone can name a key that
     * does not exist.
     */
    readonly jwks: unknown;
    /** What the subscription was told to name as the audience. */
    readonly audience: string;
    /**
     * The account the token has to be issued to. Anyone can have a token issued for any
     * audience, so without it the sender is anyone.
     */
    readonly email: string;
    /** The names the issuer calls itself by. Google's, unless another is given. */
    readonly issuers?: readonly string[] | undefined;
}
/** The name of the scheme a token is checked under, and what the id of an ID token starts with. */
export declare const SCHEME = "openid";
/** The most bytes a token is read from. */
export declare const MOST: number;
/** How many seconds the issuer's clock and this one may differ. */
export declare const SKEW = 60;
/**
 * The fewest bits of an RSA key a token is checked with: a modulus of 256 bytes without its leading
 * zeros, which is what every implementation measures.
 */
export declare const FEWEST_RSA_BITS: number;
/**
 * Verifies that the token a delivery carries is the expected one, signed by its issuer.
 *
 * The token says who sent the delivery and nothing of its body, so the proof is `presented`,
 * and the same token comes with many deliveries. A message is known by the id in its body.
 *
 * @throws {@link Refused}, which says why the delivery is refused.
 */
export declare function verifyToken(delivery: TokenDelivery): Promise<Verified>;
/**
 * The bearer token of the delivery's one `Authorization`, read as `http` reads credentials: the
 * scheme in any case, and space around the whole passed over. It is refused as `missing` or
 * `repeated` where the delivery carries no `Authorization` or more than one, and as `malformed`
 * where it carries no bearer token.
 */
export declare function bearerOf(headers: Received): Secret;
/**
 * The keys an issuer publishes, `jwks` as it was parsed, read as `crypto` reads a JWK set: a member
 * that cannot be read is passed over, and a set that cannot be read is a key that cannot be used.
 */
export declare function setOf(jwks: unknown): JwkSet;
/** The token `written`, read within its bound, with a refusal of its form naming `what`. */
export declare function read(written: string, what: string): Compact;
/** What `ask` answers, with what `crypto` refuses a token for as the refusal of a delivery. */
export declare function asked<T>(ask: () => T, what: string): T;
/**
 * Refuses a token none of `keys` signed under `algorithm`: the key it names, which fits the
 * algorithm, and is one worth checking with, an RSA key from {@link FEWEST_RSA_BITS} up, and from
 * `fewest` up where the caller asks for more. Leading zero bytes add no bits, so a short key padded
 * with zeros is still short. A key below the floor every implementation keeps cannot be used at
 * all; one between it and the caller's is one the caller does not take for this, and is unfit.
 * Whether an Ed25519 key's bytes are a point worth checking with is the signature check's to say,
 * which refuses one that fits more than one message. A signature that is no signature names the
 * token's place, `what`.
 */
export declare function signed(token: Compact, keys: JwkSet, algorithm: Algorithm, what: string, fewest?: number): Promise<void>;
/**
 * The time `claims` says by `name`: refused as `missing` where it says none, and as `not_whole`
 * where what it says is no time.
 */
export declare function time(claims: unknown, name: string, missing: Timing): number;
/**
 * The whole number of seconds from 1970 `value` says, judged by its value, as `1.0` and `-0` are
 * whole, and only as far as every language reads a number exactly: none before 1970, which is no
 * time a token is issued at.
 */
export declare function instant(value: unknown): number | undefined;
