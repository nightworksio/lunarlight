// Why an access token is not taken.

import { Message, type Said, type Says } from '@nightworksio/lunarlight-said';

import type { BearerFault } from './bearer.ts';
import type { Failure } from './failure.ts';
import * as messages from './messages.ts';

/** What each refusal but `unchecked` says, by the name it has in every language. */
const SAID = {
    malformed: (): Message => messages.refusedMalformed(),
    wrong_type: (): Message => messages.refusedWrongType(),
    wrong_algorithm: (): Message => messages.refusedWrongAlgorithm(),
    wrong_issuer: (): Message => messages.refusedWrongIssuer(),
    bound: (): Message => messages.refusedBound(),
    wrong_audience: (): Message => messages.refusedWrongAudience(),
    expired: (): Message => messages.refusedExpired(),
    not_yet_valid: (): Message => messages.refusedNotYetValid(),
    unknown_key: (): Message => messages.refusedUnknownKey(),
    unfit_key: (): Message => messages.refusedUnfitKey(),
    wrong_signature: (): Message => messages.refusedWrongSignature(),
    inactive: (): Message => messages.refusedInactive(),
    insufficient_scope: (): Message => messages.refusedInsufficientScope(),
} as const;

/**
 * Why an access token is not taken, by the name it has in every language:
 *
 * - `malformed`: it is not in its form: no JWS in the compact form, one whose header marks a member
 *   as critical, claims that are no JSON object, one that names a member twice, lacks a claim RFC
 *   9068 requires or has one of another type; or a text that is no bearer token.
 * - `wrong_type`: it does not say it is an access token: its `typ` is not `at+jwt`, as an ID token's
 *   is not, or nothing the issuer's `TokenForm` names tells it from an ID token; or its issuer says it
 *   is of another type.
 * - `wrong_algorithm`: it is signed with an algorithm the API does not take.
 * - `wrong_issuer`: it is of no issuer the API names, or its issuer does not say so.
 * - `bound`: it is bound to a key, by a `cnf` or as a DPoP token (RFC 9449), and so is no bearer
 *   token: whoever holds it has to prove the key, and nothing here checks that.
 * - `wrong_audience`: it is not meant for the API.
 * - `expired`: it has expired.
 * - `not_yet_valid`: it is not valid yet, or was issued in the future.
 * - `unknown_key`: it names a key its issuer does not publish.
 * - `unfit_key`: the key it names is not one for its algorithm, or cannot be used.
 * - `wrong_signature`: its signature is not its key's.
 * - `inactive`: its issuer says it is not active: it expired, was revoked, or is none the issuer
 *   knows (RFC 7662, section 2.2).
 * - `insufficient_scope`: it is good, and lacks a scope that was asked for.
 * - `unchecked`: it could not be checked: the keys of its issuer could not be fetched, or its issuer
 *   did not answer what it was asked, as {@link Refused.unchecked} says. The API answers that it
 *   cannot serve the request, and not that the token is bad.
 */
export type RefusedKind = keyof typeof SAID | 'unchecked';

/**
 * Why an access token is not taken.
 *
 * Each kind but `unchecked` is the token's own fault. Which it was is for the API's log: whoever
 * presented the token is told what {@link Refused.fault} says, which is the same for every one but a
 * scope that is missing. It names what is wrong and never a part of the token.
 */
export class Refused extends Error implements Says {
    override readonly name = 'Refused';
    /** Why, by the name a vector expects. */
    readonly kind: RefusedKind;
    /** Why it could not be checked, where it could not. */
    readonly unchecked: Failure | undefined;
    /** What it says in no language, why it could not be checked a message within it. */
    readonly said: Said;

    /** The refusal of `kind`; one that is `unchecked` is made from why, by {@link Refused.of}. */
    constructor(kind: Exclude<RefusedKind, 'unchecked'> | Failure) {
        const message =
            typeof kind === 'string'
                ? SAID[kind]()
                : messages.refusedUnchecked(
                      new Message(kind.said.id, kind.message, kind.said.given),
                  );
        super(message.english, typeof kind === 'string' ? undefined : { cause: kind });
        this.said = message.said;
        this.kind = typeof kind === 'string' ? kind : 'unchecked';
        this.unchecked = typeof kind === 'string' ? undefined : kind;
    }

    /**
     * The refusal of a token whose issuer was asked, and `failure` came of it: a key that was asked
     * for and is not there is the token's fault, and any other is why it could not be checked.
     *
     * @internal
     */
    static of(failure: Failure): Refused {
        const { kind } = failure;
        return new Refused(kind === 'unknown_key' || kind === 'unfit_key' ? kind : failure);
    }

    /**
     * What the API's challenge names as wrong (RFC 6750, section 3.1): nothing for a token that was
     * not checked, whose request is answered with a server's error and no challenge.
     */
    get fault(): BearerFault | undefined {
        if (this.kind === 'unchecked') {
            return undefined;
        }
        return this.kind === 'insufficient_scope' ? 'insufficient_scope' : 'invalid_token';
    }
}
