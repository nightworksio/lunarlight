import { jsonTree } from '@nightworksio/lunarlight-bytes';
import {
    type Algorithm,
    Compact,
    JwkSet,
    JwsError,
    type PublicKey,
    type SharedKey,
} from '@nightworksio/lunarlight-crypto';
import { verify } from '@nightworksio/lunarlight-crypto-rustcrypto';

import { cut } from './bytes.ts';
import { secondsOf } from './clock.ts';
import { type Received, field, held, one } from './delivery.ts';
import { Refused } from './refused.ts';
import type { Verified } from './verified.ts';

/** A delivery that carries a signed token, as a Google Pub/Sub push does. */
export interface TokenDelivery {
    readonly headers: Received;
    /** When it was received. */
    readonly now: Date;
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

const GOOGLE = ['https://accounts.google.com', 'accounts.google.com'];
const HEADER = 'authorization';
/** The one algorithm that is accepted. A list would let the token choose. */
const ALGORITHM: Algorithm = 'RsaPkcs1Sha256';
/** The most bytes a token is read from. */
const MOST = 16 * 1024;
/** How many seconds the issuer's clock and this one may differ. */
const SKEW = 60;
/**
 * The fewest bits of an RSA key a token is checked with: a modulus of 256 bytes without its leading
 * zeros, which is what every implementation measures.
 */
const FEWEST_RSA_BITS = 8 * 255 + 1;

/**
 * Verifies that the token a delivery carries is the expected one, signed by its issuer.
 *
 * The token says who sent the delivery and nothing of its body, so the proof is `presented`,
 * and the same token comes with many deliveries. A message is known by the id in its body.
 *
 * @throws {@link Refused}, which says why the delivery is refused.
 */
export async function verifyToken(delivery: TokenDelivery): Promise<Verified> {
    const keys = setOf(delivery.jwks);
    const authorization = one(Array.from(delivery.headers), HEADER);
    const [scheme, written] = cut(authorization, ' ') ?? refused(new JwsError('malformed'), HEADER);
    if (scheme.toLowerCase() !== 'bearer') {
        refused(new JwsError('malformed'), HEADER);
    }
    const token = read(written, HEADER);
    const claims = jsonTree(token.payload())?.[0] ?? refused(new JwsError('malformed'), HEADER);
    // Before the key is looked for, so no token can choose how it is checked.
    const algorithm = asked(() => token.algorithm([ALGORITHM]), HEADER);
    if (token.keyId() === undefined) {
        throw new Refused('unknown_key');
    }
    await signed(token, keys, algorithm, HEADER);
    believe(claims, delivery);
    return { proof: 'presented', id: null, until: null };
}

/**
 * The keys an issuer publishes, `jwks` as it was parsed, read as `crypto` reads a JWK set: a member
 * that cannot be read is passed over, and a set that cannot be read is a key that cannot be used.
 */
export function setOf(jwks: unknown): JwkSet {
    try {
        return JwkSet.read(JSON.stringify(jwks ?? null));
    } catch {
        throw new Refused('unusable_key');
    }
}

/** The token `written`, read within its bound, with a refusal of its form naming `what`. */
export function read(written: string, what: string): Compact {
    return asked(() => Compact.read(written, MOST), what);
}

/** What `ask` answers, with what `crypto` refuses a token for as the refusal of a delivery. */
export function asked<T>(ask: () => T, what: string): T {
    try {
        return ask();
    } catch (error) {
        return refused(error as JwsError, what);
    }
}

/**
 * Throws the refusal of a token `crypto` refused, its form named `what`. A key that does not fit
 * the algorithm is a token signed with an algorithm its key is not for.
 */
function refused(error: JwsError, what: string): never {
    switch (error.kind) {
        case 'malformed':
            throw new Refused('malformed', what);
        case 'unknown_key':
        case 'unusable_key':
        case 'wrong_signature':
            throw new Refused(error.kind);
        default:
            throw new Refused('algorithm');
    }
}

/**
 * Refuses a token none of `keys` signed under `algorithm`: the key it names, which fits the
 * algorithm, and is one worth checking with, an RSA key from {@link FEWEST_RSA_BITS} up. Leading
 * zero bytes add no bits, so a short key padded with zeros is still short. Whether an Ed25519 key's
 * bytes are a point worth checking with is the signature check's to say, which refuses one that
 * fits more than one message. A signature that is no signature names the token's place, `what`.
 */
export async function signed(
    token: Compact,
    keys: JwkSet,
    algorithm: Algorithm,
    what: string,
): Promise<void> {
    const key = asked(() => token.key(keys, algorithm), what);
    if (key.public()?.takesFrom(FEWEST_RSA_BITS) !== true) {
        throw new Refused('unusable_key');
    }
    const checking = (
        named: Algorithm,
        given: SharedKey | PublicKey,
        message: Uint8Array<ArrayBuffer>,
        signature: Uint8Array<ArrayBuffer>,
    ) => verify(named, given, message, signature, FEWEST_RSA_BITS);
    try {
        await token.verify(checking, algorithm, key);
    } catch (error) {
        refused(error as JwsError, what);
    }
}

/** Refuses a token that does not say what was expected. */
function believe(claims: unknown, delivery: TokenDelivery): void {
    const issuer = field(claims, 'iss');
    if (issuer === undefined || !(delivery.issuers ?? GOOGLE).includes(issuer)) {
        throw new Refused('wrong_issuer');
    }
    // A setting that is missing is equal to a claim that is, so each is asked for itself.
    const is = (name: string, wanted: string) => (field(claims, name) ?? Number.NaN) === wanted;
    if (!is('aud', delivery.audience)) {
        throw new Refused('wrong_audience');
    }
    if (!is('email', delivery.email) || held(claims, 'email_verified') !== true) {
        throw new Refused('wrong_account');
    }
    const now = secondsOf(delivery.now);
    const said = (name: string) => {
        const value = held(claims, name);
        // Judged by its value, as `1.0` and `-0` are whole, and only as far as every language
        // reads a number exactly.
        return Number.isSafeInteger(value) ? Number(value) : Number.NaN;
    };
    // Asked this way around, what is no number is outside of every tolerance.
    if (!(now < said('exp') + SKEW && said('iat') <= now + SKEW)) {
        throw new Refused('outside_tolerance');
    }
}
