// A JWT access token held to what an API accepts (RFC 9068), before any key is asked for and then by
// the key its issuer publishes.

import type { Clock } from '@nightworksio/lunarlight-clock';
import {
    type Algorithm,
    Compact,
    JwsError,
    type JwsReason,
    type Verify,
    keyOf,
} from '@nightworksio/lunarlight-crypto';
import type { Send } from '@nightworksio/lunarlight-http';
import type { JsonObject } from '@nightworksio/lunarlight-json';

import { object } from './answer.ts';
import { Failure } from './failure.ts';
import { AccessToken, unbound } from './granted.ts';
import type { ProviderKeys } from './keys.ts';
import { Refused, type RefusedKind } from './refused.ts';

/**
 * What a JWT access token's header says it is (RFC 9068, section 2.1), in any case, as a media type's
 * name is read, with `application/` before it or not (RFC 7515, section 4.1.9).
 */
const TYPE = /^(?:application\/)?at\+jwt$/i;

/**
 * What each refusal of a JWS is of an access token. One that is not named here is a token not in its
 * form.
 */
const OF_A_JWS: Partial<Record<JwsReason, Exclude<RefusedKind, 'unchecked'>>> = {
    algorithm: 'wrong_algorithm',
    unknown_key: 'unknown_key',
    unfit_key: 'unfit_key',
    unusable_key: 'unfit_key',
    wrong_signature: 'wrong_signature',
};

/** The JWT access tokens an API accepts. */
export interface Accepting {
    /**
     * The keys of each issuer whose tokens are taken. Of two with the keys of one issuer, the first
     * is asked.
     */
    readonly issuers: readonly ProviderKeys[];
    /**
     * The names the API is known by, of which a token names one as its `aud`: its own identifier, most
     * often its URL (RFC 8707).
     */
    readonly audiences: readonly string[];
    /**
     * The algorithms a token may be signed with. One of a shared secret is never taken, though it is
     * named, since nobody publishes the secret; and with none named, no token is.
     */
    readonly algorithms: readonly Algorithm[];
    /** How many seconds the issuer's clock and this one may differ: {@link AccessTokens.LEEWAY}. */
    readonly leeway?: number;
}

/**
 * The JWT access tokens an API accepts (RFC 9068): of which issuers, for which audience, and signed
 * how.
 *
 * The API names each of these, and a token chooses none: what it says of its issuer only picks among
 * those named, its key is the one that issuer publishes ({@link ProviderKeys}) and never one it
 * carries or links to, and its algorithm is one the API takes (RFC 8725, sections 3.1 and 3.8).
 *
 * A token says it is an access token by its `typ`, `at+jwt`. An ID token does not, so none passes for
 * one, though the same issuer signed it with the same key and it is for the same audience (RFC 8725,
 * section 3.11).
 */
export class AccessTokens {
    /** How many seconds the issuer's clock and this one may differ, by default: a minute. */
    static readonly LEEWAY: number = 60;

    readonly #issuers: readonly ProviderKeys[];
    readonly #audiences: readonly string[];
    readonly #algorithms: readonly Algorithm[];
    readonly #leeway: number;

    /** It throws a `RangeError` for a leeway that is negative or no number. */
    constructor({ issuers, audiences, algorithms, leeway = AccessTokens.LEEWAY }: Accepting) {
        if (Number.isNaN(leeway) || leeway < 0) {
            throw new RangeError('a leeway is not negative');
        }
        this.#issuers = [...issuers];
        this.#audiences = [...audiences];
        // A shared secret's algorithm is one no issuer publishes a key of.
        this.#algorithms = algorithms.filter((algorithm) => keyOf(algorithm) !== 'shared');
        this.#leeway = leeway;
    }

    /** The issuers named, in their order: those the API's {@link ProtectedResource} lists. */
    issuers(): readonly string[] {
        return this.#issuers.map(({ issuer }) => issuer);
    }

    /**
     * The access token `presented`, where it is one the API accepts at the time `clock` reads:
     * `presented` is what the request's `Authorization` carries after `Bearer`.
     *
     * Its signature is checked last, by `verify`, such as the one of
     * `@nightworksio/lunarlight-crypto-rustcrypto`: the issuer's keys are asked for with `send`, where
     * none that is kept will do, and only for a token that could pass. So a stranger has no issuer
     * asked for a token of another audience, or one that expired.
     *
     * It is rejected with a {@link Refused}, of the first of these that holds: `malformed`,
     * `wrong_type`, `wrong_algorithm`, `bound`, `wrong_issuer`, `wrong_audience`, `expired`,
     * `not_yet_valid`, `unknown_key`, `unfit_key` and `wrong_signature`; and `unchecked` where its
     * issuer's keys could not be had, as {@link ProviderKeys.key} says.
     */
    async check(send: Send, clock: Clock, verify: Verify, presented: string): Promise<AccessToken> {
        try {
            const read = Compact.read(presented);
            const algorithm = this.#algorithmOf(read);
            const says = claims(read);
            const keys = this.#keysFor(says, clock.now().getTime());
            const set = await keys.key(send, clock, read.keyId(), algorithm);
            await read.verify(verify, algorithm, read.key(set, algorithm));
            return says;
        } catch (error) {
            if (error instanceof JwsError) {
                throw new Refused(OF_A_JWS[error.kind] ?? 'malformed');
            }
            // What asks for the keys throws a `Failure`, and what holds the token to its rules a
            // `Refused`.
            if (error instanceof Failure) {
                throw Refused.of(error);
            }
            throw error;
        }
    }

    /** The algorithm `read` is signed with, where it says it is an access token and the API takes it. */
    #algorithmOf(read: Compact): Algorithm {
        // One with no signature has nothing a key could check.
        if (read.signature().length === 0) {
            throw new Refused('malformed');
        }
        if (!TYPE.test(read.member('typ') ?? '')) {
            throw new Refused('wrong_type');
        }
        return read.algorithm(this.#algorithms);
    }

    /** The keys of the issuer `says` names, where it is one of the API's and all it says holds at `now`. */
    #keysFor(says: AccessToken, now: number): ProviderKeys {
        const keys = this.#issuers.find(({ issuer }) => issuer === says.issuer);
        if (keys === undefined) {
            throw new Refused('wrong_issuer');
        }
        if (!says.isFor(this.#audiences)) {
            throw new Refused('wrong_audience');
        }
        says.timely(now, this.#leeway);
        return keys;
    }
}

/**
 * What `read` claims, with nothing of it believed yet: a claim that is not written as it has to be is
 * the token's own fault, and not an answer of its issuer's.
 */
function claims(read: Compact): AccessToken {
    let root: JsonObject;
    let says: AccessToken;
    try {
        root = object(read.payload());
        says = AccessToken.read(root);
    } catch {
        throw new Refused('malformed');
    }
    if (!says.isWhole()) {
        throw new Refused('malformed');
    }
    unbound(root);
    return says;
}
