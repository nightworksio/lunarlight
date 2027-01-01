// How a signed token is read and its signature checked, as `crypto` reads a JWS and a JWK set, with
// each of `crypto`'s refusals one of this package's.

import { thrownAs } from '@nightworksio/lunarlight-shared';
import {
    type Algorithm,
    Compact,
    JwkSet,
    JwsError,
    type PublicKey,
    type SharedKey,
} from '@nightworksio/lunarlight-crypto';
import { verify } from '@nightworksio/lunarlight-crypto-rustcrypto';

import { Refused, type Timing } from './refused.ts';

/** The most bytes a token is read from: sixteen KiB, which no issuer's token comes near. */
export const MOST_TOKEN_BYTES: number = 16 * 1024;

/**
 * The fewest bits of an RSA key a token is checked with: a modulus of 256 bytes without its leading
 * zeros, which is what every implementation measures.
 */
export const FEWEST_RSA_BITS: number = 8 * 255 + 1;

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
    return asked(() => Compact.read(written, MOST_TOKEN_BYTES), what);
}

/** What `ask` answers, with what `crypto` refuses a token for as the refusal of the token. */
export function asked<T>(ask: () => T, what: string): T {
    try {
        return ask();
    } catch (error) {
        return refused(thrownAs(error, JwsError), what);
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
        refused(thrownAs(error, JwsError), what);
    }
}

/** The member `name` of `value`, where it is an object that has one. */
export function held(value: unknown, name: string): unknown {
    return (value as Record<string, unknown> | null | undefined)?.[name];
}

/** The member `name` of `value`, where it is a text. */
export function field(value: unknown, name: string): string | undefined {
    const text = held(value, name);
    return typeof text === 'string' ? text : undefined;
}

/**
 * The time `claims` says by `name`: refused as `missing` where it says none, and as `not_whole`
 * where what it says is no time.
 */
export function time(claims: unknown, name: string, missing: Timing): number {
    if (typeof claims !== 'object' || claims === null || !Object.hasOwn(claims, name)) {
        throw new Refused('outside_tolerance', undefined, missing);
    }
    const at = secondsOf(held(claims, name));
    if (at === undefined) {
        throw new Refused('outside_tolerance', undefined, 'not_whole');
    }
    return at;
}

/**
 * The whole number of seconds from 1970 `value` says, judged by its value, as `1.0` and `-0` are
 * whole, and only as far as every language reads a number exactly: none before 1970, which is no
 * time a token is issued at.
 */
export function secondsOf(value: unknown): number | undefined {
    return Number.isSafeInteger(value) && Number(value) >= 0 ? Number(value) : undefined;
}
