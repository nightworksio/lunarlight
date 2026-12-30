import type { Clock } from '@nightworksio/lunarlight-clock';
import {
    type Algorithm,
    Compact,
    JwkSet,
    JwsError,
    type PublicKey,
    type SharedKey,
} from '@nightworksio/lunarlight-crypto';
import { verify } from '@nightworksio/lunarlight-crypto-rustcrypto';
import { Authorization } from '@nightworksio/lunarlight-http';
import type { Secret } from '@nightworksio/lunarlight-secret';

import { secondAt } from './clock.ts';
import { type Received, field, held, one } from './delivery.ts';
import { Refused, type Timing, outside } from './refused.ts';
import { uniqueValue } from './unique.ts';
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

const GOOGLE = ['https://accounts.google.com', 'accounts.google.com'];
/** The header the token is in, as a bearer token of any case, read as `http` reads credentials. */
const HEADER = 'authorization';
/** The name of the scheme a token is checked under, and what the id of an ID token starts with. */
export const SCHEME = 'openid';
/** The one algorithm that is accepted. A list would let the token choose. */
const ALGORITHM: Algorithm = 'RsaPkcs1Sha256';
/** The most bytes a token is read from. */
export const MOST: number = 16 * 1024;
/** How many seconds the issuer's clock and this one may differ. */
export const SKEW = 60;
/**
 * The fewest bits of an RSA key a token is checked with: a modulus of 256 bytes without its leading
 * zeros, which is what every implementation measures.
 */
export const FEWEST_RSA_BITS: number = 8 * 255 + 1;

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
    const token = read(bearerOf(delivery.headers).expose(), HEADER);
    const claims = uniqueValue(token.payload()) ?? refused(new JwsError('malformed'), HEADER);
    // Before the key is looked for, so no token can choose how it is checked.
    const algorithm = asked(() => token.algorithm([ALGORITHM]), HEADER);
    if (token.keyId() === undefined) {
        throw new Refused('unknown_key');
    }
    await signed(token, keys, algorithm, HEADER);
    believe(claims, delivery);
    return { scheme: SCHEME, proof: 'presented', id: null, until: null, key: null, digest: null };
}

/**
 * The bearer token of the delivery's one `Authorization`, read as `http` reads credentials: the
 * scheme in any case, and space around the whole passed over. It is refused as `missing` or
 * `repeated` where the delivery carries no `Authorization` or more than one, and as `malformed`
 * where it carries no bearer token.
 */
export function bearerOf(headers: Received): Secret {
    const credentials = Authorization.parse(one(Array.from(headers), HEADER));
    return credentials?.bearer() ?? refused(new JwsError('malformed'), HEADER);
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
 * Throws the refusal of a token `crypto` refused, its form named `what`: each of its refusals is one
 * of its own here. Certificates that do not vouch for a key make a key that cannot be used, and a
 * refusal `crypto` adds later is a token not in its form until it is named here.
 */
function refused(error: JwsError, what: string): never {
    switch (error.kind) {
        case 'algorithm':
        case 'critical':
        case 'unknown_key':
        case 'unfit_key':
        case 'unusable_key':
        case 'wrong_signature':
            throw new Refused(error.kind);
        default:
            if (error.chain !== undefined) {
                throw new Refused('unusable_key');
            }
            throw new Refused('malformed', what);
    }
}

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
export async function signed(
    token: Compact,
    keys: JwkSet,
    algorithm: Algorithm,
    what: string,
    fewest: number = FEWEST_RSA_BITS,
): Promise<void> {
    const key = asked(() => token.key(keys, algorithm), what);
    if (key.public()?.takesFrom(FEWEST_RSA_BITS) !== true) {
        throw new Refused('unusable_key');
    }
    if (key.public()?.takesFrom(fewest) !== true) {
        throw new Refused('unfit_key');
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
    const expires = time(claims, 'exp', 'no_expiry');
    const issued = time(claims, 'iat', 'no_issue');
    const now = secondAt(delivery.clock.now());
    if (now >= expires + SKEW) {
        throw outside('expired');
    }
    if (issued > now + SKEW) {
        throw outside('issued_ahead');
    }
}

/**
 * The time `claims` says by `name`: refused as `missing` where it says none, and as `not_whole`
 * where what it says is no time.
 */
export function time(claims: unknown, name: string, missing: Timing): number {
    if (typeof claims !== 'object' || claims === null || !Object.hasOwn(claims, name)) {
        throw outside(missing);
    }
    const at = instant(held(claims, name));
    if (at === undefined) {
        throw outside('not_whole');
    }
    return at;
}

/**
 * The whole number of seconds from 1970 `value` says, judged by its value, as `1.0` and `-0` are
 * whole, and only as far as every language reads a number exactly: none before 1970, which is no
 * time a token is issued at.
 */
export function instant(value: unknown): number | undefined {
    return Number.isSafeInteger(value) && Number(value) >= 0 ? Number(value) : undefined;
}
