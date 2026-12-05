import { cut, hex, json, unbase64url, utf8 } from './bytes.ts';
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
const ALGORITHM = 'RS256';
const RSA = { name: 'RSASSA-PKCS1-v1_5', hash: 'SHA-256' };
/** The most characters a token is read from. */
const MOST = 16 * 1024;
/** The fewest and the most bytes a modulus may have: 2048 and 8192 bits. */
const SHORTEST = 256;
const LONGEST = 1024;
/** The largest exponent that is accepted, as every runtime takes it: 2^33 - 1. */
const LARGEST = 8_589_934_591;
/** How many seconds the issuer's clock and this one may differ. */
const SKEW = 60;

/**
 * Verifies that the token a delivery carries is the expected one, signed by its issuer.
 *
 * The token says who sent the delivery and nothing of its body, so the proof is `presented`,
 * and the same token comes with many deliveries. A message is known by the id in its body.
 *
 * @throws {@link Refused}, which says why the delivery is refused.
 */
export async function verifyToken(delivery: TokenDelivery): Promise<Verified> {
    const keys = (delivery.jwks as { keys?: unknown } | null | undefined)?.keys;
    if (!Array.isArray(keys)) {
        throw new Refused('unusable_key');
    }
    const authorization = one(Array.from(delivery.headers), HEADER);
    const [scheme, written] = cut(authorization, ' ') ?? malformed();
    if (scheme.toLowerCase() !== 'bearer' || written.length > MOST) {
        malformed();
    }
    const parts = written.split('.');
    const [head, claims] = parts.map((part) => json(unbase64url(part)));
    if (head === undefined || claims === undefined || parts.length !== 3) {
        malformed();
    }
    // Before the key is looked for, so no token can choose how it is checked.
    if (field(head, 'alg') !== ALGORITHM || held(head, 'crit') !== undefined) {
        throw new Refused('algorithm');
    }
    const key = await verifying(keys, field(head, 'kid'));
    const signature = unbase64url(parts[2]) ?? malformed();
    const signed = utf8(written.slice(0, written.lastIndexOf('.')));
    if (!(await crypto.subtle.verify(RSA.name, key, signature, signed))) {
        throw new Refused('wrong_signature');
    }
    believe(claims, delivery);
    return { proof: 'presented', id: null, until: null };
}

function malformed(): never {
    throw new Refused('malformed', HEADER);
}

/** The key `id`, where there is one and it is for {@link ALGORITHM}. */
async function verifying(keys: readonly unknown[], id: string | undefined): Promise<CryptoKey> {
    const key = keys.find((key) => field(key, 'kid') === id);
    if (id === undefined || key === undefined) {
        throw new Refused('unknown_key');
    }
    const is = (name: string, wanted: string) => (field(key, name) ?? wanted) === wanted;
    if (field(key, 'kty') !== 'RSA' || !is('alg', ALGORITHM) || !is('use', 'sig')) {
        throw new Refused('algorithm');
    }
    const [n, e] = [field(key, 'n'), field(key, 'e')];
    const [modulus, exponent] = [unbase64url(n), unbase64url(e)];
    if (n === undefined || e === undefined || !modulus || !exponent) {
        throw new Refused('unusable_key');
    }
    // Zeros in front add to a key's bytes and not to its strength.
    const size = significant(modulus).length;
    // Not a number where it is zero, which then holds to no bound.
    const value = Number.parseInt(hex(significant(exponent)), 16);
    if (
        size < SHORTEST ||
        size > LONGEST ||
        // Everything is its own signature where the exponent is one, and not every runtime refuses it.
        // Not every runtime takes one past the largest that any of them does.
        !(value >= 2 && value <= LARGEST)
    ) {
        throw new Refused('unusable_key');
    }
    try {
        return await crypto.subtle.importKey('jwk', { kty: 'RSA', n, e }, RSA, false, ['verify']);
    } catch {
        throw new Refused('unusable_key');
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
    const now = Math.floor(delivery.now.getTime() / 1000);
    const seconds = (name: string) => {
        const value = held(claims, name);
        // Judged by its value, as `1.0` and `-0` are whole, and only as far as every language
        // reads a number exactly.
        return Number.isSafeInteger(value) ? Number(value) : Number.NaN;
    };
    // Asked this way around, what is no number is outside of every tolerance.
    if (!(now < seconds('exp') + SKEW && seconds('iat') <= now + SKEW)) {
        throw new Refused('outside_tolerance');
    }
}

/** `bytes` without the zeros in front of them, which say nothing of a number. */
function significant(bytes: Uint8Array): Uint8Array {
    let first = 0;
    while (bytes[first] === 0) {
        first++;
    }
    return bytes.subarray(first);
}
