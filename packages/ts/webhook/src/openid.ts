import type { Clock } from '@nightworksio/lunarlight-clock';
import type { Algorithm, JwkSet } from '@nightworksio/lunarlight-crypto';
import { Authorization } from '@nightworksio/lunarlight-http';
import type { IdToken } from '@nightworksio/lunarlight-openid';
import {
    asked,
    field,
    held,
    read,
    secondAt,
    signed,
    time,
    setOf as keysOf,
    uniqueValue,
} from '@nightworksio/lunarlight-openid/token';
import type { Secret } from '@nightworksio/lunarlight-secret';

import { type Received, one } from './delivery.ts';
import { Refused, asDelivery, delivered, outside } from './refused.ts';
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
/**
 * The name of the scheme a token is checked under, and what the id of an ID token starts with, as
 * openid writes it.
 */
export const SCHEME = 'openid';
/** The one algorithm that is accepted. A list would let the token choose. */
const ALGORITHM: Algorithm = 'RsaPkcs1Sha256';
/** How many seconds the issuer's clock and this one may differ. */
export const SKEW = 60;

/**
 * Verifies that the token a delivery carries is the expected one, signed by its issuer.
 *
 * The token says who sent the delivery and nothing of its body, so the proof is `presented`,
 * and the same token comes with many deliveries. A message is known by the id in its body.
 *
 * @throws {@link Refused}, which says why the delivery is refused.
 */
export async function verifyToken(delivery: TokenDelivery): Promise<Verified> {
    try {
        return await pushed(delivery);
    } catch (error) {
        throw asDelivery(error);
    }
}

/**
 * {@link verifyToken}, a token read and its signature checked as openid reads and checks one, which
 * refuses it in its own words: `verifyToken` says each refusal as the delivery's.
 */
async function pushed(delivery: TokenDelivery): Promise<Verified> {
    const keys = keysOf(delivery.jwks);
    const token = read(bearerOf(delivery.headers).expose(), HEADER);
    const claims = uniqueValue(token.payload()) ?? malformed();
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
 * The delivery an ID token that openid checked is, as the Rust crate makes one of it: presented,
 * its id the token's and accepted until the token expires, so that `once` takes a token once as it
 * takes a delivery. It covers no body and is checked with a key set, so it names neither a digest
 * nor a key. The Bot Framework's token is no delivery's: see `verifyBotFramework`.
 */
export function verifiedToken(token: IdToken): Verified {
    return {
        scheme: SCHEME,
        proof: 'presented',
        id: token.id,
        until: token.until,
        key: null,
        digest: null,
    };
}

/** The refusal of a delivery whose token is not in its form. */
function malformed(): never {
    throw new Refused('malformed', HEADER);
}

/**
 * The bearer token of the delivery's one `Authorization`, read as `http` reads credentials: the
 * scheme in any case, and space around the whole passed over. It is refused as `missing` or
 * `repeated` where the delivery carries no `Authorization` or more than one, and as `malformed`
 * where it carries no bearer token.
 */
export function bearerOf(headers: Received): Secret {
    const credentials = Authorization.parse(one(Array.from(headers), HEADER));
    return credentials?.bearer() ?? malformed();
}

/**
 * The keys an issuer publishes, `jwks` as it was parsed, read as openid's `setOf` reads them, and a
 * set that cannot be read refused as the delivery's key that cannot be used.
 */
export function setOf(jwks: unknown): JwkSet {
    return delivered(() => keysOf(jwks));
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
