import * as openid from '@nightworksio/lunarlight-openid';
import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/**
 * Which of a delivery's times is not accepted, and the end of the sentence it is, as the Rust crate
 * says it. A scheme that signs a time is `expired` or `issued_ahead`; a token's times are refused in
 * the order they are asked: what it lacks or does not write as a time, then its expiry, its `nbf`,
 * its `iat`, and last how they stand to each other.
 */
const TIMINGS = {
    expired: (): Message => messages.timingExpired(),
    not_yet: (): Message => messages.timingNotYet(),
    issued_ahead: (): Message => messages.timingIssuedAhead(),
    backward: (): Message => messages.timingBackward(),
    too_long: (): Message => messages.timingTooLong(),
    no_expiry: (): Message => messages.timingNoExpiry(),
    no_issue: (): Message => messages.timingNoIssue(),
    not_whole: (): Message => messages.timingNotWhole(),
} as const;

// What each refusal says of the part of the delivery it is about, or of what the store said, and of
// the time that is not accepted.
const SAID = {
    missing: (what: string): Message => messages.refusedMissing(what),
    repeated: (what: string): Message => messages.refusedRepeated(what),
    malformed: (what: string): Message => messages.refusedMalformed(what),
    wrong_signature: (): Message => messages.refusedWrongSignature(),
    outside_tolerance: (_: string, timing: Timing): Message =>
        messages.refusedOutsideTolerance(TIMINGS[timing]()),
    replayed: (): Message => messages.refusedReplayed(),
    unidentified: (): Message => messages.refusedUnidentified(),
    unkept: (what: string): Message => messages.refusedUnkept(messages.seenFailed(what)),
    no_key: (): Message => messages.refusedNoKey(),
    unusable_key: (): Message => messages.refusedUnusableKey(),
    unknown_key: (): Message => messages.refusedUnknownKey(),
    unaddressed: (): Message => messages.refusedUnaddressed(),
    algorithm: (): Message => messages.refusedAlgorithm(),
    critical: (): Message => messages.refusedCritical(),
    unfit_key: (): Message => messages.refusedUnfitKey(),
    wrong_issuer: (): Message => messages.refusedWrongIssuer(),
    wrong_audience: (): Message => messages.refusedWrongAudience(),
    wrong_account: (): Message => messages.refusedWrongAccount(),
    wrong_nonce: (): Message => messages.refusedWrongNonce(),
    stale_sign_in: (): Message => messages.refusedStaleSignIn(),
    wrong_claim: (what: string): Message => messages.refusedWrongClaim(what),
} as const;

/** The kind of a refusal: the name it has in every language. */
export type Kind = keyof typeof SAID;

/** Which of a delivery's times is not accepted: the name it has in every language. */
export type Timing = keyof typeof TIMINGS;

/** Every kind of refusal. */
export const KINDS: readonly Kind[] = Object.keys(SAID) as Kind[];

/** Every timing, in the order the Rust crate declares them. */
export const TIMING_NAMES: readonly Timing[] = Object.keys(TIMINGS) as Timing[];

/**
 * Why a delivery is refused.
 *
 * It says what is wrong in words an operator can act on, and nothing an attacker can: never
 * which byte of a signature differed, and never a value that was presented. A header is
 * named, because its name is in the vendor's documentation.
 *
 * Answer every one of these the same way, such as with a 401, and keep the reason for your
 * own log.
 */
export class Refused extends Error implements Says {
    override readonly name = 'Refused';
    readonly kind: Kind;
    /** Where the delivery's time is not accepted, which of its times. */
    readonly timing: Timing | undefined;
    /** What it says in no language, what a store said private in it. */
    readonly said: Said;

    // Only the refusal of a time says which, and one that does not has expired.
    constructor(kind: Kind, what = '', timing: Timing = 'expired') {
        const message = SAID[kind](what, timing);
        super(message.english);
        this.said = message.said;
        this.kind = kind;
        this.timing = kind === 'outside_tolerance' ? timing : undefined;
    }
}

/** The refusal of a time that is not accepted, for the reason `timing` names. */
export function outside(timing: Timing): Refused {
    return new Refused('outside_tolerance', undefined, timing);
}

/**
 * `error` as a delivery's refusal: a token is read and checked by openid, and each of its refusals
 * is the one of the same kind here, its timing the one of the same name, as the Rust crate turns one
 * into the other. What else it is, it stays.
 */
export function asDelivery(error: unknown): unknown {
    return error instanceof openid.Refused
        ? new Refused(error.kind, error.what, error.timing)
        : error;
}

/** What `ask` answers, a refusal of openid thrown as {@link asDelivery} makes it a delivery's. */
export function delivered<T>(ask: () => T): T {
    try {
        return ask();
    } catch (error) {
        throw asDelivery(error);
    }
}
